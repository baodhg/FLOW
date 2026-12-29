use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorCode, Result};
use crate::git::FileStatus;
use crate::process::{Finished, run_git};

const GIT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ChangedPath {
    pub path: String,
    pub status: FileStatus,
    pub modified: Option<SystemTime>,
    pub is_folder: bool,
}

pub type PathsReading = std::result::Result<Vec<ChangedPath>, Arc<Error>>;

impl ChangedPath {
    pub fn at(worktree: &Path, path: &str, status: FileStatus) -> Self {
        let metadata = match status {
            FileStatus::Deleted => None,
            _ => fs::symlink_metadata(worktree.join(path)).ok(),
        };
        Self {
            path: path.to_owned(),
            status,
            modified: metadata
                .as_ref()
                .and_then(|metadata| metadata.modified().ok()),
            is_folder: path.ends_with('/') || metadata.is_some_and(|metadata| metadata.is_dir()),
        }
    }
}

pub fn uncommitted(worktree: &Path) -> Result<(usize, PathsReading)> {
    let status = read(
        worktree,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    let entries = status_entries(&status.stdout);
    let count = entries.len();
    if status.stdout_truncated {
        return Ok((count, Err(Arc::new(cut_short("git status")))));
    }
    let paths: BTreeMap<&str, FileStatus> = entries.into_iter().collect();
    Ok((count, Ok(stamped(worktree, paths))))
}

pub fn committed(worktree: &Path, from: &str, to: &str) -> Result<Vec<ChangedPath>> {
    let listing = read(
        worktree,
        &[
            "diff",
            "--no-ext-diff",
            "--find-renames",
            "--no-relative",
            "--ignore-submodules=dirty",
            "--name-status",
            "-z",
            from,
            to,
        ],
    )?;
    if listing.stdout_truncated {
        return Err(cut_short("git diff"));
    }
    Ok(stamped(worktree, committed_entries(&listing.stdout)))
}

fn stamped<'a>(
    worktree: &Path,
    entries: impl IntoIterator<Item = (&'a str, FileStatus)>,
) -> Vec<ChangedPath> {
    entries
        .into_iter()
        .map(|(path, status)| ChangedPath::at(worktree, path, status))
        .collect()
}

fn status_entries(text: &str) -> Vec<(&str, FileStatus)> {
    let mut fields = text.split_terminator('\0');
    let mut entries = Vec::new();
    while let Some(field) = fields.next() {
        let (Some(letters), Some(path)) = (field.get(..2), field.get(3..)) else {
            continue;
        };
        if letters.contains(['R', 'C']) {
            fields.next();
        }
        let status = if letters == "??" {
            FileStatus::Untracked
        } else if letters.contains('D') {
            FileStatus::Deleted
        } else if letters.contains('R') {
            FileStatus::Renamed
        } else if letters.contains(['A', 'C']) {
            FileStatus::Added
        } else {
            FileStatus::Modified
        };
        entries.push((path, status));
    }
    entries
}

fn committed_entries(text: &str) -> Vec<(&str, FileStatus)> {
    let mut fields = text.split_terminator('\0');
    let mut entries = Vec::new();
    while let (Some(letters), Some(path)) = (fields.next(), fields.next()) {
        let (path, status) = match letters.chars().next() {
            Some('R') => (fields.next().unwrap_or(path), FileStatus::Renamed),
            Some('C') => (fields.next().unwrap_or(path), FileStatus::Added),
            Some('A') => (path, FileStatus::Added),
            Some('D') => (path, FileStatus::Deleted),
            _ => (path, FileStatus::Modified),
        };
        entries.push((path, status));
    }
    entries
}

fn cut_short(command: &str) -> Error {
    unreadable().caused_by(format!("{command} output exceeded the size limit"))
}

fn unreadable() -> Error {
    Error::new(
        ErrorCode::WorkspaceUnreadable,
        "cannot list the changed files",
    )
}

fn read(worktree: &Path, args: &[&str]) -> Result<Finished> {
    let result =
        run_git(args, worktree, GIT_TIMEOUT).map_err(|error| unreadable().caused_by(error))?;
    if result.success {
        return Ok(result);
    }
    let reason = result.stderr.trim();
    Err(unreadable().caused_by(if reason.is_empty() {
        format!("git {} failed", args.first().unwrap_or(&""))
    } else {
        reason.to_owned()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tên_cũ_của_tệp_đổi_tên_không_bị_tính_là_một_tệp() {
        let entries = status_entries("R  new.rs\0old.rs\0?? có dấu.rs\0 D gone.rs\0AM added.rs\0");
        assert_eq!(
            entries,
            [
                ("new.rs", FileStatus::Renamed),
                ("có dấu.rs", FileStatus::Untracked),
                ("gone.rs", FileStatus::Deleted),
                ("added.rs", FileStatus::Added),
            ]
        );
        assert_eq!(
            committed_entries("R090\0old.rs\0new.rs\0M\0kept.rs\0D\0gone.rs\0"),
            [
                ("new.rs", FileStatus::Renamed),
                ("kept.rs", FileStatus::Modified),
                ("gone.rs", FileStatus::Deleted),
            ]
        );
    }
}
