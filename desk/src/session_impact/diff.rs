use super::service::{Authored, Owners};
use super::{Failure, Group, Joined, Parked, SessionImpactRegistry, State, Target};
use crate::edit_event::Action;
use crate::edit_event::MAX_BYTES;
use crate::impact::Merged;
use crate::live_impact::LiveImpact;
use flow_local::git::{
    branch_tips, checked_out_branch, committed_text, common_commit, incoming_heads,
};
use flow_local::landed_commits::{landed_commits, last_checkout};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

const FILE_LIMIT: usize = 200;
const ROW_LIMIT: usize = 2048;

#[derive(Serialize, Deserialize, Default)]
pub struct SessionDiff {
    pub files: Vec<FileDiff>,
    pub omitted: usize,
    pub missed: Vec<MissedEdit>,
    pub missed_total: usize,
    pub elsewhere: Vec<BranchDiff>,
    pub branches_omitted: usize,
}

#[derive(Serialize, Deserialize)]
pub struct BranchDiff {
    pub branch: String,
    pub deleted: bool,
    pub files: Vec<FileDiff>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct MissedEdit {
    pub path: String,
    pub reason: Failure,
}

#[derive(Serialize, Deserialize, Default)]
pub struct FileDiff {
    pub path: String,
    pub status: Option<Cow<'static, str>>,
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
    files: usize,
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
        (self.bytes, self.lines) = (bytes, lines);
        Ok(taken)
    }
}

struct Touched {
    status: &'static str,
    recent: bool,
}

fn touched(stream: &LiveImpact, session: u64) -> BTreeMap<String, Touched> {
    let journal = stream.journal();
    let mut paths = BTreeMap::new();
    for (entry, recent) in journal.touched(session) {
        let file = paths.entry(entry.path.clone()).or_insert(Touched {
            status: "modified",
            recent,
        });
        file.recent |= recent;
        match entry.action {
            Action::Update => {}
            Action::Create => file.status = "added",
            Action::Delete | Action::MoveFrom(_) => file.status = "deleted",
            Action::MoveTo(_) => file.status = "renamed",
        }
    }
    for (path, recent) in journal.move_destinations() {
        if !paths.contains_key(path) && journal.owns_lines(session, Target { tree: 1, path }) {
            paths.insert(
                path.to_owned(),
                Touched {
                    status: "modified",
                    recent,
                },
            );
        }
    }
    paths
}

fn changes(
    stream: &LiveImpact,
    session: u64,
    path: &str,
    now: Option<&str>,
    merged: &[Merged<'_>],
    budget: &mut Budget,
) -> Result<(FileDiff, BTreeSet<u64>), Failure> {
    let text = now.unwrap_or_default();
    let settled = stream
        .journal()
        .settled(session, Target { tree: 1, path }, text, merged)?;
    let (rows, problem) = match budget.take(&settled.base, text, &settled.added, &settled.removed) {
        Err(Failure::Limit) => (Default::default(), Some(format!("{:?}", Failure::Limit))),
        other => (other?, None),
    };
    let [added, removed] = rows;
    let diff = FileDiff {
        path: path.into(),
        added,
        removed,
        added_total: settled.added.len(),
        removed_total: settled.removed.len(),
        outside: settled.outside,
        problem,
        ..Default::default()
    };
    Ok((diff, settled.credited))
}

fn others(
    state: &State,
    stream: &LiveImpact,
    session: u64,
    path: &str,
    credited: BTreeSet<u64>,
) -> Vec<u64> {
    let mut editors = stream.journal().editors(Target { tree: 1, path });
    editors.extend(credited);
    editors
        .into_iter()
        .filter(|other| *other != session && state.members.contains_key(other))
        .collect()
}

fn unread(path: String, reason: Failure) -> FileDiff {
    FileDiff {
        path,
        problem: Some(format!("{reason:?}")),
        ..Default::default()
    }
}

fn current(
    state: &State,
    session: u64,
    root: &Path,
    (path, file): (&str, &Touched),
    text: Option<&str>,
    budget: &mut Budget,
) -> Result<Option<FileDiff>, Failure> {
    let target = Target { tree: 1, path };
    let absolute = root.join(path);
    let absolute = absolute.to_str().ok_or(Failure::Path)?;
    if state.stream.writing(absolute) && !state.stream.matches_snapshot(absolute, text) {
        return Err(Failure::Unverified);
    }
    let sources = state.parked.iter().rev().map(|parked| &parked.stream);
    let stream = std::iter::once(&state.stream)
        .chain(sources)
        .find(|stream| stream.journal().tracks(target))
        .ok_or(Failure::Unverified)?;
    let merged = merged(state, path);
    let (mut diff, credited) = changes(stream, session, path, text, &merged, budget)?;
    if stream.present(absolute) == Some(text.is_some()) {
        diff.status = Some(file.status.into());
    } else {
        diff.outside = diff.outside.max(1);
    }
    diff.others = others(state, stream, session, path, credited);
    let empty = diff.added_total + diff.removed_total == 0;
    let vanished = text.is_none() && file.status == "added";
    Ok((!empty || file.recent && !vanished).then_some(diff))
}

fn merged<'a>(state: &'a State, path: &str) -> Vec<Merged<'a>> {
    let parked = state.parked.iter().rev();
    parked
        .flat_map(|parked| {
            let texts = parked.joined.texts.iter();
            texts
                .filter(move |((_, name), _)| name == path)
                .filter_map(|((commit, _), text)| {
                    Some(Merged {
                        journal: parked.stream.journal(),
                        text,
                        only: match parked.joined.landed.get(commit) {
                            Some(files) => Some(files.get(path)?),
                            None => None,
                        },
                    })
                })
        })
        .collect()
}

struct Joining {
    branch: String,
    paths: Vec<String>,
    joined: Joined,
}

fn joining(state: &State, session: u64, here: &BTreeMap<String, Touched>) -> Vec<Joining> {
    let parked = state.parked.iter();
    parked
        .map(|parked| {
            let journal = parked.stream.journal();
            let mut paths: BTreeSet<_> = touched(&parked.stream, session).into_keys().collect();
            let shared = here
                .keys()
                .filter(|path| journal.tracks(Target { tree: 1, path }));
            paths.extend(shared.cloned());
            Joining {
                branch: parked.branch.clone(),
                paths: paths.into_iter().take(FILE_LIMIT).collect(),
                joined: parked.joined.clone(),
            }
        })
        .filter(|joining| !joining.paths.is_empty())
        .collect()
}

fn read_joined(root: &Path, joining: &mut [Joining]) -> Result<(), Failure> {
    if joining.is_empty() {
        return Ok(());
    }
    let names: Vec<_> = joining.iter().map(|item| item.branch.as_str()).collect();
    let mut tips = branch_tips(root, &names).map_err(|_| Failure::Unverified)?;
    let heads = incoming_heads(root).map_err(|_| Failure::Unverified)?;
    for Joining {
        branch,
        paths,
        joined,
    } in joining
    {
        let known = || (!joined.tip.is_empty()).then(|| joined.tip.clone());
        let tip = tips.remove(branch).or_else(known);
        let Some(tip) = tip.or_else(|| last_checkout(root, branch)) else {
            continue;
        };
        if joined.tip != tip || joined.heads != heads {
            let found = heads
                .iter()
                .filter_map(|head| common_commit(root, &tip, head));
            joined.commits = found.collect::<BTreeSet<_>>().into_iter().collect();
            joined.landed.clear();
            for head in &heads {
                let landed = landed_commits(root, &tip, head).unwrap_or_default();
                joined.landed.extend(landed);
            }
            joined.texts.retain(|(commit, _), _| {
                joined.commits.contains(commit) || joined.landed.contains_key(commit)
            });
            joined.tip = tip;
            joined.heads.clone_from(&heads);
        }
        let merged = joined.commits.iter().map(|commit| (commit, None));
        let landed = joined.landed.iter();
        let landed = landed.map(|(commit, files)| (commit, Some(files)));
        for (commit, files) in merged.chain(landed) {
            let paths = paths.iter();
            for path in paths.filter(|path| files.is_none_or(|files| files.contains_key(*path))) {
                let key = (commit.clone(), path.clone());
                if joined.texts.contains_key(&key) {
                    continue;
                }
                let text = committed_text(root, commit, path).map_err(|_| Failure::Unverified)?;
                joined.texts.insert(key, text.unwrap_or_default());
            }
        }
    }
    Ok(())
}

fn arrived(state: &State, session: u64, paths: &mut BTreeMap<String, Touched>) {
    for parked in state.parked.iter().rev() {
        for (path, file) in touched(&parked.stream, session) {
            let target = Target {
                tree: 1,
                path: &path,
            };
            let owns = |text: &String| {
                let settled = parked.stream.journal().settled(session, target, text, &[]);
                settled.is_ok_and(|own| own.added.len() + own.removed.len() > 0)
            };
            let mut texts = parked.joined.texts.iter();
            if !paths.contains_key(&path)
                && texts.any(|((_, name), text)| *name == path && owns(text))
            {
                let recent = false;
                paths.insert(path, Touched { recent, ..file });
            }
        }
    }
}

struct Absent {
    branch: String,
    commit: Option<String>,
    paths: BTreeMap<String, Touched>,
    texts: BTreeMap<String, Result<Option<String>, Failure>>,
}

fn absent(state: &State, session: u64) -> Vec<Absent> {
    let parked = state.parked.iter().rev();
    parked
        .map(|parked| Absent {
            branch: parked.branch.clone(),
            commit: None,
            paths: touched(&parked.stream, session),
            texts: BTreeMap::new(),
        })
        .filter(|branch| !branch.paths.is_empty())
        .collect()
}

fn read_commits(group: &Group, root: &Path, branches: &mut [Absent]) -> Result<(), Failure> {
    let names: Vec<_> = branches.iter().map(|item| item.branch.as_str()).collect();
    let mut tips = branch_tips(root, &names).map_err(|_| Failure::Unverified)?;
    for branch in branches {
        let Some(commit) = tips.remove(&branch.branch) else {
            continue;
        };
        let known = {
            let state = group.state.lock().map_err(|_| Failure::Unverified)?;
            state
                .parked
                .iter()
                .find(|parked| parked.branch == branch.branch && parked.commit == commit)
                .map(|parked| parked.texts.clone())
                .unwrap_or_default()
        };
        for path in branch.paths.keys().take(FILE_LIMIT) {
            let text = match known.get(path) {
                Some(text) => Ok(text.clone()),
                None => committed_text(root, &commit, path).map_err(|_| Failure::Unverified),
            };
            branch.texts.insert(path.clone(), text);
        }
        branch.commit = Some(commit);
    }
    Ok(())
}

fn remember(parked: &mut Parked, branch: &Absent) {
    let Some(commit) = &branch.commit else {
        return;
    };
    if parked.commit != *commit {
        parked.commit.clone_from(commit);
        parked.texts.clear();
    }
    for (path, text) in &branch.texts {
        if let Ok(text) = text {
            parked.texts.insert(path.clone(), text.clone());
        }
    }
}

fn elsewhere(
    state: &State,
    session: u64,
    branch: Absent,
    unreadable: bool,
    budget: &mut Budget,
    omitted: &mut usize,
) -> Option<BranchDiff> {
    let Absent {
        branch,
        commit,
        paths,
        mut texts,
    } = branch;
    let stream = &state.parked.iter().find(|p| p.branch == branch)?.stream;
    if commit.is_none() && !unreadable {
        return Some(BranchDiff {
            branch,
            deleted: true,
            files: Vec::new(),
        });
    }
    let mut files = Vec::new();
    for (path, file) in paths {
        if budget.files == 0 {
            *omitted += 1;
            continue;
        }
        let text = texts.remove(&path).unwrap_or(Err(Failure::Unverified));
        let result =
            text.and_then(|text| changes(stream, session, &path, text.as_deref(), &[], budget));
        let diff = match result {
            Ok((diff, _)) if diff.added_total + diff.removed_total == 0 => continue,
            Ok((diff, credited)) => FileDiff {
                status: Some(file.status.into()),
                others: others(state, stream, session, &path, credited),
                ..diff
            },
            Err(reason) => unread(path, reason),
        };
        budget.files -= 1;
        files.push(diff);
    }
    (!files.is_empty()).then_some(BranchDiff {
        branch,
        deleted: false,
        files,
    })
}

impl SessionImpactRegistry {
    fn group(&self, root: &Path) -> Result<(Arc<Group>, (u64, u64)), Failure> {
        let metadata = root.symlink_metadata().map_err(|_| Failure::Unverified)?;
        if !metadata.is_dir() {
            return Err(Failure::Path);
        }
        let identity = (metadata.dev(), metadata.ino());
        let groups = self.groups.lock().map_err(|_| Failure::Unverified)?;
        let found = groups.get(&(root.to_owned(), identity.0, identity.1));
        let group = found.and_then(Weak::upgrade).ok_or(Failure::Unverified)?;
        Ok((group, identity))
    }

    pub(crate) fn revision(&self, root: &Path) -> Option<u64> {
        let (group, _) = self.group(root).ok()?;
        let state = group.state.lock().ok()?;
        Some(state.revision)
    }

    pub(crate) fn authored(&self, root: &Path, path: &str) -> Option<Authored> {
        let (group, _) = self.group(root).ok()?;
        let target = Target { tree: 1, path };
        {
            let state = group.state.lock().ok()?;
            if state.stream.journal().editors(target).is_empty() {
                return None;
            }
        }
        let branch = checked_out_branch(root);
        let text = super::snapshot(root, path).ok()?;
        let (base, authors) = {
            let mut state = group.state.lock().ok()?;
            state.arrive(branch.clone());
            let absolute = root.join(path);
            if state.stream.present(absolute.to_str()?) != Some(text.is_some()) {
                return None;
            }
            let journal = state.stream.journal();
            let found = journal.authors(target, text.as_deref().unwrap_or_default());
            let (base, authors) = found.ok()??;
            (base.to_string(), authors)
        };
        Some(Authored {
            base,
            authors,
            branch,
        })
    }

    pub(crate) fn edited_paths(&self, trees: &[PathBuf]) -> BTreeSet<String> {
        let mut paths = BTreeSet::new();
        for root in trees {
            let Ok((group, _)) = self.group(root) else {
                continue;
            };
            let Ok(state) = group.state.lock() else {
                continue;
            };
            let parked = state.parked.iter().map(|parked| &parked.stream);
            for stream in parked.chain([&state.stream]) {
                paths.extend(stream.journal().edited_paths().map(str::to_owned));
            }
        }
        paths
    }

    pub(crate) fn owners(
        &self,
        trees: &[PathBuf],
        branch: &str,
        path: &str,
        text: Option<&str>,
    ) -> Owners {
        let mut owners = Owners::new();
        let target = Target { tree: 1, path };
        for root in trees {
            let Ok((group, _)) = self.group(root) else {
                continue;
            };
            let Ok(mut state) = group.state.lock() else {
                continue;
            };
            state.arrive(checked_out_branch(root));
            let here = state.branch.as_deref() == Some(branch);
            let parked = state.parked.iter().find(|parked| parked.branch == branch);
            let stream = if here {
                &state.stream
            } else if let Some(parked) = parked {
                &parked.stream
            } else {
                continue;
            };
            let merged = merged(&state, path);
            let mut sessions = stream.journal().editors(target);
            let others = state.parked.iter().map(|parked| parked.stream.journal());
            let joined = others.flat_map(|journal| journal.editors(target));
            sessions.extend(joined.filter(|_| !merged.is_empty()));
            for session in sessions {
                let Some(text) = text else {
                    let touched = touched(stream, session);
                    if touched
                        .get(path)
                        .is_some_and(|file| file.status == "deleted")
                    {
                        owners.entry(session).or_default();
                    }
                    continue;
                };
                let settled = stream.journal().settled(session, target, text, &merged);
                if let Ok(settled) = settled
                    && settled.added.len() + settled.removed.len() > 0
                {
                    owners.entry(session).or_default().extend(settled.added);
                }
            }
        }
        owners
    }

    pub(crate) fn diff(&self, session: u64, root: &Path) -> Result<SessionDiff, Failure> {
        let (group, identity) = self.group(root)?;
        let head = checked_out_branch(root);
        let (revision, mut paths, mut branches, mut joins, branches_omitted) = {
            let mut state = group.state.lock().map_err(|_| Failure::Unverified)?;
            let generation = *state.members.get(&session).ok_or(Failure::Identity)?;
            state.arrive(head.clone());
            if generation.is_some_and(|value| value != state.generation) {
                return Err(Failure::HistoryReset);
            }
            let paths = touched(&state.stream, session);
            let joins = joining(&state, session, &paths);
            (
                state.revision,
                paths,
                absent(&state, session),
                joins,
                state.forgotten,
            )
        };
        read_joined(root, &mut joins)?;
        {
            let mut state = group.state.lock().map_err(|_| Failure::Unverified)?;
            for join in joins {
                if let Some(parked) = state.parked.iter_mut().find(|p| p.branch == join.branch) {
                    parked.joined = join.joined;
                }
            }
            arrived(&state, session, &mut paths);
        }
        let mut report = SessionDiff {
            omitted: paths.len().saturating_sub(FILE_LIMIT),
            branches_omitted,
            ..Default::default()
        };
        let mut budget = Budget {
            files: FILE_LIMIT.saturating_sub(paths.len()),
            bytes: MAX_BYTES,
            lines: ROW_LIMIT,
        };
        for (path, file) in paths.into_iter().take(FILE_LIMIT) {
            let result = super::snapshot(root, &path).and_then(|text| {
                let state = group.state.lock().map_err(|_| Failure::Unverified)?;
                if state.revision != revision {
                    return Err(Failure::Unverified);
                }
                let entry = (path.as_str(), &file);
                current(&state, session, root, entry, text.as_deref(), &mut budget)
            });
            match result {
                Ok(file) => report.files.extend(file),
                Err(reason) => report.files.push(unread(path, reason)),
            }
        }
        let unreadable = read_commits(&group, root, &mut branches).is_err();
        let current = root.symlink_metadata().map_err(|_| Failure::Unverified)?;
        let mut state = group.state.lock().map_err(|_| Failure::Unverified)?;
        if (current.dev(), current.ino()) != identity
            || state.revision != revision
            || !state.members.contains_key(&session)
            || checked_out_branch(root) != head
        {
            return Err(Failure::Unverified);
        }
        for branch in branches {
            if let Some(parked) = state.parked.iter_mut().find(|p| p.branch == branch.branch) {
                remember(parked, &branch);
            }
            let omitted = &mut report.omitted;
            report.elsewhere.extend(elsewhere(
                &state,
                session,
                branch,
                unreadable,
                &mut budget,
                omitted,
            ));
        }
        if let Some(missed) = state.missed.get(&session) {
            report.missed = missed.edits.clone();
            report.missed_total = missed.total;
        }
        Ok(report)
    }
}
