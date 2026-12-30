use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorCode, Result, require};
use crate::process::{run_git, run_git_over};
use crate::workspace::{
    REDACTED, diff_skip_reason, is_config_path, open_folder, read_new_text, read_text,
    secret_lines, secret_skip_reason,
};

const GIT_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_NEW_FILE_BYTES: usize = 1024 * 1024;
const OVER_LIMIT: &str = "size_limit";

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RepositoryListing {
    pub repos: Vec<Repository>,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Repository {
    pub path: String,
    pub readable: bool,
    pub reason: Option<String>,
    pub branch: Option<String>,
    pub worktrees: Vec<Worktree>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Worktree {
    pub path: String,
    pub branch: Option<String>,
    pub detached: bool,
    pub changed: usize,
    pub untracked: usize,
    pub upstream: Option<String>,
    pub is_upstream_gone: bool,
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DiffReport {
    pub worktree: String,
    pub base_branch: String,
    pub merge_base: String,
    pub files: Vec<DiffFile>,
    pub omitted: Vec<OmittedFile>,
    pub redacted_lines: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DiffFile {
    pub path: String,
    pub status: FileStatus,
    pub old_path: Option<String>,
    pub hunks: Vec<DiffHunk>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
}

impl fmt::Display for FileStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DiffHunk {
    pub header: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DiffLine {
    pub kind: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct OmittedFile {
    pub path: String,
    pub reason: String,
    pub status: Option<FileStatus>,
    pub added: Option<usize>,
    pub removed: Option<usize>,
}

pub fn list_repositories(directory: &Path, max_depth: usize) -> Result<RepositoryListing> {
    let root = directory.canonicalize().map_err(|error| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot open repository directory",
        )
        .caused_by(error)
    })?;
    if !root.is_dir() {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "repository search path is not a directory",
        ));
    }
    let mut paths = Vec::new();
    let mut skipped = 0;
    collect_repositories(&root, 0, max_depth, &mut paths, &mut skipped)?;
    paths.sort_by_key(|path| path.join(".git").is_file());
    let mut repos = Vec::new();
    let mut seen = BTreeSet::new();
    for path in paths {
        let key = match git(&path, &["rev-parse", "--git-common-dir"]) {
            Ok(value) => {
                let common = PathBuf::from(value.trim());
                let common = if common.is_absolute() {
                    common
                } else {
                    path.join(common)
                };
                common
                    .canonicalize()
                    .unwrap_or(common)
                    .to_string_lossy()
                    .into_owned()
            }
            Err(_) => format!("unreadable:{}", path.display()),
        };
        if !seen.insert(key) {
            continue;
        }
        match inspect_repository(&path) {
            Ok(repository) => repos.push(repository),
            Err(reason) => {
                skipped += 1;
                repos.push(Repository {
                    path: display_path(&path),
                    readable: false,
                    reason: Some(reason),
                    branch: None,
                    worktrees: Vec::new(),
                });
            }
        }
    }
    Ok(RepositoryListing { repos, skipped })
}

pub fn add_worktree(repository: &Path, path: &Path, branch: &str, base: &str) -> Result<()> {
    require(
        !branch.is_empty()
            && !branch.starts_with('-')
            && !base.is_empty()
            && !base.starts_with('-'),
        ErrorCode::InvalidArgument,
        || "worktree branch name is invalid".to_owned(),
    )?;
    let repository = repository.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open repository").caused_by(error)
    })?;
    let path = path.to_str().ok_or_else(|| {
        Error::new(
            ErrorCode::InvalidArgument,
            "worktree path is not valid UTF-8",
        )
    })?;
    let base_ref = format!("refs/heads/{base}");
    let exists = run_git(
        &["show-ref", "--verify", "--quiet", &base_ref],
        &repository,
        GIT_TIMEOUT,
    )
    .map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot inspect base branch").caused_by(error)
    })?;
    if !exists.success {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "base branch does not exist locally",
        ));
    }
    let taken = run_git(
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
        &repository,
        GIT_TIMEOUT,
    )
    .map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot inspect new branch").caused_by(error)
    })?;
    require(!taken.success, ErrorCode::InvalidArgument, || {
        format!("branch {branch} already exists")
    })?;
    let result = run_git(
        &["worktree", "add", "-b", branch, path, base],
        &repository,
        GIT_TIMEOUT,
    )
    .map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot create worktree").caused_by(error)
    })?;
    require(result.success, ErrorCode::WorkspaceUnreadable, || {
        result.stderr.trim().to_owned()
    })
}

pub fn remove_worktree(repository: &Path, worktree: &Path, force: bool) -> Result<()> {
    let repository = repository.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open repository").caused_by(error)
    })?;
    let worktree = worktree.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open worktree").caused_by(error)
    })?;
    let listing = list_repositories(&repository, 0)?;
    let selected = listing
        .repos
        .iter()
        .find(|repo| {
            repo.readable
                && Path::new(&repo.path).canonicalize().ok().as_deref()
                    == Some(repository.as_path())
        })
        .ok_or_else(|| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot inspect repository worktrees",
            )
        })?;
    require(worktree != repository, ErrorCode::InvalidArgument, || {
        "the primary worktree cannot be removed".to_owned()
    })?;
    require(
        selected.worktrees.iter().any(|item| {
            Path::new(&item.path).canonicalize().ok().as_deref() == Some(worktree.as_path())
        }),
        ErrorCode::InvalidArgument,
        || "path is not a worktree of the selected repository".to_owned(),
    )?;
    let worktree_arg = worktree.to_str().ok_or_else(|| {
        Error::new(
            ErrorCode::InvalidArgument,
            "worktree path is not valid UTF-8",
        )
    })?;
    let mut arguments = vec!["worktree", "remove"];
    if force {
        arguments.push("--force");
    }
    arguments.push(worktree_arg);
    let result = run_git(&arguments, &repository, GIT_TIMEOUT).map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot remove worktree").caused_by(error)
    })?;
    require(result.success, ErrorCode::WorkspaceUnreadable, || {
        result.stderr.trim().to_owned()
    })
}

fn collect_repositories(
    directory: &Path,
    depth: usize,
    max_depth: usize,
    paths: &mut Vec<PathBuf>,
    skipped: &mut usize,
) -> Result<()> {
    if has_git_marker(directory) {
        paths.push(directory.to_path_buf());
    }
    if depth >= max_depth {
        return Ok(());
    }
    let entries = fs::read_dir(directory).map_err(|error| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot list repository directory",
        )
        .caused_by(error)
    })?;
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if file_type.is_symlink() {
            *skipped += 1;
        } else if file_type.is_dir() && entry.file_name() != ".git" {
            collect_repositories(&entry.path(), depth + 1, max_depth, paths, skipped)?;
        }
    }
    Ok(())
}

fn has_git_marker(directory: &Path) -> bool {
    directory.join(".git").exists()
}

fn inspect_repository(path: &Path) -> std::result::Result<Repository, String> {
    let top = git(path, &["rev-parse", "--show-toplevel"])?;
    let top = PathBuf::from(top.trim());
    if top.canonicalize().map_err(|error| error.to_string())?
        != path.canonicalize().map_err(|error| error.to_string())?
    {
        return Err("git repository resolved to a different directory".to_owned());
    }
    let worktree_text = git(path, &["worktree", "list", "--porcelain"])?;
    let worktree_paths = parse_worktrees(&worktree_text);
    let mut worktrees = Vec::new();
    for (worktree_path, branch, detached) in worktree_paths {
        let status = |untracked| {
            git(
                Path::new(&worktree_path),
                &[
                    "status",
                    "--ignore-submodules=dirty",
                    "--porcelain=v2",
                    "--branch",
                    untracked,
                ],
            )
        };
        let status =
            match status("--untracked-files=all").or_else(|_| status("--untracked-files=normal")) {
                Ok(status) => status,
                Err(reason) => {
                    worktrees.push(Worktree {
                        path: worktree_path,
                        branch,
                        detached,
                        changed: 0,
                        untracked: 0,
                        upstream: None,
                        is_upstream_gone: false,
                        ahead: 0,
                        behind: 0,
                    });
                    if worktrees.len() == 1 {
                        return Err(reason);
                    }
                    continue;
                }
            };
        let mut worktree = parse_status(&worktree_path, branch, detached, &status);
        if worktree.upstream.is_none() {
            compare_with_pushed(path, &mut worktree);
        }
        worktrees.push(worktree);
    }
    let branch = worktrees.first().and_then(|item| item.branch.clone());
    Ok(Repository {
        path: display_path(path),
        readable: true,
        reason: None,
        branch,
        worktrees,
    })
}

fn compare_with_pushed(repository: &Path, worktree: &mut Worktree) -> Option<()> {
    let branch = worktree.branch.as_deref()?;
    let pattern = format!("refs/remotes/*/{branch}");
    let pushed = git(
        repository,
        &["for-each-ref", "--format=%(refname)", &pattern],
    )
    .ok()?;
    let pushed = pushed
        .lines()
        .min_by_key(|name| !name.starts_with("refs/remotes/origin/"))?;
    let range = format!("refs/heads/{branch}...{pushed}");
    let counts = git(
        repository,
        &["rev-list", "--left-right", "--count", &range, "--"],
    )
    .ok()?;
    let (ahead, behind) = counts.trim().split_once('\t')?;
    worktree.ahead = ahead.parse().ok()?;
    worktree.behind = behind.parse().ok()?;
    worktree.upstream = pushed.strip_prefix("refs/remotes/").map(str::to_owned);
    Some(())
}

fn parse_worktrees(text: &str) -> Vec<(String, Option<String>, bool)> {
    text.split("\n\n")
        .filter_map(|record| {
            let mut path = None;
            let mut branch = None;
            let mut detached = false;
            for line in record.lines() {
                if let Some(value) = line.strip_prefix("worktree ") {
                    path = Some(value.to_owned());
                } else if let Some(value) = line.strip_prefix("branch refs/heads/") {
                    branch = Some(value.to_owned());
                } else if line == "detached" {
                    detached = true;
                }
            }
            path.map(|path| (path, branch, detached))
        })
        .collect()
}

fn parse_status(path: &str, branch: Option<String>, detached: bool, text: &str) -> Worktree {
    let mut changed = 0;
    let mut untracked = 0;
    let mut ahead = 0;
    let mut behind = 0;
    let mut upstream = None;
    let mut is_compared = false;
    let mut is_unborn = false;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("# branch.upstream ") {
            upstream = Some(value.to_owned());
        } else if line == "# branch.oid (initial)" {
            is_unborn = true;
        } else if let Some(value) = line.strip_prefix("# branch.ab ") {
            is_compared = true;
            for part in value.split_whitespace() {
                if let Some(number) = part.strip_prefix('+') {
                    ahead = number.parse().unwrap_or_default();
                }
                if let Some(number) = part.strip_prefix('-') {
                    behind = number.parse().unwrap_or_default();
                }
            }
        } else if line.starts_with("? ") {
            untracked += 1;
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("u ") {
            changed += 1;
        }
    }
    Worktree {
        path: path.to_owned(),
        branch,
        detached,
        changed,
        untracked,
        is_upstream_gone: upstream.is_some() && !is_compared && !is_unborn,
        upstream,
        ahead,
        behind,
    }
}

pub fn diff_inside(folder: &Path, worktree: &str) -> Result<DiffReport> {
    diff(&worktree_inside(folder, worktree)?)
}

pub fn worktree_inside(folder: &Path, worktree: &str) -> Result<PathBuf> {
    Ok(worktree_membership(folder, worktree)?.path)
}

pub struct WorktreeMembership {
    pub path: PathBuf,
    listed: Vec<(String, Option<String>, bool)>,
}

impl WorktreeMembership {
    pub fn trees(&self) -> impl Iterator<Item = &Path> {
        self.listed.iter().map(|entry| Path::new(&entry.0))
    }

    pub fn main_tree(&self) -> &Path {
        Path::new(&self.listed[0].0)
    }

    pub fn unique_tree(&self, branch: &str) -> Option<&Path> {
        let mut matches = self
            .listed
            .iter()
            .filter(|(_, name, detached)| !detached && name.as_deref() == Some(branch));
        let (path, _, _) = matches.next()?;
        matches.next().is_none().then(|| Path::new(path))
    }
}

pub fn worktree_membership(folder: &Path, worktree: &str) -> Result<WorktreeMembership> {
    let path = open_folder(folder, worktree)?;
    let top = read(&path, &["rev-parse", "--show-toplevel"])?;
    let listed = parse_worktrees(&read(&path, &["worktree", "list", "--porcelain"])?);
    let is_here = |found: &str| Path::new(found).canonicalize().is_ok_and(|at| at == path);
    require(
        is_here(top.trim()) && listed.iter().any(|entry| is_here(&entry.0)),
        ErrorCode::InvalidArgument,
        || {
            format!(
                "{worktree:?} is not a git worktree, or git resolved it to a different directory"
            )
        },
    )?;
    Ok(WorktreeMembership { path, listed })
}

pub fn diff(worktree: &Path) -> Result<DiffReport> {
    diff_with_base(worktree, None)
}

pub fn diff_with_base(worktree: &Path, requested_base: Option<&str>) -> Result<DiffReport> {
    diff_commit_with_base(worktree, requested_base, None)
}

pub(crate) fn diff_commit_with_base(
    worktree: &Path,
    requested_base: Option<&str>,
    commit: Option<&str>,
) -> Result<DiffReport> {
    let path = worktree.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open worktree").caused_by(error)
    })?;
    read(&path, &["rev-parse", "--show-toplevel"])?;
    let (base_name, base_ref) = resolve_diff_base(&path, requested_base)?;
    let merge = read(&path, &["merge-base", &base_ref, commit.unwrap_or("HEAD")])?;
    let merge = merge.trim().to_owned();
    diff_from_commit(&path, &base_name, &merge, commit)
}

pub(crate) fn diff_from_commit(
    worktree: &Path,
    base_name: &str,
    merge: &str,
    commit: Option<&str>,
) -> Result<DiffReport> {
    let mut sides = vec![merge];
    sides.extend(commit);
    diff_between(worktree, base_name, merge, &sides, commit.is_none())
}

pub(crate) fn diff_between(
    worktree: &Path,
    base_name: &str,
    merge: &str,
    sides: &[&str],
    has_untracked: bool,
) -> Result<DiffReport> {
    diff_of(worktree, base_name, merge, sides, has_untracked, None)
}

pub(crate) fn diff_of(
    worktree: &Path,
    base_name: &str,
    merge: &str,
    sides: &[&str],
    has_untracked: bool,
    only: Option<&str>,
) -> Result<DiffReport> {
    let skip_reason: SkipRule = if only.is_some() {
        secret_skip_reason
    } else {
        diff_skip_reason
    };
    let place = only.map(|path| format!(":(top,literal){path}"));
    let place: Vec<&str> = ["--"].into_iter().chain(place.as_deref()).collect();
    let path = worktree.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open worktree").caused_by(error)
    })?;
    let top = read(&path, &["rev-parse", "--show-toplevel"])?;
    let top = Path::new(top.trim_end_matches('\n'));
    let mut listing = vec![
        "diff",
        "--no-ext-diff",
        "--find-renames",
        "--no-relative",
        "--ignore-submodules=dirty",
        "--diff-filter=u",
        "--name-status",
        "-z",
    ];
    listing.extend(sides);
    listing.extend(&place);
    let listed = read(&path, &listing)?;
    let changes = parse_changes(&listed);
    let hides_a_side = changes.iter().any(|(_, old, new)| {
        old.is_some_and(|old| skip_reason(old).is_some() || skip_reason(new).is_some())
    });
    let renames = if hides_a_side {
        "--no-renames"
    } else {
        "--find-renames"
    };
    let mut content = vec![
        "-c",
        "core.quotePath=false",
        "-c",
        "diff.suppressBlankEmpty=false",
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        renames,
        "--no-relative",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--ignore-submodules=dirty",
        "--submodule=short",
        "--diff-filter=u",
        "--unified=3",
    ];
    content.extend(sides);
    content.extend(&place);
    let result = run_git(&content, &path, GIT_TIMEOUT)
        .map_err(|error| Error::new(ErrorCode::WorkspaceUnreadable, error.to_string()))?;
    require(result.success, ErrorCode::WorkspaceUnreadable, || {
        result.stderr.trim().to_owned()
    })?;
    let mut truncated = result.stdout_truncated;
    let safe_diff = if truncated {
        &result.stdout[..result.stdout.rfind('\n').unwrap_or(0)]
    } else {
        &result.stdout
    };
    let (mut files, mut omitted, mut redacted_lines) = parse_diff(safe_diff, skip_reason);
    if truncated {
        if let Some(last) = omitted.last_mut() {
            (last.added, last.removed) = (None, None);
        }
        let known: BTreeSet<&str> = files
            .iter()
            .map(|file| file.path.as_str())
            .chain(omitted.iter().map(|file| file.path.as_str()))
            .collect();
        let cut: Vec<OmittedFile> = changes
            .iter()
            .flat_map(|(_, old, new)| old.filter(|_| hides_a_side).into_iter().chain([*new]))
            .filter(|name| !known.contains(name))
            .map(|name| OmittedFile::new(name, skip_reason(name).unwrap_or(OVER_LIMIT)))
            .collect();
        omitted.extend(cut);
    }
    for file in &mut omitted {
        file.status = changes
            .iter()
            .find_map(|change| status_of(change, &file.path));
    }
    let untracked = if has_untracked {
        let mut args = vec!["ls-files", "--others", "--exclude-standard", "-z"];
        args.extend(&place);
        read(top, &args)?
    } else {
        String::new()
    };
    let mut new_bytes = 0;
    for name in untracked.split_terminator('\0') {
        let found = match skip_reason(name) {
            Some(reason) => Err(reason.to_owned()),
            None => read_new_file(top, name, only.is_some()),
        };
        match found {
            Ok(text) if new_bytes + text.len() > MAX_NEW_FILE_BYTES => {
                truncated = true;
                omitted.push(untracked_file(name, OVER_LIMIT));
            }
            Ok(text) => {
                new_bytes += text.len();
                let (file, redacted) = new_file(name, &text);
                redacted_lines += redacted;
                files.push(file);
            }
            Err(reason) => omitted.push(untracked_file(name, &reason)),
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    omitted.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(DiffReport {
        worktree: display_path(&path),
        base_branch: base_name.to_owned(),
        merge_base: merge.to_owned(),
        files,
        omitted,
        redacted_lines,
        truncated,
    })
}

pub(crate) fn branch_base(worktree: &Path) -> Result<String> {
    let (_, base) = resolve_diff_base(worktree, None)?;
    let merge = read(worktree, &["merge-base", &base, "HEAD"])?;
    Ok(merge.trim().to_owned())
}

fn resolve_diff_base(path: &Path, requested_base: Option<&str>) -> Result<(String, String)> {
    if let Some(base) = requested_base {
        require(
            !base.is_empty() && !base.starts_with('-'),
            ErrorCode::InvalidArgument,
            || "base must be a non-empty git ref".to_owned(),
        )?;
        let reference = format!("{base}^{{commit}}");
        let found = run_git(
            &["rev-parse", "--verify", "--quiet", &reference],
            path,
            GIT_TIMEOUT,
        )
        .map_err(|error| {
            Error::new(ErrorCode::WorkspaceUnreadable, "cannot inspect the base").caused_by(error)
        })?;
        require(found.success, ErrorCode::InvalidArgument, || {
            format!("base {base:?} is not a commit in this repository")
        })?;
        let commit = found.stdout;
        return Ok((base.to_owned(), commit.trim().to_owned()));
    }

    if let Ok(symbolic) = read(
        path,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
    ) {
        let symbolic = symbolic.trim();
        let reference = format!("refs/remotes/{symbolic}^{{commit}}");
        if let Ok(commit) = read(path, &["rev-parse", "--verify", "--quiet", &reference]) {
            return Ok((symbolic.to_owned(), commit.trim().to_owned()));
        }
    }

    for branch in ["main", "master"] {
        let reference = format!("refs/heads/{branch}^{{commit}}");
        if let Ok(commit) = read(path, &["rev-parse", "--verify", "--quiet", &reference]) {
            return Ok((branch.to_owned(), commit.trim().to_owned()));
        }
    }

    Err(Error::new(
        ErrorCode::WorkspaceUnreadable,
        "cannot determine repository default branch",
    )
    .caused_by("refs/remotes/origin/HEAD, refs/heads/main, and refs/heads/master were not found"))
}

impl OmittedFile {
    pub(crate) fn new(path: &str, reason: &str) -> Self {
        Self {
            path: path.to_owned(),
            reason: reason.to_owned(),
            status: None,
            added: None,
            removed: None,
        }
    }
}

fn read_new_file(top: &Path, name: &str, is_alone: bool) -> std::result::Result<String, String> {
    let path = top.join(name);
    let metadata = fs::symlink_metadata(&path).map_err(|_| "unreadable".to_owned())?;
    if !metadata.is_file() {
        return Err("not_a_file".to_owned());
    }
    let text = if is_alone {
        read_text(&path, MAX_NEW_FILE_BYTES as u64)
    } else {
        read_new_text(&path)
    };
    text.map_err(|reason| reason.to_string())
}

fn new_file(name: &str, text: &str) -> (DiffFile, usize) {
    let lines: Vec<DiffLine> = text
        .lines()
        .enumerate()
        .map(|(index, line)| DiffLine {
            kind: "+".to_owned(),
            old_line: None,
            new_line: Some(index + 1),
            text: line.to_owned(),
        })
        .collect();
    let mut file = DiffFile {
        path: name.to_owned(),
        status: FileStatus::Untracked,
        old_path: None,
        hunks: Vec::new(),
    };
    if !lines.is_empty() {
        file.hunks.push(DiffHunk {
            header: format!("@@ -0,0 +1,{} @@", lines.len()),
            lines,
        });
    }
    let redacted = redact_file(&mut file);
    (file, redacted)
}

fn redact_file(file: &mut DiffFile) -> usize {
    let is_config = is_config_path(&file.path);
    let mut redacted = 0;
    for hunk in &mut file.hunks {
        let mut secret = vec![false; hunk.lines.len()];
        for other_side in ["+", "-"] {
            let (places, texts): (Vec<usize>, Vec<&str>) = hunk
                .lines
                .iter()
                .enumerate()
                .filter(|(_, line)| line.kind != other_side)
                .map(|(place, line)| (place, line.text.as_str()))
                .unzip();
            for (place, is_secret) in places.into_iter().zip(secret_lines(&texts, is_config)) {
                secret[place] |= is_secret;
            }
        }
        for (line, _) in hunk
            .lines
            .iter_mut()
            .zip(secret)
            .filter(|(_, secret)| *secret)
        {
            REDACTED.clone_into(&mut line.text);
            redacted += 1;
        }
    }
    redacted
}

type SkipRule = fn(&str) -> Option<&'static str>;
type Change<'a> = (&'a str, Option<&'a str>, &'a str);

fn status_of((letter, old, new): &Change, path: &str) -> Option<FileStatus> {
    if *old == Some(path) {
        return Some(FileStatus::Deleted);
    }
    (*new == path).then_some(match letter.as_bytes().first() {
        Some(b'A') => FileStatus::Added,
        Some(b'D') => FileStatus::Deleted,
        Some(b'R') => FileStatus::Renamed,
        _ => FileStatus::Modified,
    })
}

fn untracked_file(path: &str, reason: &str) -> OmittedFile {
    OmittedFile {
        status: Some(FileStatus::Untracked),
        ..OmittedFile::new(path, reason)
    }
}

fn parse_changes(text: &str) -> Vec<Change<'_>> {
    let mut fields = text.split_terminator('\0');
    let mut changes = Vec::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        if status.starts_with('R')
            && let Some(new) = fields.next()
        {
            changes.push((status, Some(path), new));
        } else {
            changes.push((status, None, path));
        }
    }
    changes
}

fn parse_diff(text: &str, skip_reason: SkipRule) -> (Vec<DiffFile>, Vec<OmittedFile>, usize) {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut omitted = Vec::new();
    let mut current: Option<DiffFile> = None;
    let mut old_line = 0;
    let mut new_line = 0;
    let mut counts_hidden = false;
    for line in text.lines() {
        if let Some(names) = line.strip_prefix("diff --git ") {
            keep_file(current.take(), skip_reason, &mut files, &mut omitted);
            counts_hidden = false;
            let path = header_path(names);
            if let Some(reason) = path.as_deref().and_then(skip_reason) {
                omitted.push(OmittedFile::new(path.as_deref().unwrap_or(names), reason));
                continue;
            }
            current = Some(DiffFile {
                status: if path.is_some() {
                    FileStatus::Modified
                } else {
                    FileStatus::Renamed
                },
                path: path.unwrap_or_else(|| names.to_owned()),
                old_path: None,
                hunks: Vec::new(),
            });
            continue;
        }
        let Some(file) = current.as_mut() else {
            if let Some(hidden) = omitted.last_mut() {
                counts_hidden |= line.starts_with("@@ ");
                if counts_hidden {
                    *hidden.added.get_or_insert(0) += usize::from(line.starts_with('+'));
                    *hidden.removed.get_or_insert(0) += usize::from(line.starts_with('-'));
                }
            }
            continue;
        };
        if line.starts_with("new file mode ") {
            file.status = FileStatus::Added;
        } else if line.starts_with("deleted file mode ") {
            file.status = FileStatus::Deleted;
        } else if let Some(name) = line.strip_prefix("rename from ") {
            file.old_path = unquote(name);
        } else if let Some(name) = line.strip_prefix("rename to ") {
            file.path = unquote(name).unwrap_or_else(|| name.to_owned());
        } else if line.starts_with("Binary files ") {
            omitted.push(OmittedFile::new(&file.path, "binary"));
            current = None;
        } else if line.starts_with("@@ ") {
            (old_line, new_line) = hunk_starts(line);
            file.hunks.push(DiffHunk {
                header: line_ranges(line),
                lines: Vec::new(),
            });
        } else if let Some(hunk) = file.hunks.last_mut()
            && let Some(kind @ (' ' | '+' | '-')) = line.chars().next()
        {
            let is_old = kind != '+';
            let is_new = kind != '-';
            hunk.lines.push(DiffLine {
                kind: kind.to_string(),
                old_line: is_old.then_some(old_line),
                new_line: is_new.then_some(new_line),
                text: line[1..].to_owned(),
            });
            old_line += usize::from(is_old);
            new_line += usize::from(is_new);
        }
    }
    keep_file(current, skip_reason, &mut files, &mut omitted);
    let redacted = files.iter_mut().map(redact_file).sum();
    (files, omitted, redacted)
}

pub(crate) fn hunk_lines(path: &str, hunk: &str) -> (Vec<DiffLine>, Option<String>) {
    let (files, omitted, _) = parse_diff(
        &format!("diff --git a/{path} b/{path}\n{hunk}"),
        diff_skip_reason,
    );
    let lines = files
        .into_iter()
        .flat_map(|file| file.hunks)
        .flat_map(|hunk| hunk.lines)
        .collect();
    (lines, omitted.into_iter().next().map(|file| file.reason))
}

fn keep_file(
    file: Option<DiffFile>,
    skip_reason: SkipRule,
    files: &mut Vec<DiffFile>,
    omitted: &mut Vec<OmittedFile>,
) {
    let Some(file) = file else { return };
    let is_unnamed = file.status == FileStatus::Renamed && file.old_path.is_none();
    let hidden = [Some(&file.path), file.old_path.as_ref()]
        .into_iter()
        .flatten()
        .find_map(|path| skip_reason(path));
    if is_unnamed {
        omitted.push(OmittedFile::new(&file.path, "unreadable"));
    } else if let Some(reason) = hidden {
        omitted.push(OmittedFile::new(&file.path, reason));
    } else if let Some(previous) = files.last_mut()
        && previous.path == file.path
    {
        previous.status = FileStatus::Modified;
        previous.hunks.extend(file.hunks);
    } else {
        files.push(file);
    }
}

fn header_path(names: &str) -> Option<String> {
    let half = names.len().checked_sub(1)? / 2;
    let (first, second) = (names.get(..half)?, names.get(half + 1..)?);
    let first = unquote(first)?.strip_prefix("a/")?.to_owned();
    let second = unquote(second)?;
    (second.strip_prefix("b/") == Some(first.as_str())).then_some(first)
}

pub(crate) fn unquote(name: &str) -> Option<String> {
    let Some(inner) = name
        .strip_prefix('"')
        .and_then(|name| name.strip_suffix('"'))
    else {
        return Some(name.to_owned());
    };
    let mut bytes = Vec::new();
    let mut rest = inner.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        bytes.push(match rest.next()? {
            b'a' => 7,
            b'b' => 8,
            b't' => b'\t',
            b'n' => b'\n',
            b'v' => 11,
            b'f' => 12,
            b'r' => b'\r',
            digit @ b'0'..=b'3' => {
                let (middle, last) = (rest.next()?, rest.next()?);
                (digit - b'0') * 64 + middle.checked_sub(b'0')? * 8 + last.checked_sub(b'0')?
            }
            other => other,
        });
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn line_ranges(header: &str) -> String {
    let ranges: Vec<&str> = header.split(' ').take(4).collect();
    ranges.join(" ")
}

fn hunk_starts(header: &str) -> (usize, usize) {
    let mut values = header.split_whitespace().skip(1);
    let old = values
        .next()
        .unwrap_or("-0")
        .trim_start_matches('-')
        .split(',')
        .next()
        .unwrap_or("0")
        .parse()
        .unwrap_or_default();
    let new = values
        .next()
        .unwrap_or("+0")
        .trim_start_matches('+')
        .split(',')
        .next()
        .unwrap_or("0")
        .parse()
        .unwrap_or_default();
    (old, new)
}

pub fn checked_out_branch(root: &Path) -> Option<String> {
    let marker = root
        .ancestors()
        .map(|folder| folder.join(".git"))
        .find(|path| path.symlink_metadata().is_ok())?;
    let folder = if marker.is_dir() {
        marker
    } else {
        let text = std::fs::read_to_string(&marker).ok()?;
        marker
            .parent()?
            .join(text.strip_prefix("gitdir: ")?.trim_end())
    };
    let head = std::fs::read_to_string(folder.join("HEAD")).ok()?;
    let name = head.strip_prefix("ref: refs/heads/")?.trim_end();
    (!name.is_empty() && name != ".invalid").then(|| name.to_owned())
}

pub fn branch_tips(root: &Path, branches: &[&str]) -> Result<BTreeMap<String, String>> {
    if branches.is_empty() {
        return Ok(BTreeMap::new());
    }
    let references: Vec<_> = branches
        .iter()
        .map(|name| format!("refs/heads/{name}"))
        .collect();
    let mut args = vec!["for-each-ref", "--format=%(objectname) %(refname)", "--"];
    args.extend(references.iter().map(String::as_str));
    Ok(read(root, &args)?
        .lines()
        .filter_map(|line| line.split_once(" refs/heads/"))
        .filter(|(_, name)| branches.contains(name))
        .map(|(commit, name)| (name.to_owned(), commit.to_owned()))
        .collect())
}

pub fn incoming_heads(root: &Path) -> Result<Vec<String>> {
    let names = ["HEAD", "MERGE_HEAD", "CHERRY_PICK_HEAD"];
    let found = read(
        root,
        &[&["rev-parse", "--quiet", "--revs-only"], &names[..]].concat(),
    )?;
    Ok(found.lines().map(str::to_owned).collect())
}

pub fn common_commit(root: &Path, left: &str, right: &str) -> Option<String> {
    let found = read(root, &["merge-base", left, right]).ok()?;
    found.lines().next().map(str::to_owned)
}

pub fn committed_text(root: &Path, commit: &str, path: &str) -> Result<Option<String>> {
    let object = format!("{commit}:./{path}");
    let content = read(root, &["cat-file", "blob", &object]);
    if content.is_err() && read(root, &["ls-tree", "-z", commit, "--", path])?.is_empty() {
        return Ok(None);
    }
    content.map(Some)
}

pub(crate) fn read(directory: &Path, args: &[&str]) -> Result<String> {
    read_over(directory, args, None)
}

pub(crate) fn read_over(directory: &Path, args: &[&str], index: Option<&Path>) -> Result<String> {
    git_over(directory, args, index)
        .map_err(|reason| Error::new(ErrorCode::WorkspaceUnreadable, reason))
}

fn git(directory: &Path, args: &[&str]) -> std::result::Result<String, String> {
    git_over(directory, args, None)
}

fn git_over(
    directory: &Path,
    args: &[&str],
    index: Option<&Path>,
) -> std::result::Result<String, String> {
    let result = run_git_over(args, directory, GIT_TIMEOUT, index);
    let result = result.map_err(|error| error.to_string())?;
    if result.stdout_truncated {
        return Err("git output exceeded the configured size limit".to_owned());
    }
    if result.success {
        Ok(result.stdout)
    } else {
        let reason = result.stderr.trim();
        Err(if reason.is_empty() {
            "git command failed".to_owned()
        } else {
            reason.to_owned()
        })
    }
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
