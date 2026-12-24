use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use schemars::JsonSchema;
use serde::Serialize;

use crate::error::{Error, ErrorCode, Result};
use crate::process::run_git;
use crate::workspace::{diff_skip_reason, redact};

const GIT_TIMEOUT: Duration = Duration::from_secs(5);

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
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DiffReport {
    pub worktree: String,
    pub base_branch: Option<String>,
    pub files: Vec<DiffFile>,
    pub omitted: Vec<OmittedFile>,
    pub redacted_lines: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DiffFile {
    pub path: String,
    pub hunks: Vec<DiffHunk>,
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
    let mut seen = std::collections::BTreeSet::new();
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
        let status = match git(
            Path::new(&worktree_path),
            &[
                "status",
                "--ignore-submodules=all",
                "--porcelain=v2",
                "--branch",
            ],
        ) {
            Ok(status) => status,
            Err(reason) => {
                worktrees.push(Worktree {
                    path: worktree_path,
                    branch,
                    detached,
                    changed: 0,
                    untracked: 0,
                    ahead: 0,
                    behind: 0,
                });
                if worktrees.len() == 1 {
                    return Err(reason);
                }
                continue;
            }
        };
        worktrees.push(parse_status(&worktree_path, branch, detached, &status));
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
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("# branch.ab ") {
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
        ahead,
        behind,
    }
}

pub fn diff(worktree: &Path) -> Result<DiffReport> {
    let path = worktree.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open worktree").caused_by(error)
    })?;
    let _ = git(&path, &["rev-parse", "--show-toplevel"])
        .map_err(|reason| Error::new(ErrorCode::WorkspaceUnreadable, reason))?;
    let records = git(&path, &["worktree", "list", "--porcelain"])
        .map_err(|reason| Error::new(ErrorCode::WorkspaceUnreadable, reason))?;
    let worktrees = parse_worktrees(&records);
    let base = worktrees.first().and_then(|entry| entry.1.clone());
    let base_name = base.as_deref().unwrap_or("main");
    let base_ref = format!("refs/heads/{base_name}");
    let merge = git(&path, &["merge-base", &base_ref, "HEAD"])
        .map_err(|reason| Error::new(ErrorCode::WorkspaceUnreadable, reason))?;
    let merge = merge.trim();
    let status = git(
        &path,
        &[
            "status",
            "--ignore-submodules=all",
            "--porcelain=v2",
            "--branch",
        ],
    )
    .map_err(|reason| Error::new(ErrorCode::WorkspaceUnreadable, reason))?;
    let diff_result = run_git(
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--ignore-submodules=all",
            "--unified=3",
            merge,
        ],
        &path,
        GIT_TIMEOUT,
    )
    .map_err(|error| Error::new(ErrorCode::WorkspaceUnreadable, error.to_string()))?;
    if !diff_result.success {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            diff_result.stderr.trim(),
        ));
    }
    let truncated = diff_result.stdout_truncated;
    let safe_diff = if truncated {
        &diff_result.stdout[..diff_result.stdout.rfind('\n').unwrap_or(0)]
    } else {
        &diff_result.stdout
    };
    let (files, mut omitted, redacted_lines) = parse_diff(safe_diff);
    for line in status.lines().filter_map(|line| line.strip_prefix("? ")) {
        if let Some(reason) = diff_skip_reason(line) {
            omitted.push(OmittedFile {
                path: line.to_owned(),
                reason: reason.to_owned(),
            });
        } else {
            let item = path.join(line);
            if let Ok(metadata) = fs::symlink_metadata(&item)
                && metadata.file_type().is_file()
            {
                let reason = if metadata.len() > 512 * 1024 {
                    Some("too_large")
                } else {
                    fs::read(&item).ok().and_then(|bytes| {
                        if bytes.contains(&0) {
                            Some("binary")
                        } else if std::str::from_utf8(&bytes).is_err() {
                            Some("not_text")
                        } else {
                            None
                        }
                    })
                };
                if let Some(reason) = reason {
                    omitted.push(OmittedFile {
                        path: line.to_owned(),
                        reason: reason.to_owned(),
                    });
                }
            }
        }
    }
    Ok(DiffReport {
        worktree: display_path(&path),
        base_branch: base,
        files,
        omitted,
        redacted_lines,
        truncated,
    })
}

fn parse_diff(text: &str) -> (Vec<DiffFile>, Vec<OmittedFile>, usize) {
    let mut files = Vec::new();
    let mut omitted = Vec::new();
    let mut redacted = 0;
    let mut current: Option<DiffFile> = None;
    let mut old_line = 0;
    let mut new_line = 0;
    let mut skip_current = false;
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("diff --git a/") {
            if let Some(file) = current.take()
                && !skip_current
            {
                files.push(file);
            }
            let path = path.split_once(" b/").map_or(path, |(_, path)| path);
            skip_current = false;
            if let Some(reason) = diff_skip_reason(path) {
                omitted.push(OmittedFile {
                    path: path.to_owned(),
                    reason: reason.to_owned(),
                });
                skip_current = true;
            } else if line.contains("Binary files ") {
                omitted.push(OmittedFile {
                    path: path.to_owned(),
                    reason: "binary".to_owned(),
                });
                skip_current = true;
            }
            current = Some(DiffFile {
                path: path.to_owned(),
                hunks: Vec::new(),
            });
        } else if line.starts_with("Binary files ") {
            if let Some(file) = current.as_ref() {
                omitted.push(OmittedFile {
                    path: file.path.clone(),
                    reason: "binary".to_owned(),
                });
                skip_current = true;
            }
        } else if skip_current {
            continue;
        } else if line.starts_with("@@ ") {
            if let Some(file) = current.as_mut() {
                let (old_start, new_start) = hunk_starts(line);
                old_line = old_start;
                new_line = new_start;
                file.hunks.push(DiffHunk {
                    header: line.to_owned(),
                    lines: Vec::new(),
                });
            }
        } else if let Some(kind) = line.chars().next()
            && matches!(kind, ' ' | '+' | '-')
        {
            let old = (kind != '+').then_some(old_line);
            let new = (kind != '-').then_some(new_line);
            if kind != '+' {
                old_line += 1;
            }
            if kind != '-' {
                new_line += 1;
            }
            let content = line.get(1..).unwrap_or_default();
            let extension = current
                .as_ref()
                .map_or("", |file| file.path.rsplit('.').next().unwrap_or(""));
            let (safe, count) = redact(
                content,
                matches!(
                    extension,
                    "yaml" | "yml" | "toml" | "ini" | "conf" | "cfg" | "properties" | "tfvars"
                ),
            );
            redacted += count;
            let text = safe
                .first()
                .cloned()
                .unwrap_or_else(|| "[redacted]".to_owned());
            if let Some(hunk) = current.as_mut().and_then(|file| file.hunks.last_mut()) {
                hunk.lines.push(DiffLine {
                    kind: kind.to_string(),
                    old_line: old,
                    new_line: new,
                    text,
                });
            }
        }
    }
    if let Some(file) = current
        && !skip_current
    {
        files.push(file);
    }
    (files, omitted, redacted)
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

fn git(directory: &Path, args: &[&str]) -> std::result::Result<String, String> {
    let result = run_git(args, directory, GIT_TIMEOUT).map_err(|error| error.to_string())?;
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
