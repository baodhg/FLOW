use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{DiffReport, checked_out_branch, common_commit, read};
use crate::git_history::{FileVersion, file_diff};
use crate::git_write::{Discarded, Pending, Writer, git_file, pending, rebased_branch};
use crate::workspace::{REDACTED, is_config_path, read_new_text, secret_lines, secret_skip_reason};

const CONTEXT_LINES: usize = 3;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictSide {
    Current,
    Incoming,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ConflictEnd {
    pub branch: Option<String>,
    pub commit: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConflictFile {
    pub path: String,
    pub state: String,
    pub is_resolved: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Conflicts {
    pub operation: Option<Pending>,
    pub current: ConflictEnd,
    pub incoming: ConflictEnd,
    pub files: Vec<ConflictFile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HunkSide {
    pub first_line: Option<usize>,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConflictHunk {
    pub before: Vec<String>,
    pub current: HunkSide,
    pub incoming: HunkSide,
    pub after: Vec<String>,
    pub redacted_lines: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Conflict {
    pub path: String,
    pub revision: String,
    pub hunks: Vec<ConflictHunk>,
    pub change: Option<DiffReport>,
    pub skipped: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Take {
    Current,
    Incoming,
    Both,
    Text { text: String },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Solution {
    Hunks { takes: Vec<Take> },
    Side { side: ConflictSide },
}

enum Part<'t> {
    Text(Vec<&'t str>),
    Hunk {
        current: Vec<&'t str>,
        incoming: Vec<&'t str>,
    },
}

#[derive(PartialEq)]
enum Mark {
    Current,
    Base,
    Middle,
    Incoming,
}

fn mark(line: &str, size: usize) -> Option<Mark> {
    let line = line.trim_end_matches(['\n', '\r']);
    let sign = line.chars().next()?;
    let rest = line.trim_start_matches(sign);
    let is_marker = line.len() - rest.len() == size && (rest.is_empty() || rest.starts_with(' '));
    match sign {
        '<' if is_marker => Some(Mark::Current),
        '|' if is_marker => Some(Mark::Base),
        '=' if is_marker && rest.is_empty() => Some(Mark::Middle),
        '>' if is_marker => Some(Mark::Incoming),
        _ => None,
    }
}

fn parts(text: &str, size: Option<usize>) -> Result<Vec<Part<'_>>> {
    let broken = || {
        Error::new(
            ErrorCode::InvalidArgument,
            "conflict markers are incomplete",
        )
    };
    let mut parts = vec![Part::Text(Vec::new())];
    let mut within = None;
    for line in text.split_inclusive('\n') {
        match (size.and_then(|size| mark(line, size)), &within) {
            (Some(Mark::Current), None) => {
                parts.push(Part::Hunk {
                    current: Vec::new(),
                    incoming: Vec::new(),
                });
                within = Some(Mark::Current);
            }
            (Some(Mark::Base), Some(Mark::Current)) => within = Some(Mark::Base),
            (Some(Mark::Middle), Some(Mark::Current | Mark::Base)) => within = Some(Mark::Middle),
            (Some(Mark::Incoming), Some(Mark::Middle)) => {
                parts.push(Part::Text(Vec::new()));
                within = None;
            }
            (Some(Mark::Current | Mark::Incoming), _) => return Err(broken()),
            _ => match (parts.last_mut(), &within) {
                (Some(Part::Text(lines)), _) => lines.push(line),
                (Some(Part::Hunk { current, .. }), Some(Mark::Current)) => current.push(line),
                (Some(Part::Hunk { incoming, .. }), Some(Mark::Middle)) => incoming.push(line),
                _ => {}
            },
        }
    }
    require(within.is_none(), ErrorCode::InvalidArgument, || {
        "conflict markers are incomplete".to_owned()
    })?;
    Ok(parts)
}

fn state_of(stages: &[u8]) -> &'static str {
    match stages {
        [1] => "DD",
        [2] => "AU",
        [1, 3] => "DU",
        [1, 2] => "UD",
        [3] => "UA",
        [2, 3] => "AA",
        _ => "UU",
    }
}

fn stages(worktree: &Path, listing: &str, path: Option<&str>) -> Result<BTreeMap<String, Vec<u8>>> {
    let place = path.map(|path| format!(":(top,literal){path}"));
    let mut args = vec!["ls-files", "--full-name", listing, "-z", "--"];
    args.push(place.as_deref().unwrap_or(":/"));
    let mut found = BTreeMap::<String, Vec<u8>>::new();
    for entry in read(worktree, &args)?.split_terminator('\0') {
        let Some((meta, path)) = entry.split_once('\t') else {
            continue;
        };
        let stage = meta
            .rsplit(' ')
            .next()
            .and_then(|stage| stage.parse::<u8>().ok());
        found.entry(path.to_owned()).or_default().extend(stage);
    }
    Ok(found)
}

pub fn conflicts(worktree: &Path) -> Result<Conflicts> {
    let operation = pending(worktree)?;
    let (current, incoming) = ends(worktree, operation)?;
    let open = stages(worktree, "--unmerged", None)?;
    let mut settled = stages(worktree, "--resolve-undo", None)?;
    settled.retain(|path, _| !open.contains_key(path) && (operation.is_some() || !open.is_empty()));
    let files = |found: BTreeMap<String, Vec<u8>>, is_resolved| {
        found.into_iter().map(move |(path, stages)| ConflictFile {
            path,
            state: state_of(&stages).to_owned(),
            is_resolved,
        })
    };
    Ok(Conflicts {
        operation,
        current,
        incoming,
        files: files(open, false).chain(files(settled, true)).collect(),
    })
}

fn commit_of(worktree: &Path, name: &str) -> Option<String> {
    let spec = format!("{name}^{{commit}}");
    let found = read(worktree, &["rev-parse", "--verify", "--quiet", &spec]).ok()?;
    Some(found.trim_end().to_owned())
}

fn branch_at(worktree: &Path, commit: &str, except: Option<&str>) -> Option<String> {
    let hint = git_file(worktree, "MERGE_MSG").unwrap_or_default();
    let named = |filter: String, places: &[&str]| {
        let mut args = vec!["for-each-ref", "--format=%(refname)", &filter];
        args.extend(places);
        let found = read(worktree, &args).unwrap_or_default();
        let names = found
            .lines()
            .filter_map(|name| {
                name.strip_prefix("refs/heads/")
                    .or_else(|| name.strip_prefix("refs/remotes/"))
            })
            .filter(|name| Some(*name) != except && !name.ends_with("/HEAD"))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let hinted = names
            .iter()
            .find(|name| hint.contains(&format!("'{name}'")));
        hinted.or(names.first()).cloned()
    };
    named(
        format!("--points-at={commit}"),
        &["refs/heads", "refs/remotes"],
    )
    .or_else(|| {
        named(
            format!("--contains={commit}"),
            &["refs/heads", "refs/remotes"],
        )
    })
}

fn ends(worktree: &Path, operation: Option<Pending>) -> Result<(ConflictEnd, ConflictEnd)> {
    let head = commit_of(worktree, "HEAD");
    let here = ConflictEnd {
        branch: checked_out_branch(worktree),
        commit: head.clone(),
    };
    let from = |name: &str| {
        let commit = commit_of(worktree, name);
        ConflictEnd {
            branch: commit
                .as_deref()
                .and_then(|commit| branch_at(worktree, commit, here.branch.as_deref())),
            commit,
        }
    };
    Ok(match operation {
        Some(Pending::Rebase) => {
            let own = rebased_branch(worktree);
            let onto = ["rebase-merge/onto", "rebase-apply/onto"]
                .iter()
                .find_map(|name| git_file(worktree, name));
            let target = onto.and_then(|onto| branch_at(worktree, &onto, own.as_deref()));
            (
                ConflictEnd {
                    branch: target,
                    commit: head,
                },
                ConflictEnd {
                    branch: own,
                    commit: commit_of(worktree, "REBASE_HEAD"),
                },
            )
        }
        Some(Pending::Merge) => (here.clone(), from("MERGE_HEAD")),
        Some(Pending::CherryPick) => (here.clone(), from("CHERRY_PICK_HEAD")),
        Some(Pending::Revert) => (
            here,
            ConflictEnd {
                branch: None,
                commit: commit_of(worktree, "REVERT_HEAD"),
            },
        ),
        None => (here, ConflictEnd::default()),
    })
}

fn change_of(
    worktree: &Path,
    path: &str,
    side: ConflictSide,
    operation: Option<Pending>,
) -> Result<Option<DiffReport>> {
    let (current, incoming) = ends(worktree, operation)?;
    let (Some(current), Some(incoming)) = (current.commit, incoming.commit) else {
        return Ok(None);
    };
    let parent = || commit_of(worktree, &format!("{incoming}^"));
    let (base, arriving) = match operation {
        Some(Pending::Revert) => (Some(incoming.clone()), parent()),
        Some(Pending::Merge) => (
            common_commit(worktree, &current, &incoming),
            Some(incoming.clone()),
        ),
        _ => (parent(), Some(incoming.clone())),
    };
    let after = match side {
        ConflictSide::Current => Some(current),
        ConflictSide::Incoming => arriving,
    };
    let (Some(base), Some(after)) = (base, after) else {
        return Ok(None);
    };
    let version = |commit| FileVersion::Commit { commit };
    file_diff(worktree, path, Some(&version(base)), &version(after), false).map(Some)
}

fn revision_of(worktree: &Path, path: &str, bytes: Option<&[u8]>) -> Result<String> {
    let place = format!(":(top,literal){path}");
    let stages = read(worktree, &["ls-files", "--unmerged", "-z", "--", &place])?;
    let mut digest = Sha256::new();
    digest.update(stages);
    digest.update([u8::from(bytes.is_some())]);
    digest.update(bytes.unwrap_or_default());
    let digest = digest.finalize();
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn plain(line: &&str) -> String {
    line.trim_end_matches(['\n', '\r']).to_owned()
}

struct Finder {
    lines: Vec<String>,
    from: usize,
}

impl Finder {
    fn open(worktree: &Path, stage: u8, path: &str) -> Self {
        let object = format!(":{stage}:{path}");
        let text = read(worktree, &["cat-file", "blob", &object]).unwrap_or_default();
        Self {
            lines: text
                .split_inclusive('\n')
                .map(|line| plain(&line))
                .collect(),
            from: 0,
        }
    }

    fn find(&mut self, wanted: &[String]) -> Option<usize> {
        if wanted.is_empty() {
            return None;
        }
        let found = self
            .lines
            .get(self.from..)?
            .windows(wanted.len())
            .position(|lines| lines == wanted)?;
        let first = self.from + found;
        self.from = first + wanted.len();
        Some(first + 1)
    }
}

fn hidden(path: &str, lines: &[&[String]]) -> Vec<bool> {
    let flat: Vec<&str> = lines
        .iter()
        .copied()
        .flatten()
        .map(String::as_str)
        .collect();
    secret_lines(&flat, is_config_path(path))
}

fn hunks_of(worktree: &Path, path: &str, parts: &[Part<'_>]) -> Vec<ConflictHunk> {
    let mut ours = Finder::open(worktree, 2, path);
    let mut theirs = Finder::open(worktree, 3, path);
    let mut hunks = Vec::new();
    for around in parts.windows(3) {
        let [
            Part::Text(before),
            Part::Hunk { current, incoming },
            Part::Text(after),
        ] = around
        else {
            continue;
        };
        let texts = |lines: &[&str]| lines.iter().map(plain).collect::<Vec<_>>();
        let mut hunk = ConflictHunk {
            before: texts(&before[before.len().saturating_sub(CONTEXT_LINES)..]),
            current: HunkSide {
                first_line: None,
                lines: texts(current),
            },
            incoming: HunkSide {
                first_line: None,
                lines: texts(incoming),
            },
            after: texts(&after[..after.len().min(CONTEXT_LINES)]),
            redacted_lines: 0,
        };
        hunk.current.first_line = ours.find(&hunk.current.lines);
        hunk.incoming.first_line = theirs.find(&hunk.incoming.lines);
        redact(path, &mut hunk);
        hunks.push(hunk);
    }
    hunks
}

fn redact(path: &str, hunk: &mut ConflictHunk) {
    let left = hidden(path, &[&hunk.before, &hunk.current.lines, &hunk.after]);
    let right = hidden(path, &[&hunk.before, &hunk.incoming.lines, &hunk.after]);
    let (above, ours, theirs) = (
        hunk.before.len(),
        hunk.current.lines.len(),
        hunk.incoming.lines.len(),
    );
    let mut hide = |line: &mut String, is_secret: bool| {
        if is_secret {
            REDACTED.clone_into(line);
            hunk.redacted_lines += 1;
        }
    };
    for (at, line) in hunk.before.iter_mut().enumerate() {
        hide(line, left[at] || right[at]);
    }
    for (at, line) in hunk.current.lines.iter_mut().enumerate() {
        hide(line, left[above + at]);
    }
    for (at, line) in hunk.incoming.lines.iter_mut().enumerate() {
        hide(line, right[above + at]);
    }
    for (at, line) in hunk.after.iter_mut().enumerate() {
        hide(line, left[above + ours + at] || right[above + theirs + at]);
    }
}

fn unmerged(worktree: &Path, path: &str) -> Result<Vec<u8>> {
    stages(worktree, "--unmerged", Some(path))?
        .remove(path)
        .ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                format!("{path} has no conflict"),
            )
        })
}

pub fn side_texts(worktree: &Path, path: &str) -> [Option<String>; 2] {
    [2, 3].map(|stage| read(worktree, &["cat-file", "blob", &format!(":{stage}:{path}")]).ok())
}

pub fn conflict(worktree: &Path, path: &str) -> Result<Conflict> {
    let writer = Writer::open(worktree, &[])?;
    let file = writer.locate(path)?;
    let stages = unmerged(&writer.top, path)?;
    let bytes = fs::read(&file).ok();
    let mut found = Conflict {
        path: path.to_owned(),
        revision: revision_of(&writer.top, path, bytes.as_deref())?,
        hunks: Vec::new(),
        change: None,
        skipped: secret_skip_reason(path).map(str::to_owned),
    };
    if found.skipped.is_some() {
        return Ok(found);
    }
    let side = match (stages.contains(&2), stages.contains(&3)) {
        (true, true) => None,
        (true, false) => Some(ConflictSide::Current),
        (false, true) => Some(ConflictSide::Incoming),
        (false, false) => return Ok(found),
    };
    if let Some(side) = side {
        found.change = change_of(&writer.top, path, side, pending(&writer.top)?)?;
        return Ok(found);
    }
    match read_new_text(&file) {
        Ok(text) => {
            let size = writer.marker_size(path, text.as_bytes())?;
            found.hunks = hunks_of(&writer.top, path, &parts(&text, size)?);
        }
        Err(reason) => found.skipped = Some(reason.to_string()),
    }
    Ok(found)
}

fn solved(
    path: &str,
    text: &str,
    parts: &[Part<'_>],
    takes: &[Take],
    shown: &[ConflictHunk],
) -> Result<String> {
    require(
        takes.len() == shown.len(),
        ErrorCode::InvalidArgument,
        || {
            format!(
                "{path} has {} conflicts; {} were answered",
                shown.len(),
                takes.len()
            )
        },
    )?;
    let mut answers = takes.iter().zip(shown);
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut result = String::with_capacity(text.len());
    for part in parts {
        let (current, incoming) = match part {
            Part::Text(lines) => {
                result.extend(lines.iter().copied());
                continue;
            }
            Part::Hunk { current, incoming } => (current, incoming),
        };
        let Some((take, hunk)) = answers.next() else {
            continue;
        };
        match take {
            Take::Current => result.extend(current.iter().copied()),
            Take::Incoming => result.extend(incoming.iter().copied()),
            Take::Both => result.extend(current.iter().chain(incoming).copied()),
            Take::Text { text } => {
                require(hunk.redacted_lines == 0, ErrorCode::InvalidArgument, || {
                    format!("{path} hides secrets in this conflict; choose a side")
                })?;
                for line in text.lines() {
                    result.push_str(line);
                    result.push_str(end);
                }
            }
        }
    }
    Ok(result)
}

impl Writer<'_> {
    pub fn resolve(&self, path: &str, revision: &str, solution: &Solution) -> Result<Discarded> {
        let file = self.locate(path)?;
        let shown = conflict(&self.top, path)?;
        require(
            shown.revision == revision,
            ErrorCode::InvalidArgument,
            || format!("{path} changed since it was shown; read it again"),
        )?;
        self.replace_conflicted(path, || match solution {
            Solution::Side { side } => self.take_side(path, *side),
            Solution::Hunks { takes } => {
                require(
                    shown.skipped.is_none() && shown.change.is_none(),
                    ErrorCode::InvalidArgument,
                    || format!("{path} can only be resolved by choosing a side"),
                )?;
                let text = read_new_text(&file).map_err(|reason| {
                    Error::new(ErrorCode::WorkspaceUnreadable, reason.to_string())
                })?;
                let size = self.marker_size(path, text.as_bytes())?;
                let parts = parts(&text, size)?;
                let text = solved(path, &text, &parts, takes, &shown.hunks)?;
                fs::write(&file, text).map_err(|error| {
                    Error::new(
                        ErrorCode::WorkspaceUnreadable,
                        format!("cannot write {path}"),
                    )
                    .caused_by(error)
                })?;
                self.quiet(&["add", "--", path])
            }
        })
    }

    fn take_side(&self, path: &str, side: ConflictSide) -> Result<()> {
        let (flag, stage) = match side {
            ConflictSide::Current => ("--ours", 2),
            ConflictSide::Incoming => ("--theirs", 3),
        };
        if !unmerged(&self.top, path)?.contains(&stage) {
            return self.quiet(&["rm", "--quiet", "--force", "--", path]);
        }
        self.quiet(&["checkout", flag, "--", path])?;
        self.quiet(&["add", "--", path])
    }

    pub(crate) fn reopen(&self, path: &str, head: &str) -> Result<()> {
        let known = stages(&self.top, "--resolve-undo", Some(path))?;
        let is_open = !known.is_empty() && self.text(&["rev-parse", "HEAD"])? == head;
        require(is_open, ErrorCode::InvalidArgument, || {
            format!("the resolution of {path} is already committed")
        })?;
        self.quiet(&["update-index", "--unresolve", "--", path])
    }
}
