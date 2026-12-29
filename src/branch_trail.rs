use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::changed_paths::{self, ChangedPath, PathsReading};
use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{self, DiffReport};
use crate::git_branches::without_pin;
use crate::process::run_git;

const GIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
const RECONCILE_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BranchRef {
    pub name: String,
    pub head: String,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct StartPoint {
    pub worktree: String,
    pub branch: Option<String>,
    pub detached: bool,
    pub head: String,
    pub branches: Vec<BranchRef>,
    pub changed_files: usize,
    #[serde(skip)]
    #[schemars(skip)]
    watch: Vec<FileStamp>,
    #[serde(skip)]
    #[schemars(skip)]
    reflog_offset: Option<u64>,
    #[serde(skip)]
    #[schemars(skip)]
    paths: PathsReading,
    #[serde(skip)]
    #[schemars(skip)]
    captured_at: SystemTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedStart {
    worktree: String,
    branch: Option<String>,
    detached: bool,
    head: String,
    branches: Vec<BranchRef>,
    changed_files: usize,
    watch: Vec<FileStamp>,
    reflog_offset: Option<u64>,
    paths: std::result::Result<Vec<ChangedPath>, String>,
    captured_at: SystemTime,
}

impl From<&StartPoint> for SavedStart {
    fn from(start: &StartPoint) -> Self {
        Self {
            worktree: start.worktree.clone(),
            branch: start.branch.clone(),
            detached: start.detached,
            head: start.head.clone(),
            branches: start.branches.clone(),
            changed_files: start.changed_files,
            watch: start.watch.clone(),
            reflog_offset: start.reflog_offset,
            paths: start.paths.clone().map_err(|error| error.to_string()),
            captured_at: start.captured_at,
        }
    }
}

impl From<SavedStart> for StartPoint {
    fn from(saved: SavedStart) -> Self {
        Self {
            worktree: saved.worktree,
            branch: saved.branch,
            detached: saved.detached,
            head: saved.head,
            branches: saved.branches,
            changed_files: saved.changed_files,
            watch: saved.watch,
            reflog_offset: saved.reflog_offset,
            paths: saved
                .paths
                .map_err(|reason| Arc::new(Error::new(ErrorCode::WorkspaceUnreadable, reason))),
            captured_at: saved.captured_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BranchStep {
    pub operation: BranchStepOperation,
    pub from_branch: Option<String>,
    pub to_branch: Option<String>,
    pub onto: Option<String>,
    pub commits_on_from: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BranchStepOperation {
    Checkout,
    Rebase,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BranchTrail {
    pub worktree: String,
    pub start_head: String,
    pub current_head: String,
    pub steps: Vec<BranchStep>,
    pub current_branch_commits: i64,
    pub new_branches: Vec<BranchRef>,
    pub changed_branches: Vec<BranchRef>,
    pub unrecognized_entries: usize,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct WorktreeState {
    pub branch: Option<String>,
    pub detached: bool,
    pub head: String,
    pub branches: Vec<BranchRef>,
    pub changed_files: usize,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct BranchPoll {
    pub worktree: String,
    pub current: WorktreeState,
    pub changed: bool,
    pub branch_changed: bool,
}

#[derive(Debug, Clone)]
pub struct PollSnapshot {
    worktree: String,
    state: WorktreeState,
    watch: Vec<FileStamp>,
    last_reconcile: Instant,
    pub paths: PathsReading,
    pub read_at: SystemTime,
    pub is_fresh: bool,
    pub refs_changed: bool,
}

impl PollSnapshot {
    pub fn trail(&self, start: &StartPoint) -> Result<BranchTrail> {
        if self.worktree != start.worktree {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "poll belongs to another worktree",
            ));
        }
        let path = git_path(Path::new(&start.worktree), "logs/HEAD")?;
        let length = self
            .watch
            .iter()
            .find(|stamp| stamp.path == path)
            .and_then(|stamp| stamp.length)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::WorkspaceUnreadable,
                    "worktree HEAD reflog was unavailable at poll time",
                )
            })?;
        read_trail(start, &path, Some((length, &self.state)))
    }

    pub fn with_elapsed(mut self, elapsed: Duration) -> Self {
        self.last_reconcile = Instant::now() - elapsed;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DiffMode {
    SinceStart,
    AgainstBase,
    Uncommitted,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct LabeledDiff {
    pub mode: DiffMode,
    pub start_point_is_ancestor: Option<bool>,
    pub fallback_reason: Option<String>,
    pub report: DiffReport,
}

impl StartPoint {
    pub fn capture(worktree: &Path) -> Result<Self> {
        capture(worktree)
    }

    pub fn paths(&self) -> &PathsReading {
        &self.paths
    }

    pub fn known_head(&self, branch: Option<&str>) -> Option<&str> {
        if branch == self.branch.as_deref() {
            return Some(&self.head);
        }
        let mut branches = self.branches.iter();
        let found = branches.find(|entry| Some(entry.name.as_str()) == branch)?;
        Some(&found.head)
    }

    pub fn commit_for(&self, branch: Option<&str>, head: &str) -> Result<String> {
        if let Some(known) = self.known_head(branch) {
            return Ok(known.to_owned());
        }
        let common = git_read(Path::new(&self.worktree), &["merge-base", &self.head, head])?;
        Ok(common.trim().to_owned())
    }

    pub fn captured_at(&self) -> SystemTime {
        self.captured_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FileStamp {
    path: PathBuf,
    length: Option<u64>,
    modified: Option<SystemTime>,
    branches: Vec<PathBuf>,
}

pub fn capture(worktree: &Path) -> Result<StartPoint> {
    let captured_at = SystemTime::now();
    let path = canonical_worktree(worktree)?;
    let state = read_state(&path)?;
    let (watch, reflog_offset) = watch_paths(&path)?;
    Ok(StartPoint {
        worktree: state.worktree,
        branch: state.branch,
        detached: state.detached,
        head: state.head,
        branches: state.branches,
        changed_files: state.changed_files,
        watch,
        reflog_offset,
        paths: state.paths,
        captured_at,
    })
}

pub fn trail(start: &StartPoint) -> Result<BranchTrail> {
    let path = git_path(Path::new(&start.worktree), "logs/HEAD")?;
    read_trail(start, &path, None)
}

fn read_trail(
    start: &StartPoint,
    reflog_path: &Path,
    polled: Option<(u64, &WorktreeState)>,
) -> Result<BranchTrail> {
    let path = PathBuf::from(&start.worktree);
    let offset = start.reflog_offset.ok_or_else(|| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "worktree HEAD reflog is unavailable; branch history cannot be read",
        )
        .caused_by("HEAD reflog was not present when the start point was captured")
    })?;
    let bytes = fs::read(reflog_path).map_err(|error| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot read worktree HEAD reflog",
        )
        .caused_by(error)
    })?;
    let bytes = match polled {
        Some((length, _)) => bytes.get(..length as usize).ok_or_else(|| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "worktree HEAD reflog shortened after poll",
            )
        })?,
        None => &bytes,
    };
    let offset = usize::try_from(offset).unwrap_or(usize::MAX);
    if bytes.len() < offset {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "worktree HEAD reflog was truncated after the start point",
        )
        .caused_by("reflog history after the start point is unavailable"));
    }
    let text = std::str::from_utf8(&bytes[offset..]).map_err(|error| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "worktree HEAD reflog contains invalid text",
        )
        .caused_by(error)
    })?;
    let fresh;
    let (head, branches) = if let Some((_, state)) = polled {
        let recorded_head = match text.lines().next_back() {
            Some(line) => line.split_whitespace().nth(1),
            None => Some(start.head.as_str()),
        };
        if recorded_head != Some(state.head.as_str()) {
            return Err(Error::new(
                ErrorCode::WorkspaceUnreadable,
                "worktree HEAD reflog does not match the polled HEAD",
            ));
        }
        (&state.head, &state.branches)
    } else {
        fresh = read_state(&path)?;
        (&fresh.head, &fresh.branches)
    };
    let mut steps = Vec::new();
    let mut branch = start.branch.clone();
    let mut commits_on_branch = 0_i64;
    let mut unrecognized_entries = 0;
    let mut rebase: Option<(String, Option<String>)> = None;
    for line in text.lines() {
        let Some((old, new, message)) = parse_reflog_entry(line) else {
            unrecognized_entries += 1;
            continue;
        };
        if let Some((from, to)) = parse_checkout(message, &start.branches, branches) {
            steps.push(BranchStep {
                operation: BranchStepOperation::Checkout,
                from_branch: from,
                to_branch: to.clone(),
                onto: None,
                commits_on_from: commits_on_branch,
            });
            branch = to;
            commits_on_branch = 0;
        } else if message.starts_with("rebase (start):") {
            let onto_name = message
                .split_once("checkout ")
                .map(|(_, target)| without_pin(target.trim()).to_owned());
            rebase = Some((new.to_owned(), onto_name));
        } else if message.starts_with("rebase (pick):") {
            if rebase.is_none() {
                unrecognized_entries += 1;
            }
        } else if message.starts_with("rebase (finish):") {
            let Some((onto, onto_name)) = rebase.take() else {
                unrecognized_entries += 1;
                continue;
            };
            let merge_base = git_read(&path, &["merge-base", &onto, new])?;
            let merge_base = merge_base.trim();
            let rebased_commits = commit_count(&path, &format!("{merge_base}..{new}"))?;
            let to = message
                .strip_prefix("rebase (finish): returning to refs/heads/")
                .map(str::to_owned)
                .or_else(|| branch.clone());
            steps.push(BranchStep {
                operation: BranchStepOperation::Rebase,
                from_branch: branch.clone(),
                to_branch: to.clone(),
                onto: onto_name,
                commits_on_from: commits_on_branch,
            });
            branch = to;
            commits_on_branch = rebased_commits;
        } else if message.starts_with("commit (amend):") {
        } else if old != new
            && (is_commit_update(message) || is_ref_update(message))
            && branch.is_some()
        {
            commits_on_branch += commit_delta(&path, old, new)?;
        } else {
            unrecognized_entries += 1;
        }
    }
    let start_branches: BTreeMap<&str, &str> = start
        .branches
        .iter()
        .map(|entry| (entry.name.as_str(), entry.head.as_str()))
        .collect();
    let new_branches = branches
        .iter()
        .filter(|entry| !start_branches.contains_key(entry.name.as_str()))
        .cloned()
        .collect();
    let changed_branches = branches
        .iter()
        .filter(|entry| {
            start_branches
                .get(entry.name.as_str())
                .is_some_and(|head| *head != entry.head)
        })
        .cloned()
        .collect();
    Ok(BranchTrail {
        worktree: start.worktree.clone(),
        start_head: start.head.clone(),
        current_head: head.clone(),
        steps,
        current_branch_commits: commits_on_branch,
        new_branches,
        changed_branches,
        unrecognized_entries,
    })
}

pub fn poll(
    start: &StartPoint,
    previous: Option<&PollSnapshot>,
) -> Result<(BranchPoll, PollSnapshot)> {
    poll_with_interval(start, previous, RECONCILE_INTERVAL)
}

pub fn poll_files(
    start: &StartPoint,
    previous: Option<&PollSnapshot>,
) -> Result<(BranchPoll, PollSnapshot)> {
    poll_worktree(start, previous, RECONCILE_INTERVAL, true)
}

pub fn poll_with_interval(
    start: &StartPoint,
    previous: Option<&PollSnapshot>,
    reconcile_interval: Duration,
) -> Result<(BranchPoll, PollSnapshot)> {
    poll_worktree(start, previous, reconcile_interval, false)
}

fn poll_worktree(
    start: &StartPoint,
    previous: Option<&PollSnapshot>,
    reconcile_interval: Duration,
    reads_files: bool,
) -> Result<(BranchPoll, PollSnapshot)> {
    let asked_at = SystemTime::now();
    let path = PathBuf::from(&start.worktree);
    let current_watch = start
        .watch
        .iter()
        .map(|stamp| file_stamp(stamp.path.clone()))
        .collect::<Result<Vec<_>>>()?;
    let now = Instant::now();
    let watch_changed = previous.map_or(start.watch != current_watch, |snapshot| {
        snapshot.watch != current_watch
    });
    let reconcile = previous
        .is_none_or(|snapshot| now.duration_since(snapshot.last_reconcile) >= reconcile_interval);
    let reads_all = watch_changed || reconcile;
    let is_fresh = reads_all || reads_files;
    let (state, last_reconcile, read_at) = if reads_all {
        (read_state(&path)?, now, asked_at)
    } else {
        let Some(snapshot) = previous else {
            return Err(Error::new(ErrorCode::Internal, "poll snapshot is missing"));
        };
        let cached = &snapshot.state;
        let (changed_files, paths) = if reads_files {
            changed_paths::uncommitted(&path)?
        } else {
            (cached.changed_files, snapshot.paths.clone())
        };
        (
            WorktreeStateWithPath {
                worktree: start.worktree.clone(),
                branch: cached.branch.clone(),
                detached: cached.detached,
                head: cached.head.clone(),
                branches: cached.branches.clone(),
                changed_files,
                paths,
            },
            snapshot.last_reconcile,
            if reads_files {
                asked_at
            } else {
                snapshot.read_at
            },
        )
    };
    let refs_changed = previous.is_none_or(|snapshot| {
        watch_changed
            || snapshot.state.head != state.head
            || snapshot.state.branch != state.branch
            || snapshot.state.branches != state.branches
    });
    let branch_changed = start.branch != state.branch || start.detached != state.detached;
    let changed = previous.map_or(
        start.head != state.head
            || start.branches != state.branches
            || start.changed_files != state.changed_files
            || watch_changed,
        |snapshot| {
            snapshot.state.head != state.head
                || snapshot.state.branches != state.branches
                || snapshot.state.changed_files != state.changed_files
                || watch_changed
        },
    );
    let result = BranchPoll {
        worktree: start.worktree.clone(),
        current: WorktreeState {
            branch: state.branch,
            detached: state.detached,
            head: state.head,
            branches: state.branches,
            changed_files: state.changed_files,
        },
        changed,
        branch_changed,
    };
    let snapshot = PollSnapshot {
        worktree: start.worktree.clone(),
        state: result.current.clone(),
        watch: current_watch,
        last_reconcile,
        paths: state.paths,
        read_at,
        is_fresh,
        refs_changed,
    };
    Ok((result, snapshot))
}

pub fn diff_since_start(start: &StartPoint) -> Result<LabeledDiff> {
    let path = PathBuf::from(&start.worktree);
    let current_head = git_read(&path, &["rev-parse", "HEAD"])?;
    let head = current_head.trim();
    let branch = git::checked_out_branch(&path);
    since_start(start, branch.as_deref(), head, None)
}

pub fn diff_branch_since_start(start: &StartPoint, branch: &str) -> Result<LabeledDiff> {
    let path = PathBuf::from(&start.worktree);
    let head = branch_head(&path, branch)?;
    since_start(start, Some(branch), &head, Some(&head))
}

fn since_start(
    start: &StartPoint,
    branch: Option<&str>,
    head: &str,
    commit: Option<&str>,
) -> Result<LabeledDiff> {
    let path = Path::new(&start.worktree);
    if let Some(known) = start.known_head(branch) {
        return since(path, known, head, commit);
    }
    let base = start.commit_for(branch, head)?;
    let holds_start = base == start.head;
    let label = if holds_start {
        "start_point"
    } else {
        "merge-base"
    };
    Ok(LabeledDiff {
        mode: DiffMode::SinceStart,
        start_point_is_ancestor: Some(holds_start),
        fallback_reason: None,
        report: git::diff_from_commit(path, label, &base, commit)?,
    })
}

fn since(path: &Path, start: &str, head: &str, commit: Option<&str>) -> Result<LabeledDiff> {
    let ancestor_result = git_result(path, &["merge-base", "--is-ancestor", start, head])?;
    let is_ancestor = if ancestor_result.success {
        true
    } else if ancestor_result.stderr.trim().is_empty() {
        false
    } else {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot check whether the start point is an ancestor of HEAD",
        )
        .caused_by(ancestor_result.stderr.trim().to_owned()));
    };
    let (base, base_label, fallback_reason) = if is_ancestor {
        (start.to_owned(), "start_point", None)
    } else {
        (
            git_read(path, &["merge-base", start, head])?
                .trim()
                .to_owned(),
            "merge-base",
            Some("start point is no longer an ancestor of HEAD; using merge-base".to_owned()),
        )
    };
    Ok(LabeledDiff {
        mode: DiffMode::SinceStart,
        start_point_is_ancestor: Some(is_ancestor),
        fallback_reason,
        report: git::diff_from_commit(path, base_label, &base, commit)?,
    })
}

pub fn diff_against_base(worktree: &Path, base: Option<&str>) -> Result<LabeledDiff> {
    Ok(against_base(git::diff_with_base(worktree, base)?))
}

pub fn diff_branch_against_base(
    worktree: &Path,
    branch: &str,
    base: Option<&str>,
) -> Result<LabeledDiff> {
    let path = canonical_worktree(worktree)?;
    let head = branch_head(&path, branch)?;
    let report = git::diff_commit_with_base(&path, base, Some(&head))?;
    Ok(against_base(report))
}

fn against_base(report: DiffReport) -> LabeledDiff {
    LabeledDiff {
        mode: DiffMode::AgainstBase,
        start_point_is_ancestor: None,
        fallback_reason: None,
        report,
    }
}

fn branch_head(path: &Path, branch: &str) -> Result<String> {
    let reference = format!("refs/heads/{branch}");
    let found = git_result(path, &["show-ref", "--verify", "--hash", &reference])?;
    require(found.success, ErrorCode::InvalidArgument, || {
        format!("{branch:?} is not a local branch")
    })?;
    Ok(found.stdout.trim().to_owned())
}

pub fn diff_uncommitted(worktree: &Path) -> Result<LabeledDiff> {
    let path = canonical_worktree(worktree)?;
    let head = git_read(&path, &["rev-parse", "HEAD"])?;
    let head = head.trim();
    Ok(LabeledDiff {
        mode: DiffMode::Uncommitted,
        start_point_is_ancestor: None,
        fallback_reason: None,
        report: git::diff_from_commit(&path, "HEAD", head, None)?,
    })
}

fn canonical_worktree(worktree: &Path) -> Result<PathBuf> {
    worktree.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open worktree").caused_by(error)
    })
}

fn read_state(path: &Path) -> Result<WorktreeStateWithPath> {
    let resolved = git_read(path, &["rev-parse", "--show-toplevel", "HEAD"])?;
    let (worktree, head) = resolved.trim_end().rsplit_once('\n').ok_or_else(|| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot resolve worktree and HEAD",
        )
    })?;
    let worktree = PathBuf::from(worktree.trim())
        .canonicalize()
        .map_err(|error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot resolve worktree path",
            )
            .caused_by(error)
        })?;
    if worktree
        != path.canonicalize().map_err(|error| {
            Error::new(ErrorCode::WorkspaceUnreadable, "cannot open worktree").caused_by(error)
        })?
    {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "path does not identify the root of a git worktree",
        ));
    }
    let branch_result = git_result(path, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    let branch = if branch_result.success {
        Some(branch_result.stdout.trim().to_owned())
    } else if branch_result.stderr.is_empty() || branch_result.stderr.contains("not a symbolic ref")
    {
        None
    } else {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot read the current worktree branch",
        )
        .caused_by(branch_result.stderr.trim().to_owned()));
    };
    let branch_text = git_read(
        path,
        &[
            "for-each-ref",
            "--format=%(refname:short) %(objectname)",
            "refs/heads",
        ],
    )?;
    let branches = branch_text
        .lines()
        .filter_map(|line| {
            let (name, head) = line.split_once(' ')?;
            Some(BranchRef {
                name: name.to_owned(),
                head: head.to_owned(),
            })
        })
        .collect();
    let (changed_files, paths) = changed_paths::uncommitted(path)?;
    Ok(WorktreeStateWithPath {
        worktree: worktree.to_string_lossy().into_owned(),
        branch: branch.clone(),
        detached: branch.is_none(),
        head: head.trim().to_owned(),
        branches,
        changed_files,
        paths,
    })
}

struct WorktreeStateWithPath {
    worktree: String,
    branch: Option<String>,
    detached: bool,
    head: String,
    branches: Vec<BranchRef>,
    changed_files: usize,
    paths: PathsReading,
}

fn watch_paths(path: &Path) -> Result<(Vec<FileStamp>, Option<u64>)> {
    let resolved = git_read(
        path,
        &[
            "rev-parse",
            "--git-path",
            "HEAD",
            "--git-path",
            "logs/HEAD",
            "--git-path",
            "packed-refs",
            "--git-path",
            "refs/heads",
        ],
    )?;
    let paths = resolved.lines().collect::<Vec<_>>();
    let [head, reflog, packed, branches] = paths.as_slice() else {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot resolve worktree watch paths",
        ));
    };
    require(
        paths.iter().all(|entry| !entry.is_empty()),
        ErrorCode::WorkspaceUnreadable,
        || "empty worktree watch path".to_owned(),
    )?;
    let reflog = file_stamp(path.join(reflog))?;
    let offset = reflog.length;
    let watch = vec![
        file_stamp(path.join(head))?,
        reflog,
        file_stamp(path.join(packed))?,
        file_stamp(path.join(branches))?,
    ];
    Ok((watch, offset))
}

fn file_stamp(path: PathBuf) -> Result<FileStamp> {
    let metadata = match fs::metadata(&path) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(uninspectable(error)),
    };
    let mut branches = Vec::new();
    if metadata.as_ref().is_some_and(fs::Metadata::is_dir) {
        list_branch_files(&path, &mut branches).map_err(uninspectable)?;
        branches.sort();
    }
    Ok(FileStamp {
        path,
        length: metadata.as_ref().map(fs::Metadata::len),
        modified: metadata.and_then(|metadata| metadata.modified().ok()),
        branches,
    })
}

fn list_branch_files(folder: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            list_branch_files(&path, found)?;
        } else if path.extension().is_none_or(|extension| extension != "lock") {
            found.push(path);
        }
    }
    Ok(())
}

fn uninspectable(error: std::io::Error) -> Error {
    Error::new(
        ErrorCode::WorkspaceUnreadable,
        "cannot inspect git metadata for worktree poll",
    )
    .caused_by(error)
}

fn git_path(worktree: &Path, path: &str) -> Result<PathBuf> {
    let resolved = git_read(worktree, &["rev-parse", "--git-path", path])?;
    let resolved = PathBuf::from(resolved.trim());
    Ok(if resolved.is_absolute() {
        resolved
    } else {
        worktree.join(resolved)
    })
}

fn parse_reflog_entry(line: &str) -> Option<(&str, &str, &str)> {
    let (header, message) = line.split_once('\t')?;
    let mut fields = header.split_whitespace();
    Some((fields.next()?, fields.next()?, message))
}

fn parse_checkout(
    message: &str,
    start_branches: &[BranchRef],
    current_branches: &[BranchRef],
) -> Option<(Option<String>, Option<String>)> {
    let movement = message.strip_prefix("checkout: moving from ")?;
    let (from, to) = movement.rsplit_once(" to ")?;
    let names: Vec<&str> = start_branches
        .iter()
        .chain(current_branches)
        .map(|branch| branch.name.as_str())
        .collect();
    Some((branch_name(from, &names), branch_name(to, &names)))
}

fn branch_name(candidate: &str, _branches: &[&str]) -> Option<String> {
    if candidate == "HEAD" || candidate.len() == 40 || candidate.len() == 64 {
        None
    } else {
        Some(candidate.to_owned())
    }
}

fn is_commit_update(message: &str) -> bool {
    message.starts_with("commit") || message.starts_with("cherry-pick")
}

fn is_ref_update(message: &str) -> bool {
    message.starts_with("reset:")
        || message.starts_with("merge ")
        || message.starts_with("pull ")
        || message.starts_with("pull:")
}

fn commit_delta(path: &Path, old: &str, new: &str) -> Result<i64> {
    if old.bytes().all(|byte| byte == b'0') {
        return commit_count(path, new);
    }
    let forward = commit_count(path, &format!("{old}..{new}"))?;
    if forward != 0 {
        return Ok(forward);
    }
    let backward = commit_count(path, &format!("{new}..{old}"))?;
    Ok(-backward)
}

fn commit_count(path: &Path, revision: &str) -> Result<i64> {
    let result = git_read(path, &["rev-list", "--count", revision])?;
    result.trim().parse().map_err(|error| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot count commits on branch",
        )
        .caused_by(error)
    })
}

fn git_read(path: &Path, args: &[&str]) -> Result<String> {
    let result = git_result(path, args)?;
    if result.success {
        return Ok(result.stdout);
    }
    Err(
        Error::new(ErrorCode::WorkspaceUnreadable, "git command failed").caused_by(
            if result.stderr.trim().is_empty() {
                format!("git {} failed", args.join(" "))
            } else {
                result.stderr.trim().to_owned()
            },
        ),
    )
}

fn git_result(path: &Path, args: &[&str]) -> Result<crate::process::Finished> {
    run_git(args, path, GIT_TIMEOUT).map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot run git command").caused_by(error)
    })
}
