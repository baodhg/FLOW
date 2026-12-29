use std::path::Path;

use serde::Serialize;

use crate::error::Result;
use crate::git::{branch_base, read};
use crate::process::EMPTY_TREE;
use crate::workspace::is_sensitive_path;

const SAMPLES: [&str; 5] = ["example", "sample", "template", "dist", "defaults"];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExposedSecret {
    pub path: String,
    pub is_tracked: bool,
}

pub fn should_be_ignored(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    is_sensitive_path(path) && !name.split('.').any(|part| SAMPLES.contains(&part))
}

pub fn exposed_secrets(worktree: &Path) -> Result<Vec<ExposedSecret>> {
    let base = branch_base(worktree).unwrap_or_else(|_| EMPTY_TREE.to_owned());
    let added = read(
        worktree,
        &[
            "diff",
            "--cached",
            "--name-only",
            "--no-relative",
            "--no-renames",
            "--diff-filter=A",
            "-z",
            &base,
            "--",
        ],
    )?;
    let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
    let untracked = read(
        Path::new(top.trim_end_matches('\n')),
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?;
    let listed = |text: &str, is_tracked: bool| {
        text.split_terminator('\0')
            .filter(|path| should_be_ignored(path))
            .map(|path| ExposedSecret {
                path: path.to_owned(),
                is_tracked,
            })
            .collect::<Vec<_>>()
    };
    let mut found = listed(&untracked, false);
    found.extend(listed(&added, true));
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}
