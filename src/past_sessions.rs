use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use serde::Serialize;

use crate::error::{Error, ErrorCode, Result, require};
use crate::text::fold;
use crate::transcripts::{
    PAGE_TURNS, Problem, Refusal, Source, Transcript, TranscriptFile, Turn, check_size, find_files,
    read, read_start,
};

const MAX_QUERY_CHARACTERS: usize = 200;
const MAX_READERS: usize = 8;
const EXCERPT_BEFORE: usize = 24;
const EXCERPT_CHARACTERS: usize = 90;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub listed: usize,
    pub session_search_bytes: usize,
    pub total_search_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            listed: 500,
            session_search_bytes: 4 * 1024 * 1024,
            total_search_bytes: 64 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PastSession {
    pub id: String,
    pub agent: String,
    pub provider: String,
    pub title: String,
    pub folder: String,
    pub folder_exists: bool,
    pub worktree: Option<String>,
    pub branch: Option<String>,
    pub last_active_at: u64,
    pub turns: usize,
    pub excerpt: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkippedTranscript {
    pub path: String,
    pub reason: Problem,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptSource {
    pub agent: String,
    pub path: String,
    pub files: usize,
}

#[derive(Debug, Serialize)]
pub struct PastSessionList {
    pub sessions: Vec<PastSession>,
    pub total: usize,
    pub capped: usize,
    pub partly_searched: usize,
    pub elsewhere: usize,
    pub subagents: usize,
    pub empty: usize,
    pub sources: Vec<TranscriptSource>,
    pub skipped: Vec<SkippedTranscript>,
}

#[derive(Debug, Serialize)]
pub struct PastSessionPage {
    pub session: PastSession,
    pub path: String,
    pub turns: Vec<Turn>,
    pub earlier_turns: usize,
    pub redacted_lines: usize,
    pub hidden_items: usize,
    pub unread_lines: usize,
}

pub struct PastSessions {
    sources: Vec<Source>,
    home: PathBuf,
    limits: Limits,
    known: Mutex<Option<Known>>,
}

struct Known {
    areas: Vec<PathBuf>,
    files: Vec<KnownFile>,
    subagents: usize,
    sources: Vec<TranscriptSource>,
    skipped: Vec<SkippedTranscript>,
}

struct KnownFile {
    file: TranscriptFile,
    outcome: Outcome,
}

enum Outcome {
    Here(Box<Kept>),
    Empty,
    Elsewhere,
    Subagent,
    Refused(Refusal),
}

struct Kept {
    id: String,
    title: String,
    folder: PathBuf,
    branch: Option<String>,
    last_active_at: u64,
    turns: usize,
    searched: Vec<Searched>,
    is_partly_searched: bool,
}

struct Searched {
    text: String,
    folded: String,
}

impl PastSessions {
    pub fn new(home: PathBuf) -> Self {
        Self::with_sources(home, Source::ALL)
    }

    pub fn with_limits(home: PathBuf, limits: Limits) -> Self {
        Self {
            limits,
            ..Self::new(home)
        }
    }

    pub fn with_sources(home: PathBuf, sources: impl IntoIterator<Item = Source>) -> Self {
        Self {
            sources: Source::unique(sources),
            home,
            limits: Limits::default(),
            known: Mutex::default(),
        }
    }

    pub fn list(&self, areas: &[PathBuf], query: &str, reload: bool) -> Result<PastSessionList> {
        require(
            query.chars().count() <= MAX_QUERY_CHARACTERS,
            ErrorCode::InvalidArgument,
            || format!("the query is longer than {MAX_QUERY_CHARACTERS} characters"),
        )?;
        let wanted = folded(&spaced(query));
        self.with_known(areas, reload, |known| {
            let mut sessions = Vec::new();
            let (mut total, mut capped, mut partly_searched) = (0, 0, 0);
            let (mut elsewhere, mut empty, mut subagents) = (0, 0, known.subagents);
            for known in &known.files {
                match &known.outcome {
                    Outcome::Elsewhere => elsewhere += 1,
                    Outcome::Empty => empty += 1,
                    Outcome::Subagent => subagents += 1,
                    Outcome::Refused(_) => {}
                    Outcome::Here(kept) => {
                        total += 1;
                        partly_searched += usize::from(kept.is_partly_searched);
                        let Some(excerpt) = kept.matching(known.file.source, &wanted) else {
                            continue;
                        };
                        if sessions.len() == self.limits.listed {
                            capped += 1;
                        } else {
                            sessions.push(kept.shown(known.file.source, areas, excerpt));
                        }
                    }
                }
            }
            Ok(PastSessionList {
                sessions,
                total,
                capped,
                partly_searched,
                elsewhere,
                subagents,
                empty,
                sources: known.sources.clone(),
                skipped: known.skipped.clone(),
            })
        })
    }

    pub fn find(&self, areas: &[PathBuf], id: &str) -> Result<PastSession> {
        self.with_known(areas, false, |known| {
            let (file, kept) = known.session(id)?;
            Ok(kept.shown(file.source, areas, None))
        })
    }

    pub fn read(
        &self,
        areas: &[PathBuf],
        id: &str,
        before: Option<usize>,
    ) -> Result<PastSessionPage> {
        let (file, mut session) = self.with_known(areas, false, |known| {
            let (file, kept) = known.session(id)?;
            Ok((file.clone(), kept.shown(file.source, areas, None)))
        })?;
        let current = std::fs::metadata(&file.path).map_err(|error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                format!("cannot read the transcript of session {id}"),
            )
            .caused_by(error)
        })?;
        let file = TranscriptFile {
            bytes: current.len(),
            modified: current.modified().ok(),
            ..file
        };
        let transcript = read(&file).map_err(|refusal| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                format!(
                    "cannot read the transcript of session {id}: {}",
                    refusal.detail
                ),
            )
        })?;
        session.turns = transcript.turns.len();
        session.last_active_at = transcript.last_active_at;
        let end = before.unwrap_or(session.turns).min(session.turns);
        let start = end.saturating_sub(PAGE_TURNS);
        Ok(PastSessionPage {
            session,
            path: short_path(&self.home, &file.path),
            turns: transcript.turns.into_iter().take(end).skip(start).collect(),
            earlier_turns: start,
            redacted_lines: transcript.redacted_lines,
            hidden_items: transcript.hidden_items,
            unread_lines: transcript.unread_lines,
        })
    }

    fn with_known<T>(
        &self,
        areas: &[PathBuf],
        reload: bool,
        answer: impl FnOnce(&Known) -> Result<T>,
    ) -> Result<T> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let is_current = known.as_ref().is_some_and(|known| known.areas == areas);
        let current = match known.take() {
            Some(known) if is_current && !reload => known,
            previous => self.load(areas, previous.filter(|_| is_current)),
        };
        answer(known.insert(current))
    }

    fn load(&self, areas: &[PathBuf], previous: Option<Known>) -> Known {
        let mut files = Vec::new();
        let mut subagents = 0;
        let mut sources = Vec::new();
        let mut refused = Vec::new();
        for &source in &self.sources {
            let found = find_files(&self.home, source);
            sources.push(TranscriptSource {
                agent: source.agent().to_owned(),
                path: format!("~/{}", source.folder()),
                files: found.files.len() + found.subagents,
            });
            subagents += found.subagents;
            files.extend(found.files);
            refused.extend(found.refused);
        }
        let mut kept: HashMap<PathBuf, KnownFile> = previous
            .into_iter()
            .flat_map(|known| known.files)
            .map(|known| (known.file.path.clone(), known))
            .collect();
        let (mut known, changed): (Vec<KnownFile>, Vec<TranscriptFile>) =
            files
                .into_iter()
                .fold((Vec::new(), Vec::new()), |(mut same, mut changed), file| {
                    match kept.remove(&file.path).filter(|known| known.file == file) {
                        Some(known) => same.push(known),
                        None => changed.push(file),
                    }
                    (same, changed)
                });
        known.extend(self.read_all(changed, areas));
        known.sort_by(|one, other| {
            let order = |known: &KnownFile| std::cmp::Reverse(known.last_active_at());
            order(one)
                .cmp(&order(other))
                .then_with(|| one.file.path.cmp(&other.file.path))
        });
        self.settle(&mut known);
        let skipped = refused
            .iter()
            .map(|(path, refusal)| (path, refusal))
            .chain(known.iter().filter_map(|known| match &known.outcome {
                Outcome::Refused(refusal) => Some((&known.file.path, refusal)),
                _ => None,
            }))
            .map(|(path, refusal)| SkippedTranscript {
                path: short_path(&self.home, path),
                reason: refusal.reason,
                detail: refusal.detail.clone(),
            })
            .collect();
        Known {
            areas: areas.to_vec(),
            files: known,
            subagents,
            sources,
            skipped,
        }
    }

    fn settle(&self, known: &mut [KnownFile]) {
        let mut ids = HashSet::new();
        let mut left = self.limits.total_search_bytes;
        for known in known {
            let Outcome::Here(kept) = &mut known.outcome else {
                continue;
            };
            if !ids.insert(kept.id.clone()) {
                known.outcome = Outcome::Refused(Refusal {
                    reason: Problem::Damaged,
                    detail: format!("a newer transcript has the same session ID {}", kept.id),
                });
                continue;
            }
            let size: usize = kept.searched.iter().map(|turn| turn.text.len()).sum();
            if size > left {
                kept.searched = Vec::new();
                kept.is_partly_searched = true;
            } else {
                left -= size;
            }
        }
    }

    fn read_all(&self, files: Vec<TranscriptFile>, areas: &[PathBuf]) -> Vec<KnownFile> {
        let readers = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(MAX_READERS);
        let next = AtomicUsize::new(0);
        let read = Mutex::new(Vec::with_capacity(files.len()));
        thread::scope(|scope| {
            for _ in 0..readers {
                scope.spawn(|| {
                    while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let outcome = self.outcome(file, areas).unwrap_or_else(Outcome::Refused);
                        read.lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(KnownFile {
                                file: file.clone(),
                                outcome,
                            });
                    }
                });
            }
        });
        read.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    fn outcome(
        &self,
        file: &TranscriptFile,
        areas: &[PathBuf],
    ) -> std::result::Result<Outcome, Refusal> {
        let start = read_start(file)?;
        if start.is_subagent {
            return Ok(Outcome::Subagent);
        }
        let Some(folder) = settled(&start.folder).filter(|folder| is_inside(folder, areas)) else {
            return Ok(Outcome::Elsewhere);
        };
        check_size(file)?;
        let transcript = read(file)?;
        if transcript.turns.is_empty() {
            return Ok(Outcome::Empty);
        }
        Ok(Outcome::Here(Box::new(Kept::new(
            start.id,
            folder,
            transcript,
            self.limits.session_search_bytes,
        ))))
    }
}

impl Known {
    fn session(&self, id: &str) -> Result<(&TranscriptFile, &Kept)> {
        self.files
            .iter()
            .find_map(|known| match &known.outcome {
                Outcome::Here(kept) if kept.id == id => Some((&known.file, &**kept)),
                _ => None,
            })
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    format!("no past session in this folder has the ID {id:?}"),
                )
            })
    }
}

impl KnownFile {
    fn last_active_at(&self) -> u64 {
        match &self.outcome {
            Outcome::Here(kept) => kept.last_active_at,
            _ => 0,
        }
    }
}

impl Kept {
    fn new(id: String, folder: PathBuf, transcript: Transcript, limit: usize) -> Self {
        let turns = transcript.turns.len();
        let mut searched = Vec::new();
        let mut left = limit;
        let mut is_partly_searched = false;
        for turn in transcript.turns.into_iter().rev() {
            is_partly_searched |= turn.omitted_characters > 0;
            let text = spaced(&turn.text);
            if text.len() > left {
                is_partly_searched = true;
                break;
            }
            left -= text.len();
            searched.push(Searched {
                folded: folded(&text),
                text,
            });
        }
        Self {
            id,
            title: transcript.title,
            folder,
            branch: transcript.branch,
            last_active_at: transcript.last_active_at,
            turns,
            searched,
            is_partly_searched,
        }
    }

    fn matching(&self, source: Source, wanted: &str) -> Option<Option<String>> {
        if wanted.is_empty() {
            return Some(None);
        }
        let inside = self
            .searched
            .iter()
            .find(|turn| turn.folded.contains(wanted))
            .and_then(|turn| excerpt(&turn.text, wanted));
        let is_named = || {
            let folder = self.folder.file_name().unwrap_or_default();
            [
                self.title.as_str(),
                self.branch.as_deref().unwrap_or_default(),
                &folder.to_string_lossy(),
                source.agent(),
            ]
            .iter()
            .any(|name| folded(name).contains(wanted))
        };
        (inside.is_some() || is_named()).then_some(inside)
    }

    fn shown(&self, source: Source, areas: &[PathBuf], excerpt: Option<String>) -> PastSession {
        let folder_exists = is_still_inside(&self.folder, areas);
        PastSession {
            id: self.id.clone(),
            agent: source.agent().to_owned(),
            provider: source.provider().to_owned(),
            title: self.title.clone(),
            folder: self.folder.to_string_lossy().into_owned(),
            folder_exists,
            worktree: folder_exists
                .then(|| worktree_of(&self.folder, areas))
                .flatten()
                .map(|worktree| worktree.to_string_lossy().into_owned()),
            branch: self.branch.clone(),
            last_active_at: self.last_active_at,
            turns: self.turns,
            excerpt,
        }
    }
}

fn settled(folder: &Path) -> Option<PathBuf> {
    if !folder.is_absolute() {
        return None;
    }
    if let Ok(folder) = folder.canonicalize() {
        return Some(folder);
    }
    if folder
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return None;
    }
    folder.ancestors().skip(1).find_map(|ancestor| {
        let rest = folder.strip_prefix(ancestor).ok()?;
        Some(ancestor.canonicalize().ok()?.join(rest))
    })
}

fn is_inside(folder: &Path, areas: &[PathBuf]) -> bool {
    areas.iter().any(|area| folder.starts_with(area))
}

fn is_still_inside(folder: &Path, areas: &[PathBuf]) -> bool {
    folder
        .canonicalize()
        .is_ok_and(|folder| folder.is_dir() && is_inside(&folder, areas))
}

pub(crate) fn worktree_of(folder: &Path, areas: &[PathBuf]) -> Option<PathBuf> {
    folder
        .ancestors()
        .take_while(|ancestor| is_inside(ancestor, areas))
        .find(|ancestor| ancestor.join(".git").exists())
        .map(Path::to_path_buf)
}

fn short_path(home: &Path, path: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(inside) => format!("~/{}", inside.display()),
        Err(_) => path.display().to_string(),
    }
}

fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn folded(text: &str) -> String {
    fold(text).to_lowercase()
}

fn excerpt(text: &str, wanted: &str) -> Option<String> {
    let mut whole = String::with_capacity(text.len());
    let mut starts = Vec::new();
    for character in text.chars() {
        starts.push(whole.len());
        whole.push_str(&folded(character.encode_utf8(&mut [0; 4])));
    }
    let at = whole.find(wanted)?;
    let found = starts
        .partition_point(|start| *start <= at)
        .saturating_sub(1);
    let first = found.saturating_sub(EXCERPT_BEFORE);
    let last = (first + EXCERPT_CHARACTERS).min(starts.len());
    let shown: String = text.chars().take(last).skip(first).collect();
    Some(format!(
        "{}{shown}{}",
        if first > 0 { "…" } else { "" },
        if last < starts.len() { "…" } else { "" }
    ))
}
