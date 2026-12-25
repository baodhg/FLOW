use std::path::Path;

use flow_local::error::Result;
use flow_local::git::{Worktree, list_repositories};
use serde::Serialize;

pub const REPOSITORY_DEPTH: usize = 3;

#[derive(Debug, Serialize)]
pub struct WorktreeList {
    pub worktrees: Vec<WorktreeChoice>,
    pub unreadable: Vec<UnreadableRepository>,
    pub skipped: usize,
}

#[derive(Debug, Serialize)]
pub struct WorktreeChoice {
    pub id: Option<String>,
    pub path: String,
    pub repository: String,
    pub base_branch: Option<String>,
    pub branch: Option<String>,
    pub changed: usize,
    pub untracked: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct UnreadableRepository {
    pub path: String,
    pub reason: String,
}

pub fn list_worktrees(folder: &Path, worktree_folder: Option<&Path>) -> Result<WorktreeList> {
    let listing = list_repositories(folder, REPOSITORY_DEPTH)?;
    let mut worktrees = Vec::new();
    let mut unreadable = Vec::new();
    for repository in listing.repos {
        if !repository.readable {
            unreadable.push(UnreadableRepository {
                path: repository.path,
                reason: repository.reason.unwrap_or_default(),
            });
            continue;
        }
        let main = repository.worktrees.first().map_or("", |main| &main.path);
        let name = Path::new(main).file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        for worktree in repository.worktrees {
            worktrees.push(WorktreeChoice {
                id: id_inside(folder, worktree_folder, &worktree),
                path: worktree.path,
                repository: name.clone(),
                base_branch: repository.branch.clone(),
                branch: worktree.branch,
                changed: worktree.changed,
                untracked: worktree.untracked,
            });
        }
    }
    Ok(WorktreeList {
        worktrees,
        skipped: listing.skipped - unreadable.len(),
        unreadable,
    })
}

fn id_inside(folder: &Path, worktree_folder: Option<&Path>, worktree: &Worktree) -> Option<String> {
    let path = Path::new(&worktree.path).canonicalize().ok()?;
    if let Ok(relative) = path.strip_prefix(folder) {
        let relative = relative.to_str()?;
        return Some(if relative.is_empty() { "." } else { relative }.to_owned());
    }
    path.strip_prefix(worktree_folder?).ok()?;
    path.to_str().map(str::to_owned)
}
