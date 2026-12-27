use crate::past_sessions::{SkippedTranscript, worktree_of};
use crate::transcripts::{
    self, Lines, MAX_TRANSCRIPT_BYTES, Problem, Refusal, Source, TranscriptFile,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const HISTORY: u64 = 60 * 86_400_000;
const BUCKET: u64 = 15 * 60_000;

#[derive(Debug, Serialize)]
pub struct UsageReport {
    pub read_at: u64,
    pub rows: Vec<UsageRow>,
    pub sources: Vec<UsageSource>,
    pub quotas: Vec<UsageQuota>,
}
#[derive(Debug, Serialize)]
pub struct UsageSource {
    pub agent: String,
    pub provider: String,
    pub path: String,
    pub enabled: bool,
    pub files: usize,
    pub duplicates: usize,
    pub older_files: usize,
    pub unread_lines: usize,
    pub skipped: Vec<SkippedTranscript>,
}
#[derive(Debug, Serialize)]
pub struct UsageRow {
    pub at: u64,
    pub agent: String,
    pub model: String,
    pub repo: Option<String>,
    pub branch: Option<String>,
    pub folder: Option<String>,
    pub session: String,
    pub fresh: u64,
    pub cache_read: u64,
    pub cache_write: Option<u64>,
    pub output: u64,
    pub thinking: Option<u64>,
}
#[derive(Debug, Clone, Serialize)]
pub struct UsageQuota {
    pub scope: &'static str,
    pub plan: Option<&'static str>,
    pub agent: String,
    pub window_minutes: u64,
    pub used_percent: f64,
    pub resets_at: u64,
    pub seen_at: u64,
}
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct Tokens {
    fresh: u64,
    read: u64,
    write: Option<u64>,
    output: u64,
    thinking: Option<u64>,
}
impl Tokens {
    fn parse(value: &Value, source: Source) -> Option<Self> {
        let input = value["input_tokens"].as_u64()?;
        let output = value["output_tokens"].as_u64()?;
        let read = match source {
            Source::Claude => &value["cache_read_input_tokens"],
            Source::Codex => &value["cached_input_tokens"],
        };
        let read = if read.is_null() { 0 } else { read.as_u64()? };
        let (fresh, write) = match source {
            Source::Claude => (input, value["cache_creation_input_tokens"].as_u64()),
            Source::Codex => (input.checked_sub(read)?, None),
        };
        let thinking = value["reasoning_output_tokens"]
            .as_u64()
            .or_else(|| value["thinking_tokens"].as_u64());
        if thinking.is_some_and(|n| n > output) {
            return None;
        }
        Some(Self {
            fresh,
            read,
            write,
            output,
            thinking,
        })
    }
    fn is_empty(&self) -> bool {
        self.fresh == 0 && self.read == 0 && self.output == 0 && self.write.unwrap_or(0) == 0
    }
    fn merge(&mut self, other: Self) {
        self.fresh = self.fresh.max(other.fresh);
        self.read = self.read.max(other.read);
        self.output = self.output.max(other.output);
        self.write = self.write.max(other.write);
        self.thinking = self.thinking.max(other.thinking);
    }
}

#[derive(Clone, Hash, PartialEq, Eq)]
enum EventKey {
    Response(String, Option<String>),
    Uuid(String),
    Count(u64, Tokens),
    Turn(String, u64, Tokens),
}
#[derive(Clone, Default)]
struct Context {
    turn: Option<String>,
    session: String,
    model: String,
    cwd: PathBuf,
    branch: Option<String>,
}
struct Event {
    key: EventKey,
    at: u64,
    context: Context,
    tokens: Tokens,
}
#[derive(Default)]
struct Parsed {
    next_quota_at: Option<u64>,
    events: Vec<Event>,
    quotas: BTreeMap<QuotaKey, UsageQuota>,
    unread: usize,
}
struct Cached {
    modified: SystemTime,
    bytes: u64,
    parsed: Parsed,
}
type Identity = (u64, u64);
type Cache = HashMap<Identity, Cached>;

pub struct AgentUsage {
    sources: Vec<Source>,
    home: PathBuf,
    cache: HashMap<&'static str, Cache>,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
impl AgentUsage {
    pub fn new(home: PathBuf) -> Self {
        Self::with_sources(home, Source::ALL)
    }

    pub fn with_sources(home: PathBuf, sources: impl IntoIterator<Item = Source>) -> Self {
        Self {
            sources: Source::unique(sources),
            home,
            cache: HashMap::new(),
        }
    }
    pub fn clear(&mut self, source: Source) {
        self.cache.remove(source.agent());
    }
    pub fn read(&mut self, enabled: &[Source], areas: &[PathBuf]) -> UsageReport {
        let mut report = self.read_at(enabled, areas, now());
        report.read_at = now();
        report
    }
    pub fn read_at(&mut self, enabled: &[Source], areas: &[PathBuf], at: u64) -> UsageReport {
        let cutoff = at.saturating_sub(HISTORY);
        let mut report = UsageReport {
            read_at: at,
            rows: vec![],
            sources: vec![],
            quotas: vec![],
        };
        self.cache
            .retain(|agent, _| enabled.iter().any(|s| s.agent() == *agent));
        for &source in &self.sources {
            let mut info = UsageSource {
                agent: source.agent().into(),
                provider: source.provider().into(),
                path: format!("~/{}", source.folder()),
                enabled: enabled.contains(&source),
                files: 0,
                duplicates: 0,
                older_files: 0,
                unread_lines: 0,
                skipped: vec![],
            };
            if info.enabled {
                let cache = self.cache.entry(source.agent()).or_default();
                let keys = scan(&self.home, source, at, cache, &mut info);
                let mut unique = HashMap::new();
                let mut quotas = BTreeMap::new();
                for key in keys {
                    let parsed = &cache[&key].parsed;
                    info.unread_lines += parsed.unread;
                    for q in parsed.quotas.values().filter(|q| q.seen_at >= cutoff) {
                        keep_latest(&mut quotas, q.clone());
                    }
                    for event in parsed.events.iter().filter(|e| e.at >= cutoff) {
                        let (owner, tokens) =
                            unique.entry(&event.key).or_insert((event, event.tokens));
                        tokens.merge(event.tokens);
                        if source == Source::Claude && event.at > owner.at {
                            *owner = event
                        }
                    }
                }
                report.quotas.extend(quotas.into_values());
                report
                    .rows
                    .extend(group(source, &self.home, areas, unique.into_values()));
            }
            report.sources.push(info);
        }
        report
    }
}

fn scan(
    home: &Path,
    source: Source,
    now: u64,
    cache: &mut Cache,
    info: &mut UsageSource,
) -> Vec<Identity> {
    let cutoff = now.saturating_sub(HISTORY);
    let mut found = transcripts::discover(home, source, true);
    let mut seen = HashSet::new();
    let mut keys = Vec::new();
    found.files.sort_by(|a, b| a.path.cmp(&b.path));
    for (_, error) in found.refused {
        info.skip(error)
    }
    for mut file in found.files {
        let Ok(meta) = file.path.symlink_metadata() else {
            info.unavailable();
            continue;
        };
        if !meta.is_file() {
            info.unavailable();
            continue;
        }
        let key = (meta.dev(), meta.ino());
        if !seen.insert(key) {
            info.duplicates += 1;
            continue;
        }
        let Ok(modified) = meta.modified() else {
            info.unavailable();
            continue;
        };
        if modified
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            < cutoff as u128
        {
            cache.remove(&key);
            info.older_files += 1;
            continue;
        }
        file.bytes = meta.len();
        if let Err(error) = transcripts::check_size(&file) {
            cache.remove(&key);
            info.skip(error);
            continue;
        }
        if !cache.get(&key).is_some_and(|c| {
            c.modified == modified
                && c.bytes == meta.len()
                && c.parsed.next_quota_at.is_none_or(|at| now < at)
        }) {
            match parse(&file, key, now) {
                Ok(parsed) => {
                    cache.insert(
                        key,
                        Cached {
                            modified,
                            bytes: meta.len(),
                            parsed,
                        },
                    );
                }
                Err(error) => {
                    cache.remove(&key);
                    info.skip(error);
                    continue;
                }
            }
        }
        keys.push(key);
    }
    info.files = keys.len();
    cache.retain(|key, _| seen.contains(key));
    keys
}

impl UsageSource {
    fn skip(&mut self, error: Refusal) {
        self.skipped.push(SkippedTranscript {
            path: self.path.clone(),
            reason: error.reason,
            detail: error.detail,
        });
    }
    fn unavailable(&mut self) {
        self.skip(Refusal {
            reason: Problem::Unreadable,
            detail: "cannot inspect transcript".into(),
        })
    }
}

fn folder_name(folder: &Path, home: &Path) -> Option<String> {
    if folder == home {
        return Some("~".into());
    }
    folder
        .to_string_lossy()
        .rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .map(str::to_owned)
}

fn group<'a>(
    source: Source,
    home: &Path,
    areas: &[PathBuf],
    events: impl Iterator<Item = (&'a Event, Tokens)>,
) -> Vec<UsageRow> {
    let mut places = HashMap::new();
    let mut rows = BTreeMap::new();
    for (event, t) in events {
        let c = &event.context;
        let tree = places.entry(&c.cwd).or_insert_with(|| {
            if !areas.iter().any(|a| c.cwd.starts_with(a)) {
                return None;
            }
            let folder = c.cwd.canonicalize().ok()?;
            if !folder.is_dir() {
                return None;
            }
            worktree_of(&folder, areas)
        });
        let repo = tree
            .as_deref()
            .and_then(Path::file_name)
            .map(|s| s.to_string_lossy().into_owned());
        let branch = repo.as_ref().and(c.branch.clone());
        let folder = match repo {
            Some(_) => None,
            None => folder_name(&c.cwd, home),
        };
        let key = (
            event.at / BUCKET,
            &c.model,
            tree.clone(),
            branch.clone(),
            folder.clone(),
            &c.session,
        );
        let row = rows.entry(key).or_insert_with(|| UsageRow {
            at: event.at,
            agent: source.agent().into(),
            model: if c.model.is_empty() {
                "unknown".into()
            } else {
                c.model.clone()
            },
            repo,
            branch,
            folder,
            session: c.session.clone(),
            fresh: 0,
            cache_read: 0,
            cache_write: None,
            output: 0,
            thinking: None,
        });
        row.at = row.at.max(event.at);
        row.fresh = row.fresh.saturating_add(t.fresh);
        row.cache_read = row.cache_read.saturating_add(t.read);
        row.output = row.output.saturating_add(t.output);
        for (sum, item) in [
            (&mut row.cache_write, t.write),
            (&mut row.thinking, t.thinking),
        ] {
            if let Some(n) = item {
                *sum = Some(sum.unwrap_or_default().saturating_add(n))
            }
        }
    }
    rows.into_values().collect()
}

type QuotaKey = (u64, &'static str, Option<&'static str>);

pub fn subscription_plan(value: &Value) -> Option<&'static str> {
    let name = value.as_str()?;
    [
        "free",
        "go",
        "plus",
        "pro",
        "prolite",
        "max",
        "team",
        "business",
        "enterprise",
        "edu",
    ]
    .into_iter()
    .find(|known| name.eq_ignore_ascii_case(known))
}

fn keep_latest(quotas: &mut BTreeMap<QuotaKey, UsageQuota>, q: UsageQuota) {
    let key = (q.window_minutes, q.scope, q.plan);
    if quotas.get(&key).is_none_or(|old| old.seen_at < q.seen_at) {
        quotas.insert(key, q);
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Record {
    Assistant {
        timestamp: String,
        #[serde(rename = "sessionId")]
        session_id: String,
        #[serde(rename = "requestId")]
        request_id: Option<String>,
        uuid: Option<String>,
        cwd: Option<PathBuf>,
        #[serde(rename = "gitBranch")]
        branch: Option<String>,
        message: Assistant,
    },
    SessionMeta {
        payload: Metadata,
    },
    TurnContext {
        payload: Turn,
    },
    EventMsg {
        timestamp: String,
        payload: Payload,
    },
    #[serde(other)]
    Other,
}
#[derive(Deserialize)]
struct Assistant {
    id: Option<String>,
    model: Option<String>,
    usage: Value,
}
#[derive(Deserialize)]
struct Metadata {
    id: String,
    cwd: Option<PathBuf>,
    git: Option<Git>,
}
#[derive(Deserialize)]
struct Git {
    branch: Option<String>,
}
#[derive(Deserialize)]
struct Turn {
    turn_id: Option<String>,
    model: Option<String>,
    cwd: Option<PathBuf>,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Payload {
    TokenCount {
        info: Option<Info>,
        rate_limits: Option<Value>,
    },
    #[serde(other)]
    Other,
}
#[derive(Deserialize)]
struct Info {
    total_token_usage: Option<Total>,
    last_token_usage: Option<Value>,
}
#[derive(Deserialize)]
struct Total {
    total_tokens: Option<u64>,
}

fn parse(file: &TranscriptFile, key: Identity, now: u64) -> Result<Parsed, Refusal> {
    let mut lines = Lines::open(file, MAX_TRANSCRIPT_BYTES)?;
    let meta = lines.metadata()?;
    if (meta.dev(), meta.ino()) != key
        || meta.len() > MAX_TRANSCRIPT_BYTES
        || file.path.is_symlink()
    {
        return Err(Refusal {
            reason: Problem::Unreadable,
            detail: "transcript changed while opening".into(),
        });
    }
    let mut parsed = Parsed::default();
    #[derive(Deserialize)]
    struct Header<'a> {
        #[serde(rename = "type")]
        kind: &'a str,
    }
    let mut context = Context::default();
    while let Some(bytes) = lines.next()? {
        let Ok(header) = serde_json::from_slice::<Header>(bytes) else {
            parsed.unread += 1;
            continue;
        };
        if !matches!(
            (file.source, header.kind),
            (Source::Claude, "assistant")
                | (Source::Codex, "session_meta" | "turn_context" | "event_msg")
        ) {
            continue;
        }
        let ok = serde_json::from_slice(bytes)
            .ok()
            .and_then(|line| parsed.record(line, file.source, &mut context, now));
        if ok.is_none() {
            parsed.unread += 1
        }
    }
    Ok(parsed)
}
impl Parsed {
    fn record(
        &mut self,
        line: Record,
        source: Source,
        context: &mut Context,
        now: u64,
    ) -> Option<()> {
        let cutoff = now.saturating_sub(HISTORY);
        match (source, line) {
            (
                Source::Claude,
                Record::Assistant {
                    timestamp,
                    session_id,
                    request_id,
                    uuid,
                    cwd,
                    branch,
                    message,
                },
            ) => {
                let at = transcripts::milliseconds(&timestamp)?;
                if at < cutoff {
                    return Some(());
                }
                let key = match message.id.filter(|s| !s.is_empty()) {
                    Some(id) => EventKey::Response(id, request_id),
                    None => EventKey::Uuid(uuid.filter(|s| !s.is_empty())?),
                };
                let tokens = Tokens::parse(&message.usage, source)?;
                if session_id.is_empty() {
                    return None;
                }
                if tokens.is_empty() {
                    return Some(());
                }
                self.events.push(Event {
                    key,
                    at,
                    context: Context {
                        turn: None,
                        session: session_id,
                        model: message.model.unwrap_or_default(),
                        cwd: cwd.unwrap_or_default(),
                        branch,
                    },
                    tokens,
                });
            }
            (Source::Codex, Record::SessionMeta { payload }) => {
                *context = Context {
                    session: payload.id,
                    cwd: payload.cwd.unwrap_or_default(),
                    branch: payload.git.and_then(|g| g.branch),
                    ..Context::default()
                };
            }
            (Source::Codex, Record::TurnContext { payload }) => {
                context.turn = payload.turn_id.filter(|s| !s.is_empty());
                if let Some(model) = payload.model {
                    context.model = model
                }
                if let Some(cwd) = payload.cwd {
                    if cwd != context.cwd {
                        context.branch = None
                    }
                    context.cwd = cwd
                }
            }
            (
                Source::Codex,
                Record::EventMsg {
                    timestamp,
                    payload: Payload::TokenCount { info, rate_limits },
                },
            ) => {
                let at = transcripts::milliseconds(&timestamp)?;
                if at < cutoff {
                    return Some(());
                }
                let mut valid = true;
                if let Some(limits) = rate_limits {
                    for window in [&limits["primary"], &limits["secondary"]]
                        .into_iter()
                        .filter(|v| !v.is_null())
                    {
                        if at > now {
                            self.next_quota_at =
                                Some(self.next_quota_at.map_or(at, |next| next.min(at)));
                            valid = false;
                        } else if let Some(q) = quota(&limits, window, at) {
                            keep_latest(&mut self.quotas, q)
                        } else {
                            valid = false
                        }
                    }
                }
                if let Some(info) = info {
                    let tokens = Tokens::parse(&info.last_token_usage?, source)?;
                    if context.session.is_empty() {
                        return None;
                    }
                    self.events.push(Event {
                        at,
                        key: match (
                            &context.turn,
                            info.total_token_usage.and_then(|total| total.total_tokens),
                        ) {
                            (Some(turn), Some(total)) => {
                                EventKey::Turn(turn.clone(), total, tokens)
                            }
                            _ => EventKey::Count(at, tokens),
                        },
                        tokens,
                        context: context.clone(),
                    });
                }
                return valid.then_some(());
            }
            _ => {}
        }
        Some(())
    }
}
fn quota(limits: &Value, window: &Value, seen_at: u64) -> Option<UsageQuota> {
    let used_percent = window["used_percent"].as_f64()?;
    let window_minutes = window["window_minutes"].as_u64()?;
    if !(0.0..=100.0).contains(&used_percent) || window_minutes == 0 {
        return None;
    }
    let scope = match &limits["limit_id"] {
        Value::Null => "default",
        Value::String(id) => ["codex", "codex_spark", "codex-spark"]
            .into_iter()
            .find(|v| id == v)?,
        _ => return None,
    };
    Some(UsageQuota {
        scope,
        plan: subscription_plan(&limits["plan_type"]),
        agent: "codex".into(),
        window_minutes,
        used_percent,
        resets_at: window["resets_at"].as_u64()?.checked_mul(1000)?,
        seen_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn giữ_bộ_đếm_của_tệp_không_đổi_và_xoá_ngay_khi_tắt() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join(Source::Claude.folder());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("test.jsonl"), "bad\n").unwrap();
        let mut agent = AgentUsage::new(home.path().to_owned());
        agent.read(&Source::ALL, &[]);
        let cache = agent.cache.get_mut("claude").unwrap();
        cache.values_mut().next().unwrap().parsed.unread = 9;
        assert_eq!(agent.read(&Source::ALL, &[]).sources[0].unread_lines, 9);
        agent.clear(Source::Claude);
        assert!(!agent.cache.contains_key("claude"));
        assert_eq!(agent.read(&Source::ALL, &[]).sources[0].unread_lines, 1);
    }
}
