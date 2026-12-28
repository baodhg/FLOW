use super::{Failure, Scope, SessionImpactRegistry, Target};
use crate::edit_event::Action;
use crate::impact::MAX_BYTES;
use crate::live_impact::LiveImpact;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

const FILE_LIMIT: usize = 16;
const ROW_LIMIT: usize = 2048;

#[derive(Serialize, Default)]
pub struct SessionDiff {
    pub files: Vec<FileDiff>,
    pub omitted: usize,
}

#[derive(Serialize, Default)]
pub struct FileDiff {
    pub path: String,
    pub status: Option<&'static str>,
    pub added: Vec<(usize, String)>,
    pub removed: Vec<(usize, String)>,
    pub problem: Option<String>,
}

fn rows(
    text: &str,
    indices: &[(usize, crate::impact::Operation)],
    remaining: &mut usize,
) -> Result<Vec<(usize, String)>, Failure> {
    let lines: Vec<_> = text.lines().collect();
    indices
        .iter()
        .map(|(number, _)| {
            let line = lines.get(number - 1).ok_or(Failure::Unverified)?;
            *remaining = remaining.checked_sub(line.len()).ok_or(Failure::Limit)?;
            Ok((*number, (*line).to_owned()))
        })
        .collect()
}

fn changes(
    stream: &LiveImpact,
    session: u64,
    root: &Path,
    path: &str,
    now: &str,
    bytes: &mut usize,
    lines: &mut usize,
) -> Result<FileDiff, Failure> {
    if stream.writing(root.join(path).to_str().ok_or(Failure::Path)?) {
        return Err(Failure::Unverified);
    }
    let target = Target { tree: 1, path };
    let journal = stream.journal();
    let impact = journal.current(Scope::Session(session), target, now)?;
    let rest = lines
        .checked_sub(impact.added.len() + impact.removed.len())
        .ok_or(Failure::Limit)?;
    let mut budget = *bytes;
    let added = rows(now, &impact.added, &mut budget)?;
    let removed = rows(journal.original(target, now)?, &impact.removed, &mut budget)?;
    *bytes = budget;
    *lines = rest;
    Ok(FileDiff {
        path: path.into(),
        added,
        removed,
        problem: None,
        status: None,
    })
}

impl SessionImpactRegistry {
    pub(crate) fn diff(&self, session: u64, root: &Path) -> Result<SessionDiff, Failure> {
        let metadata = root.symlink_metadata().map_err(|_| Failure::Unverified)?;
        if !metadata.is_dir() {
            return Err(Failure::Path);
        }
        use std::os::unix::fs::MetadataExt;
        let identity = (metadata.dev(), metadata.ino());
        let group = self
            .groups
            .lock()
            .map_err(|_| Failure::Unverified)?
            .get(&(root.to_owned(), identity.0, identity.1))
            .and_then(std::sync::Weak::upgrade);
        let Some(group) = group else {
            return Err(Failure::Unverified);
        };
        let (revision, paths) = {
            let state = group.state.lock().map_err(|_| Failure::Unverified)?;
            let generation = state.members.get(&session).ok_or(Failure::Identity)?;
            if generation.is_some_and(|value| value != state.generation) {
                return Err(Failure::HistoryReset);
            }
            let mut paths = BTreeMap::new();
            for entry in state.stream.journal().history(Scope::Session(session)) {
                let status = paths.entry(entry.path.clone()).or_insert("modified");
                match entry.action {
                    Action::Update => {}
                    Action::Create => *status = "added",
                    Action::Delete | Action::MoveFrom(_) => *status = "deleted",
                    Action::MoveTo(_) => *status = "renamed",
                }
            }
            for path in state.stream.journal().move_destinations() {
                if !paths.contains_key(path)
                    && state
                        .stream
                        .journal()
                        .owns_lines(session, Target { tree: 1, path })
                {
                    paths.insert(path.to_owned(), "modified");
                }
            }
            (state.revision, paths)
        };
        let mut report = SessionDiff {
            omitted: paths.len().saturating_sub(FILE_LIMIT),
            ..Default::default()
        };
        let mut bytes = MAX_BYTES;
        let mut lines = ROW_LIMIT;
        for (path, status) in paths.into_iter().take(FILE_LIMIT) {
            let result = super::snapshot(root, &path).and_then(|text| {
                let state = group.state.lock().map_err(|_| Failure::Unverified)?;
                if state.revision != revision {
                    return Err(Failure::Unverified);
                }
                if state
                    .stream
                    .present(root.join(&path).to_str().ok_or(Failure::Path)?)
                    != Some(text.is_some())
                {
                    return Err(Failure::Revision);
                }
                changes(
                    &state.stream,
                    session,
                    root,
                    &path,
                    text.as_deref().unwrap_or_default(),
                    &mut bytes,
                    &mut lines,
                )
            });
            report.files.push(
                result
                    .map(|mut file| {
                        file.status = Some(status);
                        file
                    })
                    .unwrap_or_else(|reason| FileDiff {
                        path,
                        problem: Some(format!("{reason:?}")),
                        ..Default::default()
                    }),
            );
        }
        let current = root.symlink_metadata().map_err(|_| Failure::Unverified)?;
        let state = group.state.lock().map_err(|_| Failure::Unverified)?;
        if (current.dev(), current.ino()) != identity
            || state.revision != revision
            || !state.members.contains_key(&session)
        {
            return Err(Failure::Unverified);
        }
        Ok(report)
    }
}
