use super::{Failure, Scope, SessionImpactRegistry, Target};
use crate::edit_event::Action;
use crate::impact::MAX_BYTES;
use crate::live_impact::LiveImpact;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

const FILE_LIMIT: usize = 200;
const ROW_LIMIT: usize = 2048;

#[derive(Serialize, Default)]
pub struct SessionDiff {
    pub files: Vec<FileDiff>,
    pub omitted: usize,
    pub missed: Vec<MissedEdit>,
    pub missed_total: usize,
}

#[derive(Clone, Serialize)]
pub struct MissedEdit {
    pub path: String,
    pub reason: Failure,
}

#[derive(Serialize, Default)]
pub struct FileDiff {
    pub path: String,
    pub status: Option<&'static str>,
    pub added: Vec<(usize, String)>,
    pub removed: Vec<(usize, String)>,
    pub added_total: usize,
    pub removed_total: usize,
    pub outside: usize,
    pub others: Vec<u64>,
    pub problem: Option<String>,
}

fn rows(
    text: &str,
    numbers: &[usize],
    remaining: &mut usize,
) -> Result<Vec<(usize, String)>, Failure> {
    let lines: Vec<_> = text.lines().collect();
    numbers
        .iter()
        .map(|number| {
            let line = lines.get(number - 1).ok_or(Failure::Unverified)?;
            *remaining = remaining.checked_sub(line.len()).ok_or(Failure::Limit)?;
            Ok((*number, (*line).to_owned()))
        })
        .collect()
}

struct Budget {
    bytes: usize,
    lines: usize,
}

impl Budget {
    fn take(
        &mut self,
        base: &str,
        now: &str,
        added: &[usize],
        removed: &[usize],
    ) -> Result<[Vec<(usize, String)>; 2], Failure> {
        let lines = self
            .lines
            .checked_sub(added.len() + removed.len())
            .ok_or(Failure::Limit)?;
        let mut bytes = self.bytes;
        let taken = [
            rows(now, added, &mut bytes)?,
            rows(base, removed, &mut bytes)?,
        ];
        *self = Self { bytes, lines };
        Ok(taken)
    }
}

fn changes(
    stream: &LiveImpact,
    session: u64,
    root: &Path,
    path: &str,
    now: Option<&str>,
    budget: &mut Budget,
) -> Result<FileDiff, Failure> {
    let absolute = root.join(path);
    let absolute = absolute.to_str().ok_or(Failure::Path)?;
    if stream.writing(absolute) && !stream.matches_snapshot(absolute, now) {
        return Err(Failure::Unverified);
    }
    let text = now.unwrap_or_default();
    let settled = stream
        .journal()
        .settled(session, Target { tree: 1, path }, text)?;
    let (rows, problem) = match budget.take(settled.base, text, &settled.added, &settled.removed) {
        Err(Failure::Limit) => (Default::default(), Some(format!("{:?}", Failure::Limit))),
        other => (other?, None),
    };
    let [added, removed] = rows;
    Ok(FileDiff {
        path: path.into(),
        added,
        removed,
        added_total: settled.added.len(),
        removed_total: settled.removed.len(),
        outside: settled.outside,
        problem,
        ..Default::default()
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
        let mut budget = Budget {
            bytes: MAX_BYTES,
            lines: ROW_LIMIT,
        };
        for (path, status) in paths.into_iter().take(FILE_LIMIT) {
            let result = super::snapshot(root, &path).and_then(|text| {
                let state = group.state.lock().map_err(|_| Failure::Unverified)?;
                if state.revision != revision {
                    return Err(Failure::Unverified);
                }
                let mut file = changes(
                    &state.stream,
                    session,
                    root,
                    &path,
                    text.as_deref(),
                    &mut budget,
                )?;
                if state
                    .stream
                    .present(root.join(&path).to_str().ok_or(Failure::Path)?)
                    == Some(text.is_some())
                {
                    file.status = Some(status);
                } else {
                    file.outside = file.outside.max(1);
                }
                file.others = state
                    .stream
                    .journal()
                    .editors(Target {
                        tree: 1,
                        path: &path,
                    })
                    .into_iter()
                    .filter(|other| *other != session && state.members.contains_key(other))
                    .collect();
                let vanished = text.is_none()
                    && status == "added"
                    && file.added_total + file.removed_total == 0;
                Ok((!vanished).then_some(file))
            });
            match result {
                Ok(file) => report.files.extend(file),
                Err(reason) => report.files.push(FileDiff {
                    path,
                    problem: Some(format!("{reason:?}")),
                    ..Default::default()
                }),
            }
        }
        let current = root.symlink_metadata().map_err(|_| Failure::Unverified)?;
        let state = group.state.lock().map_err(|_| Failure::Unverified)?;
        if (current.dev(), current.ino()) != identity
            || state.revision != revision
            || !state.members.contains_key(&session)
        {
            return Err(Failure::Unverified);
        }
        if let Some(missed) = state.missed.get(&session) {
            report.missed = missed.edits.clone();
            report.missed_total = missed.total;
        }
        Ok(report)
    }
}
