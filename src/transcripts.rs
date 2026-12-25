use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Take};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::workspace::{REDACTED, secret_lines};

pub const MAX_TRANSCRIPT_BYTES: u64 = 512 * 1024 * 1024;
pub const PAGE_TURNS: usize = 20;
pub const MAX_TURN_CHARACTERS: usize = 64 * 1024;
const MAX_START_BYTES: u64 = 32 * 1024 * 1024;
const MAX_TITLE_CHARACTERS: usize = 200;
const MAX_DEPTH: usize = 8;
const FOLDER_RECORDS: usize = 64;
const BUFFER_BYTES: usize = 256 * 1024;
const IDE_CONTEXT: &str = "# Context from my IDE setup";
const IDE_REQUEST: &str = "\n## My request";
const CLAUDE_WRAPPERS: [&str; 8] = [
    "<task-notification",
    "<command-message",
    "<command-name",
    "<local-command-",
    "<system-reminder",
    "<bash-input",
    "<bash-stdout",
    "<bash-stderr",
];
const CODEX_WRAPPERS: [&str; 11] = [
    "# AGENTS.md instructions",
    "<environment_context",
    "<user_instructions",
    "<permissions instructions",
    "<skill>",
    "<send_user_message_question",
    "<image name=",
    "</image>",
    "<recommended_plugins",
    "<turn_aborted",
    "<subagent_notification",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Claude,
    Codex,
}

impl Source {
    pub const ALL: [Self; 2] = [Self::Claude, Self::Codex];

    pub fn agent(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    pub fn provider(self) -> &'static str {
        match self {
            Self::Claude => "Anthropic",
            Self::Codex => "OpenAI",
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            Self::Claude => ".claude/projects",
            Self::Codex => ".codex/sessions",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    Damaged,
    TooLarge,
    UnknownFormat,
    Unreadable,
}

#[derive(Debug, Clone)]
pub struct Refusal {
    pub reason: Problem,
    pub detail: String,
}

impl Refusal {
    fn new(reason: Problem, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }

    fn unreadable(error: &io::Error) -> Self {
        Self::new(Problem::Unreadable, error.to_string())
    }

    fn at_line(error: &serde_json::Error, line: usize) -> Self {
        if error.is_data() {
            Self::new(
                Problem::UnknownFormat,
                format!("unexpected record at line {line}: {error}"),
            )
        } else {
            Self::new(Problem::Damaged, format!("invalid JSON at line {line}"))
        }
    }
}

type Reading<T> = std::result::Result<T, Refusal>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptFile {
    pub source: Source,
    pub path: PathBuf,
    pub bytes: u64,
    pub modified: Option<SystemTime>,
}

#[derive(Debug, Default)]
pub struct FoundFiles {
    pub files: Vec<TranscriptFile>,
    pub subagents: usize,
    pub refused: Vec<(PathBuf, Refusal)>,
}

#[derive(Debug, Clone)]
pub struct Start {
    pub id: String,
    pub folder: PathBuf,
    pub is_subagent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    User,
    Agent,
}

#[derive(Debug, Clone, Serialize)]
pub struct Turn {
    pub speaker: Speaker,
    pub text: String,
    pub at: u64,
    pub omitted_characters: usize,
}

#[derive(Debug)]
pub struct Transcript {
    pub title: String,
    pub branch: Option<String>,
    pub last_active_at: u64,
    pub turns: Vec<Turn>,
    pub redacted_lines: usize,
    pub hidden_items: usize,
    pub unread_lines: usize,
}

pub fn find_files(home: &Path, source: Source) -> FoundFiles {
    discover(home, source, false)
}

pub(crate) fn discover(home: &Path, source: Source, include_subagents: bool) -> FoundFiles {
    let mut found = FoundFiles::default();
    let mut folder = home.to_owned();
    for part in Path::new(source.folder()) {
        folder.push(part);
        if folder.is_symlink() {
            found.refused.push((
                folder,
                Refusal::new(Problem::Unreadable, "symbolic links are not followed"),
            ));
            return found;
        }
    }
    walk(&folder, source, 0, include_subagents, &mut found);
    found
}

fn walk(
    folder: &Path,
    source: Source,
    depth: usize,
    include_subagents: bool,
    found: &mut FoundFiles,
) {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if depth == 0 && error.kind() == io::ErrorKind::NotFound => return,
        Err(error) => {
            let refusal = Refusal::unreadable(&error);
            return found.refused.push((folder.to_path_buf(), refusal));
        }
    };
    for entry in entries {
        if let Err((path, error)) = visit(folder, entry, source, depth, include_subagents, found) {
            found.refused.push((path, Refusal::unreadable(&error)));
        }
    }
}

fn visit(
    folder: &Path,
    entry: io::Result<fs::DirEntry>,
    source: Source,
    depth: usize,
    include_subagents: bool,
    found: &mut FoundFiles,
) -> std::result::Result<(), (PathBuf, io::Error)> {
    let entry = entry.map_err(|error| (folder.to_path_buf(), error))?;
    let path = entry.path();
    let kind = entry.file_type().map_err(|error| (path.clone(), error))?;
    let is_transcript = path
        .extension()
        .is_some_and(|extension| extension == "jsonl");
    if kind.is_symlink() {
        if include_subagents || is_transcript || path.is_dir() {
            let refusal = Refusal::new(Problem::Unreadable, "symbolic links are not followed");
            found.refused.push((path, refusal));
        }
    } else if kind.is_dir() {
        if depth < MAX_DEPTH {
            walk(&path, source, depth + 1, include_subagents, found);
        } else {
            let refusal = Refusal::new(Problem::Unreadable, "the folder is nested too deeply");
            found.refused.push((path, refusal));
        }
    } else if is_transcript && !include_subagents && source == Source::Claude && depth > 1 {
        found.subagents += 1;
    } else if is_transcript && kind.is_file() {
        let facts = entry.metadata().map_err(|error| (path.clone(), error))?;
        found.files.push(TranscriptFile {
            source,
            bytes: facts.len(),
            modified: facts.modified().ok(),
            path,
        });
    }
    Ok(())
}

pub fn read_start(file: &TranscriptFile) -> Reading<Start> {
    let start = match file.source {
        Source::Claude => claude_start(file),
        Source::Codex => codex_start(file),
    }?;
    let is_id = start.id.len() == 36
        && start
            .id
            .chars()
            .all(|character| character.is_ascii_hexdigit() || character == '-')
        && !start.id.starts_with('-');
    if !is_id {
        return Err(Refusal::new(
            Problem::UnknownFormat,
            "the session ID is not a UUID",
        ));
    }
    Ok(start)
}

pub fn check_size(file: &TranscriptFile) -> Reading<()> {
    if file.bytes <= MAX_TRANSCRIPT_BYTES {
        return Ok(());
    }
    let megabytes = |bytes: u64| bytes.div_ceil(1024 * 1024);
    Err(Refusal::new(
        Problem::TooLarge,
        format!(
            "{} MB, limit {} MB",
            megabytes(file.bytes),
            megabytes(MAX_TRANSCRIPT_BYTES)
        ),
    ))
}

pub fn read(file: &TranscriptFile) -> Reading<Transcript> {
    check_size(file)?;
    let mut notes = Notes::new(file.modified);
    let mut lines = Lines::open(file, MAX_TRANSCRIPT_BYTES)?;
    while let Some(bytes) = lines.next()? {
        let read = match file.source {
            Source::Claude => claude_line(bytes, &mut notes),
            Source::Codex => codex_line(bytes, &mut notes),
        };
        if let Err(error) = read {
            if lines.is_unfinished() && !error.is_data() {
                notes.unread_lines += 1;
                break;
            }
            return Err(Refusal::at_line(&error, lines.number));
        }
    }
    Ok(notes.finish())
}

pub(crate) struct Lines {
    reader: BufReader<Take<File>>,
    line: Vec<u8>,
    number: usize,
}

impl Lines {
    pub(crate) fn open(file: &TranscriptFile, limit: u64) -> Reading<Self> {
        let opened = File::open(&file.path).map_err(|error| Refusal::unreadable(&error))?;
        Ok(Self {
            reader: BufReader::with_capacity(BUFFER_BYTES, opened.take(limit)),
            line: Vec::new(),
            number: 0,
        })
    }

    pub(crate) fn metadata(&self) -> Reading<fs::Metadata> {
        self.reader
            .get_ref()
            .get_ref()
            .metadata()
            .map_err(|error| Refusal::unreadable(&error))
    }

    pub(crate) fn next(&mut self) -> Reading<Option<&[u8]>> {
        loop {
            self.line.clear();
            let read = self
                .reader
                .read_until(b'\n', &mut self.line)
                .map_err(|error| Refusal::unreadable(&error))?;
            if read == 0 {
                return Ok(None);
            }
            self.number += 1;
            if !self.line.trim_ascii().is_empty() {
                return Ok(Some(&self.line));
            }
        }
    }

    fn is_unfinished(&self) -> bool {
        !self.line.ends_with(b"\n")
    }
}

struct Notes {
    given_title: Option<String>,
    own_title: Option<String>,
    branch: Option<String>,
    last_active_at: Option<u64>,
    modified_at: u64,
    turns: Vec<Turn>,
    redacted_lines: usize,
    hidden_items: usize,
    unread_lines: usize,
}

impl Notes {
    fn new(modified: Option<SystemTime>) -> Self {
        let modified_at = modified
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
            .unwrap_or_default();
        Self {
            given_title: None,
            own_title: None,
            branch: None,
            last_active_at: None,
            modified_at,
            turns: Vec::new(),
            redacted_lines: 0,
            hidden_items: 0,
            unread_lines: 0,
        }
    }

    fn see_time(&mut self, timestamp: Option<&str>) {
        if let Some(at) = timestamp.and_then(milliseconds) {
            self.last_active_at = Some(self.last_active_at.map_or(at, |last| last.max(at)));
        }
    }

    fn say(&mut self, speaker: Speaker, text: &str) {
        let (text, redacted) = hide_secrets(text.trim());
        self.redacted_lines += redacted;
        let at = self.last_active_at.unwrap_or(self.modified_at);
        match self.turns.last_mut() {
            Some(turn) if speaker == Speaker::Agent && turn.speaker == speaker => {
                turn.text.push_str("\n\n");
                turn.text.push_str(&text);
                turn.at = at;
            }
            _ => self.turns.push(Turn {
                speaker,
                text,
                at,
                omitted_characters: 0,
            }),
        }
    }

    fn finish(mut self) -> Transcript {
        let first_question = || {
            let mut asked = self
                .turns
                .iter()
                .filter(|turn| turn.speaker == Speaker::User);
            asked.next().map(|turn| turn.text.clone())
        };
        let title = self
            .own_title
            .take()
            .or_else(|| self.given_title.take())
            .map(|title| hide_secrets(&title).0)
            .or_else(first_question)
            .unwrap_or_default();
        for turn in &mut self.turns {
            keep_end(turn);
        }
        Transcript {
            title: title
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or_default()
                .chars()
                .take(MAX_TITLE_CHARACTERS)
                .collect(),
            branch: self.branch,
            last_active_at: self.last_active_at.unwrap_or(self.modified_at),
            turns: self.turns,
            redacted_lines: self.redacted_lines,
            hidden_items: self.hidden_items,
            unread_lines: self.unread_lines,
        }
    }
}

fn keep_end(turn: &mut Turn) {
    if turn.text.len() <= MAX_TURN_CHARACTERS {
        return;
    }
    let total = turn.text.chars().count();
    turn.omitted_characters = total.saturating_sub(MAX_TURN_CHARACTERS);
    if turn.omitted_characters > 0 {
        turn.text = turn.text.chars().skip(turn.omitted_characters).collect();
    }
}

fn hide_secrets(text: &str) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let secret = secret_lines(&lines, true);
    let hidden = secret.iter().filter(|is_secret| **is_secret).count();
    let shown: Vec<&str> = lines
        .into_iter()
        .zip(secret)
        .map(|(line, is_secret)| if is_secret { REDACTED } else { line })
        .collect();
    (shown.join("\n"), hidden)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClaudeLine {
    #[serde(default, rename = "type")]
    kind: Option<String>,
    timestamp: Option<String>,
    cwd: Option<PathBuf>,
    git_branch: Option<String>,
    #[serde(default)]
    is_meta: bool,
    #[serde(default)]
    is_sidechain: bool,
    #[serde(default)]
    is_compact_summary: bool,
    tool_use_result: Option<IgnoredAny>,
    ai_title: Option<String>,
    custom_title: Option<String>,
    summary: Option<IgnoredAny>,
}

fn claude_start(file: &TranscriptFile) -> Reading<Start> {
    let id = file.path.file_stem().unwrap_or_default().to_string_lossy();
    let project = file.path.parent().and_then(Path::file_name);
    let project = project.unwrap_or_default().to_string_lossy();
    let mut lines = Lines::open(file, MAX_START_BYTES)?;
    let mut first = None;
    let mut seen = 0;
    while seen < FOLDER_RECORDS
        && let Some(bytes) = lines.next()?
    {
        let line: ClaudeLine = match serde_json::from_slice(bytes) {
            Ok(line) => line,
            Err(_) if first.is_some() => break,
            Err(error) => return Err(Refusal::at_line(&error, lines.number)),
        };
        let Some(folder) = line.cwd else { continue };
        seen += 1;
        if project_name(&folder) == project {
            first = Some(folder);
            break;
        }
        first.get_or_insert(folder);
    }
    let folder = first
        .ok_or_else(|| Refusal::new(Problem::UnknownFormat, "no record names a working folder"))?;
    Ok(Start {
        id: id.into_owned(),
        folder,
        is_subagent: false,
    })
}

fn project_name(folder: &Path) -> String {
    folder
        .to_string_lossy()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect()
}

fn claude_line(bytes: &[u8], notes: &mut Notes) -> serde_json::Result<()> {
    let line: ClaudeLine = serde_json::from_slice(bytes)?;
    let speaker = match line.kind.as_deref() {
        Some("user") => Speaker::User,
        Some("assistant") => Speaker::Agent,
        kind => {
            if kind == Some("summary") && line.summary.is_some() {
                let value: Value = serde_json::from_slice(bytes)?;
                let summary = value.get("summary").and_then(Value::as_str);
                notes.given_title = summary.map(str::to_owned);
            }
            notes.given_title = line.ai_title.or(notes.given_title.take());
            notes.own_title = line.custom_title.or(notes.own_title.take());
            return Ok(());
        }
    };
    notes.see_time(line.timestamp.as_deref());
    let branch = line.git_branch.filter(|branch| !branch.is_empty());
    notes.branch = branch.or(notes.branch.take());
    if line.tool_use_result.is_some()
        || line.is_meta
        || line.is_sidechain
        || line.is_compact_summary
    {
        notes.hidden_items += 1;
        return Ok(());
    }
    let value: Value = serde_json::from_slice(bytes)?;
    say_content(
        &value["message"]["content"],
        speaker,
        &CLAUDE_WRAPPERS,
        notes,
    );
    Ok(())
}

fn say_content(content: &Value, speaker: Speaker, wrappers: &[&str], notes: &mut Notes) {
    let mut parts = Vec::new();
    match content {
        Value::String(text) => parts.push(text.as_str()),
        Value::Array(blocks) => {
            for block in blocks {
                match block["text"].as_str() {
                    Some(text) => parts.push(text),
                    None => notes.hidden_items += 1,
                }
            }
        }
        _ => notes.hidden_items += 1,
    }
    let mut spoken = Vec::new();
    for part in parts {
        let part = part.trim();
        let is_wrapper =
            speaker == Speaker::User && wrappers.iter().any(|wrapper| part.starts_with(wrapper));
        if is_wrapper {
            notes.hidden_items += 1;
        } else if !part.is_empty() {
            spoken.push(part);
        }
    }
    if !spoken.is_empty() {
        notes.say(speaker, &spoken.join("\n\n"));
    }
}

#[derive(Deserialize)]
struct CodexLine {
    #[serde(rename = "type")]
    kind: String,
    timestamp: Option<String>,
    payload: Option<CodexPayload>,
}

#[derive(Deserialize)]
struct CodexPayload {
    #[serde(default, rename = "type")]
    kind: Option<String>,
    role: Option<String>,
}

fn codex_start(file: &TranscriptFile) -> Reading<Start> {
    let unknown = || {
        Refusal::new(
            Problem::UnknownFormat,
            "the first record is not session_meta with an ID and a working folder",
        )
    };
    let mut lines = Lines::open(file, MAX_START_BYTES)?;
    let bytes = lines.next()?.ok_or_else(unknown)?;
    let line: Value = serde_json::from_slice(bytes).map_err(|error| Refusal::at_line(&error, 1))?;
    let payload = &line["payload"];
    if line["type"] != "session_meta" {
        return Err(unknown());
    }
    let text = |name: &str| payload[name].as_str().ok_or_else(unknown);
    Ok(Start {
        id: text("id")?.to_owned(),
        folder: PathBuf::from(text("cwd")?),
        is_subagent: payload["source"].is_object() || payload["thread_source"] == "subagent",
    })
}

fn codex_line(bytes: &[u8], notes: &mut Notes) -> serde_json::Result<()> {
    let line: CodexLine = serde_json::from_slice(bytes)?;
    if line.kind == "session_meta" {
        let value: Value = serde_json::from_slice(bytes)?;
        let branch = value["payload"]["git"]["branch"].as_str();
        notes.branch = branch.map(str::to_owned).or(notes.branch.take());
        return Ok(());
    }
    let Some(payload) = line.payload.filter(|_| line.kind == "response_item") else {
        return Ok(());
    };
    notes.see_time(line.timestamp.as_deref());
    let speaker = match (payload.kind.as_deref(), payload.role.as_deref()) {
        (Some("message"), Some("user")) => Speaker::User,
        (Some("message"), Some("assistant")) => Speaker::Agent,
        _ => {
            notes.hidden_items += 1;
            return Ok(());
        }
    };
    let mut value: Value = serde_json::from_slice(bytes)?;
    let content = &mut value["payload"]["content"];
    if speaker == Speaker::User
        && let Some(blocks) = content.as_array_mut()
    {
        for block in blocks {
            if let Some(text) = block["text"].as_str()
                && text.starts_with(IDE_CONTEXT)
                && let Some((_, request)) = text.split_once(IDE_REQUEST)
                && let Some((_, request)) = request.split_once('\n')
            {
                block["text"] = Value::from(request);
            }
        }
    }
    say_content(content, speaker, &CODEX_WRAPPERS, notes);
    Ok(())
}

pub(crate) fn milliseconds(timestamp: &str) -> Option<u64> {
    let (date, time) = timestamp.strip_suffix('Z')?.split_once('T')?;
    let mut date = date.splitn(3, '-').map(|part| part.parse::<u64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let mut time = time.splitn(3, ':').map(|part| part.parse::<u64>().ok());
    let (hour, minute, second) = (time.next()??, time.next()??, time.next()??);
    let is_valid = (1970..=9999).contains(&year)
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second <= 60;
    if !is_valid {
        return None;
    }
    let shifted = if month > 2 { year } else { year - 1 };
    let from_march = (month + 9) % 12;
    let days = 365 * shifted + shifted / 4 - shifted / 100
        + shifted / 400
        + (153 * from_march + 2) / 5
        + day
        - 1;
    let thousandths: String = fraction.chars().chain("000".chars()).take(3).collect();
    let seconds = (days.checked_sub(719_468)?) * 86_400 + hour * 3600 + minute * 60 + second;
    Some(seconds * 1000 + thousandths.parse::<u64>().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn đổi_mốc_thời_gian_thành_mili_giây() {
        for (text, expected) in [
            ("1970-01-01T00:00:00Z", Some(0)),
            ("2000-02-29T00:00:00.5Z", Some(951_782_400_500)),
            ("2024-12-31T23:59:59.123456Z", Some(1_735_689_599_123)),
            ("2100-03-01T00:00:00Z", Some(4_107_542_400_000)),
            ("2024-13-01T00:00:00Z", None),
            ("2024-12-31T23:59:59+07:00", None),
            ("hôm qua", None),
        ] {
            assert_eq!(milliseconds(text), expected, "{text}");
        }
    }

    #[test]
    fn tên_thư_mục_dự_án_của_claude_thay_ký_tự_lạ_bằng_gạch() {
        assert_eq!(project_name(Path::new("/a b/c.d_e")), "-a-b-c-d-e");
    }
}
