use std::collections::{BTreeMap, BTreeSet};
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
const WATCHED: &str = "H ";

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
    is_changed: Option<BTreeMap<String, bool>>,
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
            .iter()
            .copied()
            .filter(|path| state.is_changed.is_some() && !is_as_read(root, path, hits))
            .collect();
        if !moved.is_empty() {
            state.problem = Some("some files changed while they were read");
        } else if state.problem.is_none()
            && let Some(is_changed) = &state.is_changed
            && !paths.iter().all(|path| is_changed.contains_key(*path))
        {
            state.problem = Some("Git does not watch some files for changes");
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
                        state.is_changed.as_ref()?.get(&hit.path).copied()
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
        let top = root
            .ancestors()
            .find(|folder| folder.join(".git").symlink_metadata().is_ok());
        let Some(top) = top else {
            return Self::unread("not a Git worktree");
        };
        Self::status(root, top, paths)
            .unwrap_or_else(|| Self::unread("Git state could not be read"))
    }

    fn unread(problem: &'static str) -> Self {
        Self {
            problem: Some(problem),
            ..Self::default()
        }
    }

    fn status(root: &Path, top: &Path, paths: &BTreeSet<&str>) -> Option<Self> {
        let within = |path: &str| {
            let path = top.join(path);
            Some(path.strip_prefix(root).ok()?.to_str()?.to_owned())
        };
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
        let mut listed = vec![
            "--literal-pathspecs",
            "ls-files",
            "--stage",
            "-v",
            "-z",
            "--full-name",
            "--",
        ];
        for args in [&mut args, &mut listed] {
            args.extend(paths);
            if paths.is_empty() {
                args.push(MATCHES_NOTHING);
            }
        }
        let (watched, is_watched_cut) = answer(root, &listed)?;
        let (listing, is_cut) = answer(root, &args)?;
        let (after, is_after_cut) = answer(root, &listed)?;
        let mut state = Self::default();
        let mut is_changed = BTreeMap::new();
        let before = watched.split_terminator('\0').collect::<BTreeSet<_>>();
        let after = after.split_terminator('\0').collect::<BTreeSet<_>>();
        for entry in before.intersection(&after) {
            if entry.starts_with(WATCHED) {
                let (_, path) = entry.split_once('\t')?;
                is_changed.insert(within(path)?, false);
            }
        }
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
                    is_changed.insert(within(path)?, true);
                }
            }
        }
        if is_cut || is_watched_cut || is_after_cut {
            state.problem = Some("too many changes to list");
        } else {
            for entry in before.symmetric_difference(&after) {
                let (_, path) = entry.split_once('\t')?;
                is_changed.remove(&within(path)?);
                state.problem = Some("Git tracking changed while reading the files");
            }
            state.is_changed = Some(is_changed);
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
