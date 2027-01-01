pub use crate::edit_event::Failure;
use crate::edit_event::{Action, MAX_BYTES, MAX_EVENTS};
pub use crate::impact_patch::Edit;
use crate::impact_patch::{between, verify};
use flow_local::landed_commits::LandedFile;
use flow_local::workspace::{edit_skip_reason, is_config_path, secret_lines};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

const MAX_LINES: usize = 8192;
pub(crate) const MAX_RETAINED: usize = 16 * 1024 * 1024;
pub(crate) const OUTSIDE: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Operation {
    pub session: u64,
    pub turn: u64,
    pub item: u64,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Target<'a> {
    pub tree: u64,
    pub path: &'a str,
}

#[derive(Clone, Copy)]
pub struct Change<'a> {
    pub operation: Operation,
    pub target: Target<'a>,
    pub revision: u64,
    pub before: &'a str,
    pub after: &'a str,
}

#[derive(Clone)]
pub struct Entry {
    pub(crate) action: Action,
    pub operation: Operation,
    pub tree: u64,
    pub path: String,
    pub revision: u64,
    before: Arc<str>,
    after: Arc<str>,
    pub edits: Vec<Edit>,
}

#[derive(Clone)]
struct Track {
    base: Arc<str>,
    first: usize,
    latest: usize,
    lines: Vec<Line>,
    removed: Vec<Option<usize>>,
}

#[derive(Clone, Default)]
pub struct Journal {
    files: BTreeMap<(u64, String), Track>,
    history: Vec<Entry>,
    retained: usize,
    interrupted: BTreeSet<u64>,
    receipts: BTreeMap<(String, String, String), Operation>,
    landed: usize,
}

pub(crate) fn validate_target(target: Target<'_>) -> Result<(), Failure> {
    let path = target.path;
    if path.len() > 4096
        || path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| matches!(part, "" | "." | ".."))
        || edit_skip_reason(path).is_some()
    {
        return Err(Failure::Path);
    }
    Ok(())
}

pub(crate) fn safe_lines<'a>(path: &str, text: &'a str) -> Result<Vec<&'a str>, Failure> {
    if text.len() > MAX_BYTES {
        return Err(Failure::Limit);
    }
    if text.contains('\0') || text.contains('\r') || (!text.is_empty() && !text.ends_with('\n')) {
        return Err(Failure::Unsupported);
    }
    let lines: Vec<_> = text.lines().take(MAX_LINES + 1).collect();
    if lines.len() > MAX_LINES {
        return Err(Failure::Limit);
    }
    if secret_lines(&lines, is_config_path(path))
        .into_iter()
        .any(|v| v)
    {
        return Err(Failure::Sensitive);
    }
    Ok(lines)
}

pub type CodexReceipt<'a> = EditReceipt<'a>;

pub struct EditReceipt<'a> {
    pub thread: &'a str,
    pub turn: &'a str,
    pub item: &'a str,
    pub root: &'a Path,
}

impl Journal {
    pub fn record_codex(
        &mut self,
        receipt: CodexReceipt<'_>,
        change: Change<'_>,
        message: &[u8],
    ) -> Result<(), Failure> {
        self.record_codex_batch(receipt, &[change], message)
    }

    pub fn record_codex_batch(
        &mut self,
        receipt: CodexReceipt<'_>,
        changes: &[Change<'_>],
        message: &[u8],
    ) -> Result<(), Failure> {
        use crate::edit_event::{self, EditEvent, Phase};
        let raw = edit_event::parse(message)?;
        let Some(EditEvent::Files {
            thread,
            turn,
            item,
            phase: Phase::Finish,
            files,
        }) = edit_event::codex(&raw)?
        else {
            return Err(Failure::Incomplete);
        };
        if (thread, turn, item) != (receipt.thread, receipt.turn, receipt.item) {
            return Err(Failure::Identity);
        }
        self.record_batch(receipt, changes, &files, BTreeMap::new())
    }

    pub(crate) fn record_batch(
        &mut self,
        receipt: EditReceipt<'_>,
        changes: &[Change<'_>],
        files: &[crate::edit_event::FilePatch<'_>],
        mut lifecycle: BTreeMap<&str, (Action, Vec<Edit>)>,
    ) -> Result<(), Failure> {
        let first = changes.first().ok_or(Failure::Incomplete)?;
        if self.history.len() + changes.len() > MAX_EVENTS {
            return Err(Failure::Limit);
        }
        for id in [receipt.thread, receipt.turn, receipt.item] {
            if id.len() > 256 {
                return Err(Failure::Limit);
            }
            if !crate::edit_event::valid_id(id) {
                return Err(Failure::Identity);
            }
        }
        let id = (
            receipt.thread.to_owned(),
            receipt.turn.to_owned(),
            receipt.item.to_owned(),
        );
        if self.receipts.contains_key(&id) {
            return Err(Failure::Duplicate);
        }
        for ((thread, turn, _), op) in &self.receipts {
            if (op.session == first.operation.session) != (thread == receipt.thread)
                || (op.session == first.operation.session
                    && (op.turn == first.operation.turn) != (turn == receipt.turn))
                || *op == first.operation
            {
                return Err(Failure::Identity);
            }
        }
        if files.len() != changes.len() {
            return Err(Failure::Incomplete);
        }
        if !receipt.root.is_absolute()
            || receipt
                .root
                .components()
                .any(|part| part == std::path::Component::ParentDir)
        {
            return Err(Failure::Path);
        }
        let mut targets = BTreeMap::new();
        for change in changes {
            validate_target(change.target)?;
            if change.operation != first.operation || change.target.tree != first.target.tree {
                return Err(Failure::Identity);
            }
            if targets
                .insert(
                    receipt.root.join(change.target.path).into_os_string(),
                    *change,
                )
                .is_some()
            {
                return Err(Failure::Duplicate);
            }
        }
        let mut pending = Vec::new();
        let mut bytes = self.retained;
        for file in files {
            let change = targets
                .remove(std::ffi::OsStr::new(file.path))
                .ok_or(Failure::Path)?;
            let (entry, cost) = self.prepare(change, file.diff, lifecycle.remove(file.path))?;
            bytes += cost;
            if bytes > MAX_RETAINED {
                return Err(Failure::Limit);
            }
            pending.push((entry, cost));
        }
        let mut survivors = BTreeMap::new();
        for (entry, _) in &pending {
            if let Action::MoveFrom(dest) = &entry.action
                && let Some(track) = self.files.get(&(entry.tree, entry.path.clone()))
            {
                let mut owners = Vec::with_capacity(track.lines.len());
                let mut start = 0;
                for edit in &entry.edits {
                    owners.extend(
                        track.lines[start..edit.old.start]
                            .iter()
                            .map(|line| line.owner),
                    );
                    start = edit.old.end;
                }
                owners.extend(track.lines[start..].iter().map(|line| line.owner));
                survivors.insert(dest.clone(), owners);
            }
        }
        for (entry, _) in &pending {
            if let Some(owners) = survivors.get(&entry.path)
                && (!matches!(entry.action, Action::MoveTo(_))
                    || owners.len() + entry.edits.iter().map(|edit| edit.new.len()).sum::<usize>()
                        != entry.after.lines().count())
            {
                return Err(Failure::Patch);
            }
        }
        for (entry, cost) in pending {
            let owners = survivors.remove(&entry.path).unwrap_or_default();
            self.commit(entry, cost, owners)
        }
        self.receipts.insert(id, first.operation);
        Ok(())
    }

    pub fn record(&mut self, change: Change<'_>, patch: &str) -> Result<(), Failure> {
        let (entry, cost) = self.prepare(change, patch, None)?;
        self.commit(entry, cost, Vec::new());
        Ok(())
    }

    fn prepare(
        &self,
        change: Change<'_>,
        patch: &str,
        lifecycle: Option<(Action, Vec<Edit>)>,
    ) -> Result<(Entry, usize), Failure> {
        let Change {
            operation,
            target,
            revision,
            before,
            after,
        } = change;
        validate_target(target)?;
        if patch.len() > MAX_BYTES || self.history.len() >= MAX_EVENTS {
            return Err(Failure::Limit);
        }
        if self
            .history
            .iter()
            .any(|e| e.operation == operation && e.tree == target.tree && e.path == target.path)
        {
            return Err(Failure::Duplicate);
        }
        let key = (target.tree, target.path.to_owned());
        let track = self.files.get(&key);
        if self.interrupted.len() >= MAX_EVENTS || self.interrupted.contains(&target.tree) {
            return Err(Failure::Unverified);
        }
        let previous = track.map(|t| &self.history[t.latest]);
        if previous.map_or(Some(1), |e| e.revision.checked_add(1)) != Some(revision)
            || previous.is_some_and(|e| e.after.as_ref() != before)
        {
            return Err(Failure::Revision);
        }
        let old = safe_lines(target.path, before)?;
        let new = safe_lines(target.path, after)?;
        let (action, edits) = match lifecycle {
            Some((action, edits))
                if (old.is_empty() || new.is_empty())
                    && edits
                        .iter()
                        .all(|edit| edit.old.end <= old.len() && edit.new.end <= new.len()) =>
            {
                (action, edits)
            }
            None if before != after => (Action::Update, verify(&old, &new, patch)?),
            _ => return Err(Failure::Patch),
        };
        let cost = target.path.len()
            + action.peer_bytes()
            + before.len()
            + after.len()
            + edits.len() * size_of::<Edit>()
            + old.len() * size_of::<Option<usize>>()
            + new.len() * size_of::<Line>();
        if self.retained + cost > MAX_RETAINED {
            return Err(Failure::Limit);
        }
        Ok((
            Entry {
                action,
                operation,
                tree: target.tree,
                path: target.path.to_owned(),
                revision,
                before: previous.map_or_else(|| Arc::from(before), |e| e.after.clone()),
                after: Arc::from(after),
                edits,
            },
            cost,
        ))
    }

    fn commit(&mut self, entry: Entry, cost: usize, survivors: Vec<Option<usize>>) {
        let latest = self.history.len();
        let track = self
            .files
            .entry((entry.tree, entry.path.clone()))
            .or_insert_with(|| {
                let count = entry.before.lines().count();
                Track {
                    base: entry.before.clone(),
                    first: latest,
                    latest,
                    lines: (0..count).map(Line::original).collect(),
                    removed: vec![None; count],
                }
            });
        let new: Vec<_> = entry.after.lines().collect();
        match entry.action {
            Action::MoveFrom(_) => {
                for edit in &entry.edits {
                    for row in &track.lines[edit.old.clone()] {
                        if let Some(origin) = row.origin {
                            track.removed[origin] = Some(latest);
                        }
                    }
                }
                track.lines.clear();
                track.latest = latest;
            }
            Action::MoveTo(_) => {
                track.lines = vec![
                    Line {
                        origin: None,
                        owner: None
                    };
                    new.len()
                ];
                for edit in &entry.edits {
                    for row in &mut track.lines[edit.new.clone()] {
                        row.owner = Some(latest);
                    }
                }
                for (line, owner) in track
                    .lines
                    .iter_mut()
                    .filter(|line| line.owner.is_none())
                    .zip(survivors)
                {
                    line.owner = owner;
                }
                track.latest = latest;
            }
            _ => track.apply(latest, &entry.edits, &new),
        }
        self.history.push(entry);
        self.retained += cost;
    }

    pub(crate) fn absorb(
        &mut self,
        target: Target<'_>,
        item: u64,
        after: &str,
    ) -> Result<(), Failure> {
        let key = (target.tree, target.path.to_owned());
        let track = self.files.get(&key).ok_or(Failure::Unverified)?;
        if self.interrupted.contains(&target.tree) {
            return Err(Failure::Unverified);
        }
        if self.history.len() >= MAX_EVENTS {
            return Err(Failure::Limit);
        }
        let previous = &self.history[track.latest];
        let old: Vec<_> = previous.after.lines().collect();
        let new = safe_lines(target.path, after)?;
        let edits = between(&old, &new);
        let cost = target.path.len()
            + previous.after.len()
            + after.len()
            + edits.len() * size_of::<Edit>()
            + new.len() * size_of::<Line>();
        if self.retained + cost > MAX_RETAINED {
            return Err(Failure::Limit);
        }
        let entry = Entry {
            action: Action::Update,
            operation: Operation {
                session: OUTSIDE,
                turn: 0,
                item,
            },
            tree: target.tree,
            path: target.path.to_owned(),
            revision: previous.revision + 1,
            before: previous.after.clone(),
            after: Arc::from(after),
            edits,
        };
        self.commit(entry, cost, Vec::new());
        Ok(())
    }

    fn placed(&self, target: Target<'_>, current: &str) -> Result<Track, Failure> {
        validate_target(target)?;
        let track = self
            .files
            .get(&(target.tree, target.path.to_owned()))
            .ok_or(Failure::Unverified)?;
        if self.interrupted.len() >= MAX_EVENTS || self.interrupted.contains(&target.tree) {
            return Err(Failure::Unverified);
        }
        let mut placed = track.clone();
        let latest = &self.history[track.latest].after;
        if latest.as_ref() != current {
            let old: Vec<_> = latest.lines().collect();
            let new = safe_lines(target.path, current)?;
            placed.apply(self.history.len(), &between(&old, &new), &new);
        }
        Ok(placed)
    }

    fn author(&self, id: usize) -> u64 {
        self.history
            .get(id)
            .map_or(OUTSIDE, |entry| entry.operation.session)
    }

    pub(crate) fn settled(
        &self,
        session: u64,
        target: Target<'_>,
        current: &str,
        merged: &[Merged<'_>],
    ) -> Result<Settled, Failure> {
        let now = self.placed(target, current)?;
        let authors = |ids: &mut dyn Iterator<Item = Option<usize>>| {
            ids.map(|id| id.map(|id| self.author(id)))
                .collect::<Vec<_>>()
        };
        let mut added = authors(&mut now.lines.iter().map(|line| line.owner));
        let mut removed = authors(&mut now.removed.iter().copied());
        let mut credited = BTreeSet::new();
        for source in merged {
            let Ok(there) = source.journal.placed(target, source.text) else {
                continue;
            };
            let lines = there.lines.iter().enumerate();
            let owners =
                lines.map(|(index, line)| line.owner.filter(|_| source.brought_line(index)));
            let owners: Vec<_> = owners.collect();
            let removals = there.removed.iter().zip(there.base.lines());
            let removals =
                removals.map(|(owner, line)| owner.filter(|_| source.brought_removal(line)));
            let removals: Vec<_> = removals.collect();
            for (rows, owners, before, after) in [
                (&mut added, &owners, source.text, current),
                (&mut removed, &removals, &*there.base, &*now.base),
            ] {
                for (from, to) in kept_lines(before, after) {
                    let author = owners[from].map(|id| source.journal.author(id));
                    if rows[to] == Some(OUTSIDE)
                        && let Some(author) = author.filter(|author| *author != OUTSIDE)
                    {
                        rows[to] = Some(author);
                        credited.insert(author);
                    }
                }
            }
        }
        let rows = |authors: &[Option<u64>], wanted: u64| {
            let rows = authors.iter().enumerate();
            rows.filter(|(_, author)| **author == Some(wanted))
                .map(|(index, _)| index + 1)
                .collect::<Vec<_>>()
        };
        Ok(Settled {
            base: now.base.clone(),
            added: rows(&added, session),
            removed: rows(&removed, session),
            outside: rows(&added, OUTSIDE).len() + rows(&removed, OUTSIDE).len(),
            credited,
        })
    }

    pub(crate) fn tracks(&self, target: Target<'_>) -> bool {
        self.files
            .contains_key(&(target.tree, target.path.to_owned()))
    }

    pub(crate) fn edited_paths(&self) -> impl Iterator<Item = &str> {
        self.live()
            .filter(|(_, entry)| entry.operation.session != OUTSIDE)
            .map(|(_, entry)| entry.path.as_str())
    }

    pub(crate) fn editors(&self, target: Target<'_>) -> BTreeSet<u64> {
        self.live()
            .map(|(_, entry)| entry)
            .filter(|entry| entry.tree == target.tree && entry.path == target.path)
            .map(|entry| entry.operation.session)
            .filter(|session| *session != OUTSIDE)
            .collect()
    }

    pub(crate) fn authors(
        &self,
        target: Target<'_>,
        current: &str,
    ) -> Result<Option<BaseAuthors>, Failure> {
        let mut authors = BTreeSet::new();
        let mut base = None;
        for session in self.editors(target) {
            let settled = self.settled(session, target, current, &[])?;
            if settled.outside > 0 {
                return Ok(None);
            }
            if settled.added.len() + settled.removed.len() > 0 {
                authors.insert(session);
            }
            base = Some(settled.base);
        }
        if authors.is_empty() {
            return Ok(None);
        }
        let entries = self.live().map(|(_, entry)| entry);
        let same = entries.filter(|e| e.tree == target.tree && e.path == target.path);
        authors.extend(
            same.filter(|entry| entry.action != Action::Update)
                .map(|entry| entry.operation.session),
        );
        Ok(base.map(|base| (base, authors)))
    }

    fn live(&self) -> impl Iterator<Item = (usize, &Entry)> {
        self.history.iter().enumerate().filter(|(index, entry)| {
            self.files
                .get(&(entry.tree, entry.path.clone()))
                .is_some_and(|track| track.first <= *index)
        })
    }

    pub(crate) fn touched(&self, session: u64) -> impl Iterator<Item = (&Entry, bool)> {
        self.live()
            .filter(move |(_, entry)| entry.operation.session == session)
            .map(|(index, entry)| (entry, index >= self.landed))
    }

    pub(crate) fn land(&mut self) {
        self.landed = self.history.len();
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.history.is_empty()
    }

    pub(crate) fn drop_unowned(&mut self, target: Target<'_>) -> bool {
        let key = (target.tree, target.path.to_owned());
        let owned = self.files.get(&key).is_some_and(|track| {
            let lines = track.lines.iter().filter_map(|line| line.owner);
            lines
                .chain(track.removed.iter().copied().flatten())
                .any(|id| self.history[id].operation.session != OUTSIDE)
        });
        !owned && self.files.remove(&key).is_some()
    }

    pub fn history(&self, scope: Scope<'_>) -> impl Iterator<Item = &Entry> {
        self.history
            .iter()
            .filter(move |entry| scope.includes(entry.operation, entry.tree))
    }

    pub fn interrupt(&mut self, tree: u64) {
        if self.interrupted.len() < MAX_EVENTS {
            self.interrupted.insert(tree);
        }
    }

    fn checked(&self, target: Target<'_>, current: &str) -> Result<&Track, Failure> {
        validate_target(target)?;
        let track = self
            .files
            .get(&(target.tree, target.path.to_owned()))
            .ok_or(Failure::Unverified)?;
        if self.interrupted.len() >= MAX_EVENTS
            || self.interrupted.contains(&target.tree)
            || self.history[track.latest].after.as_ref() != current
        {
            return Err(Failure::Unverified);
        }
        Ok(track)
    }

    pub(crate) fn move_destinations(&self) -> BTreeMap<&str, bool> {
        self.live()
            .filter(|(_, entry)| matches!(entry.action, Action::MoveTo(_)))
            .map(|(index, entry)| (entry.path.as_str(), index >= self.landed))
            .collect()
    }

    pub(crate) fn owns_lines(&self, session: u64, target: Target<'_>) -> bool {
        self.files
            .get(&(target.tree, target.path.to_owned()))
            .is_some_and(|track| {
                track
                    .lines
                    .iter()
                    .filter_map(|line| line.owner)
                    .any(|id| self.history[id].operation.session == session)
            })
    }

    pub fn owner(
        &self,
        target: Target<'_>,
        line: usize,
        current: &str,
    ) -> Result<Option<Operation>, Failure> {
        let track = self.checked(target, current)?;
        let row = track
            .lines
            .get(line.checked_sub(1).ok_or(Failure::Unverified)?)
            .ok_or(Failure::Unverified)?;
        Ok(row.owner.map(|id| self.history[id].operation))
    }

    pub fn current(
        &self,
        scope: Scope<'_>,
        target: Target<'_>,
        current: &str,
    ) -> Result<Impact, Failure> {
        let track = self.checked(target, current)?;
        let collect = |index: usize, id: Option<usize>| {
            let operation = self.history[id?].operation;
            scope
                .includes(operation, target.tree)
                .then_some((index + 1, operation))
        };
        Ok(Impact {
            added: track
                .lines
                .iter()
                .enumerate()
                .filter_map(|(i, line)| collect(i, line.owner))
                .collect(),
            removed: track
                .removed
                .iter()
                .enumerate()
                .filter_map(|(i, id)| collect(i, *id))
                .collect(),
        })
    }
}

pub(crate) struct Settled {
    pub base: Arc<str>,
    pub added: Vec<usize>,
    pub removed: Vec<usize>,
    pub outside: usize,
    pub credited: BTreeSet<u64>,
}

type BaseAuthors = (Arc<str>, BTreeSet<u64>);

pub(crate) struct Merged<'a> {
    pub journal: &'a Journal,
    pub text: &'a str,
    pub only: Option<&'a LandedFile>,
}

impl Merged<'_> {
    fn brought_line(&self, index: usize) -> bool {
        self.only
            .is_none_or(|file| file.added.contains(&(index + 1)))
    }

    fn brought_removal(&self, line: &str) -> bool {
        self.only.is_none_or(|file| file.removed.contains(line))
    }
}

fn kept_lines(before: &str, after: &str) -> Vec<(usize, usize)> {
    let [old, new] = [before, after].map(|text| text.lines().collect::<Vec<_>>());
    let mut kept = Vec::with_capacity(old.len().min(new.len()));
    let (mut from, mut to) = (0, 0);
    for edit in between(&old, &new) {
        kept.extend((from..edit.old.start).zip(to..edit.new.start));
        (from, to) = (edit.old.end, edit.new.end);
    }
    kept.extend((from..old.len()).zip(to..new.len()));
    kept
}

#[derive(Clone, Copy)]
pub enum Scope<'a> {
    Session(u64),
    Turn { session: u64, turn: u64 },
    Task(&'a [u64]),
    Worktree(u64),
}

impl Scope<'_> {
    fn includes(self, op: Operation, tree: u64) -> bool {
        match self {
            Self::Session(id) => op.session == id,
            Self::Turn { session, turn } => op.session == session && op.turn == turn,
            Self::Task(members) => members.contains(&op.session),
            Self::Worktree(id) => id == tree,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Default)]
pub struct Impact {
    pub added: Vec<(usize, Operation)>,
    pub removed: Vec<(usize, Operation)>,
}

impl Entry {
    pub fn changes(&self) -> impl Iterator<Item = (Vec<&str>, Vec<&str>)> {
        let before: Vec<_> = self.before.lines().collect();
        let after: Vec<_> = self.after.lines().collect();
        self.edits.iter().map(move |edit| {
            (
                before[edit.old.clone()].to_vec(),
                after[edit.new.clone()].to_vec(),
            )
        })
    }
}

#[derive(Clone, Copy)]
struct Line {
    origin: Option<usize>,
    owner: Option<usize>,
}
impl Line {
    fn original(index: usize) -> Self {
        Self {
            origin: Some(index),
            owner: None,
        }
    }
}

impl Track {
    fn apply(&mut self, latest: usize, edits: &[Edit], new: &[&str]) {
        let baseline = self.base.clone();
        let base: Vec<_> = baseline.lines().collect();
        let mut lines = Vec::with_capacity(new.len());
        let mut start = 0;
        for edit in edits {
            lines.extend_from_slice(&self.lines[start..edit.old.start]);
            let old = &self.lines[edit.old.clone()];
            for row in old {
                if let Some(origin) = row.origin {
                    self.removed[origin] = Some(latest)
                }
            }
            let prefix = old
                .first()
                .and_then(|line| line.origin)
                .map_or(0, |origin| {
                    let excess = edit.new.len().saturating_sub(old.len());
                    if excess > 0
                        && origin >= excess
                        && self.removed[origin - excess..origin]
                            .iter()
                            .all(Option::is_some)
                        && base[origin - excess..origin]
                            == new[edit.new.start..edit.new.start + excess]
                    {
                        excess
                    } else {
                        0
                    }
                });
            let extra = edit.new.len().saturating_sub(old.len());
            let restored_tail = if extra > prefix {
                old.iter()
                    .rev()
                    .zip(new[edit.new.clone()].iter().rev())
                    .take_while(|(line, text)| line.origin.is_some_and(|i| base[i] == **text))
                    .count()
            } else {
                0
            };
            let split = old.len() - restored_tail;
            for offset in 0..edit.new.len() {
                let source = if offset >= edit.new.len() - restored_tail {
                    Some(offset - extra)
                } else {
                    offset.checked_sub(prefix).filter(|n| *n < split)
                };
                lines.push(Line {
                    origin: source.and_then(|n| old[n].origin),
                    owner: Some(latest),
                });
            }
            start = edit.old.end;
        }
        lines.extend_from_slice(&self.lines[start..]);
        self.lines = lines;
        self.latest = latest;
        self.restore(&base, new);
    }

    fn restore(&mut self, base: &[&str], new: &[&str]) {
        if base == new {
            self.lines = (0..new.len()).map(Line::original).collect();
            self.removed.fill(None);
            return;
        }
        let (mut a, mut b) = (0, 0);
        for i in 0..=new.len() {
            let end = if i == new.len() {
                base.len()
            } else if let Some(origin) = self.lines[i].origin {
                if base[origin] == new[i] {
                    self.lines[i].owner = None;
                    self.removed[origin] = None;
                }
                origin
            } else {
                continue;
            };
            let (mut left, mut right) = (end, i);
            while a < left && b < right && base[a] == new[b] {
                self.lines[b] = Line::original(a);
                self.removed[a] = None;
                a += 1;
                b += 1;
            }
            while a < left && b < right && base[left - 1] == new[right - 1] {
                left -= 1;
                right -= 1;
                self.lines[right] = Line::original(left);
                self.removed[left] = None;
            }
            a = end + 1;
            b = i + 1;
        }
    }
}
