use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::context::code_label;
use crate::process::run_git;
use crate::search::Hit;
use crate::workspace::{read_file, safe_source_label};

const GIT_LIMIT: Duration = Duration::from_secs(10);
const DIGEST_BYTES: usize = 8;
const MATCHES_NOTHING: &str = ".git";
const CHANGED_FIELDS: usize = 8;
const CONFLICTED_FIELDS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    File,
    ProjectRule,
    AgentReport,
}

#[derive(Debug, Serialize)]
pub struct SourceExcerpt {
    pub label: String,
    pub basis: Basis,
    pub has_uncommitted_changes: Option<bool>,
    pub digest: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ContextSource {
    pub worktree: Option<String>,
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub problem: Option<&'static str>,
    pub excerpts: Vec<SourceExcerpt>,
}

#[derive(Default)]
struct GitState {
    branch: Option<String>,
    commit: Option<String>,
    changed: Option<BTreeSet<String>>,
    problem: Option<&'static str>,
}

impl ContextSource {
    pub fn of_hits(root: &Path, hits: &[Hit]) -> Self {
        let labels: Vec<_> = hits.iter().map(code_label).collect();
        Self::of(root, &labels, hits)
    }

    pub fn of(root: &Path, labels: &[String], hits: &[Hit]) -> Self {
        let paths: BTreeSet<&str> = hits
            .iter()
            .filter(|hit| labels.contains(&code_label(hit)))
            .map(|hit| hit.path.as_str())
            .collect();
        let mut state = GitState::read(root, &paths);
        let moved: BTreeSet<&str> = paths
            .into_iter()
            .filter(|path| state.changed.is_some() && !is_as_read(root, path, hits))
            .collect();
        if !moved.is_empty() {
            state.problem = Some("some files changed while they were read");
        }
        let excerpts = labels
            .iter()
            .map(|label| {
                let hit = hits.iter().find(|hit| code_label(hit) == *label);
                SourceExcerpt {
                    label: label.clone(),
                    basis: basis_of(label, hit),
                    has_uncommitted_changes: hit.and_then(|hit| {
                        if moved.contains(hit.path.as_str()) {
                            return None;
                        }
                        let changed = state.changed.as_ref()?;
                        Some(changed.contains(&hit.path))
                    }),
                    digest: hit.map(|hit| digest(&hit.text)),
                }
            })
            .collect();
        Self {
            worktree: root
                .file_name()
                .and_then(|name| shareable(&name.to_string_lossy())),
            branch: state.branch.as_deref().and_then(shareable),
            commit: state.commit,
            problem: state.problem,
            excerpts,
        }
    }
}

impl GitState {
    fn read(root: &Path, paths: &BTreeSet<&str>) -> Self {
        let is_inside = root
            .ancestors()
            .any(|folder| folder.join(".git").symlink_metadata().is_ok());
        if !is_inside {
            return Self::unread("not a Git worktree");
        }
        Self::status(root, paths).unwrap_or_else(|| Self::unread("Git state could not be read"))
    }

    fn unread(problem: &'static str) -> Self {
        Self {
            problem: Some(problem),
            ..Self::default()
        }
    }

    fn status(root: &Path, paths: &BTreeSet<&str>) -> Option<Self> {
        let prefix = answer(root, &["rev-parse", "--show-prefix"])?.0;
        let prefix = prefix.trim_end_matches('\n');
        let mut args = vec![
            "--literal-pathspecs",
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--no-ahead-behind",
            "--no-renames",
            "--untracked-files=all",
            "--",
        ];
        args.extend(paths);
        if paths.is_empty() {
            args.push(MATCHES_NOTHING);
        }
        let (listing, is_cut) = answer(root, &args)?;
        let mut state = Self::default();
        let mut changed = BTreeSet::new();
        for entry in listing.split_terminator('\0') {
            let (kind, rest) = entry.split_once(' ')?;
            match kind {
                "#" => match rest.split_once(' ') {
                    Some(("branch.oid", id)) if id != "(initial)" => {
                        state.commit = Some(id.to_owned());
                    }
                    Some(("branch.head", name)) if name != "(detached)" => {
                        state.branch = Some(name.to_owned());
                    }
                    _ => {}
                },
                _ => {
                    let path = match kind {
                        "1" => rest.splitn(CHANGED_FIELDS, ' ').last()?,
                        "u" => rest.splitn(CONFLICTED_FIELDS, ' ').last()?,
                        _ => rest,
                    };
                    changed.insert(path.strip_prefix(prefix)?.to_owned());
                }
            }
        }
        if is_cut {
            state.problem = Some("too many changes to list");
        } else {
            state.changed = Some(changed);
        }
        Some(state)
    }
}

fn answer(root: &Path, args: &[&str]) -> Option<(String, bool)> {
    let result = run_git(args, root, GIT_LIMIT).ok()?;
    result
        .success
        .then_some((result.stdout, result.stdout_truncated))
}

fn is_as_read(root: &Path, path: &str, hits: &[Hit]) -> bool {
    let Ok((file, _)) = read_file(root, path) else {
        return false;
    };
    hits.iter().filter(|hit| hit.path == path).all(|hit| {
        file.lines
            .get(hit.start_line - 1..hit.end_line)
            .is_some_and(|lines| lines.join("\n") == hit.text)
    })
}

fn basis_of(label: &str, hit: Option<&Hit>) -> Basis {
    if hit.is_some() {
        Basis::File
    } else if label.starts_with("rule ") {
        Basis::ProjectRule
    } else {
        Basis::AgentReport
    }
}

fn shareable(label: &str) -> Option<String> {
    safe_source_label(label).then(|| label.to_owned())
}

fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .take(DIGEST_BYTES)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
