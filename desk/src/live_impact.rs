use crate::edit_event::{self, Action, Actions, valid_id};
pub use crate::edit_event::{EditEvent, FilePatch, Phase};
use crate::edit_event::{MAX_BYTES, MAX_EVENTS};
use crate::impact::{
    Change, Edit, EditReceipt, Failure, Journal, MAX_RETAINED, Operation, Target, safe_lines,
    validate_target,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

mod tool;
pub use tool::{TextChange, ToolEdit};

#[derive(Clone, PartialEq)]
struct Pending {
    patches: BTreeMap<String, (Action, String)>,
    input: Option<TextChange>,
}

struct Item<'a> {
    thread: &'a str,
    turn: &'a str,
    id: &'a str,
    tree: u64,
    work: Pending,
}

type Snapshots<'a> = BTreeMap<&'a str, String>;

#[derive(Clone)]
struct File {
    present: bool,
    tree: u64,
    path: String,
    version: u64,
    text: String,
}

#[derive(Clone)]
struct Session {
    id: u64,
    allowed: BTreeSet<String>,
    active: Option<String>,
    turns: BTreeSet<String>,
    pending: BTreeMap<String, Pending>,
}

#[derive(Clone, Default)]
pub struct LiveImpact {
    journal: Journal,
    files: BTreeMap<String, File>,
    roots: BTreeMap<u64, PathBuf>,
    sessions: BTreeMap<String, Session>,
    interrupted: bool,
    pending_bytes: usize,
    turn_count: usize,
    item_count: u64,
    retained: usize,
    registrations: usize,
    stale: BTreeSet<String>,
}

impl Pending {
    fn bytes(&self) -> usize {
        self.input.as_ref().map_or(0, TextChange::bytes)
            + self
                .patches
                .iter()
                .map(|(path, (action, diff))| path.len() + action.peer_bytes() + diff.len())
                .sum::<usize>()
    }
}

impl LiveImpact {
    pub(crate) fn land(&mut self) {
        self.journal.land();
        self.stale = self.files.keys().cloned().collect();
    }

    pub(crate) fn adopt(&mut self, left: &Self) {
        for session in self.sessions.values_mut() {
            session.allowed.clear();
            session.pending.clear();
            session.active = None;
        }
        for (tree, root) in &left.roots {
            self.roots.entry(*tree).or_insert_with(|| root.clone());
        }
        for (key, file) in &left.files {
            if !self.files.contains_key(key) {
                self.retained += file.text.len();
                self.files.insert(
                    key.clone(),
                    File {
                        version: 0,
                        ..file.clone()
                    },
                );
            }
        }
        for (thread, current) in &left.sessions {
            let mut session = current.clone();
            session.pending.retain(|_, pending| {
                pending.patches.keys().all(|key| {
                    let (here, there) = (&self.files[key], &left.files[key]);
                    here.present == there.present && here.text == there.text
                })
            });
            if let Some(known) = self.sessions.get(thread) {
                session.turns.extend(known.turns.iter().cloned());
            }
            self.sessions.insert(thread.clone(), session);
        }
        let sessions = self.sessions.values();
        self.pending_bytes = sessions
            .clone()
            .flat_map(|session| session.pending.values())
            .map(Pending::bytes)
            .sum();
        self.turn_count = sessions.clone().map(|session| session.turns.len()).sum();
        self.registrations = sessions.map(|session| session.allowed.len()).sum();
    }

    pub(crate) fn is_stale(&self, key: &str) -> bool {
        self.stale.contains(key)
    }

    pub(crate) fn refresh(&mut self, key: &str, text: Option<&str>) -> Result<(), Failure> {
        self.absorb(key, text)?;
        if self.stale.remove(key)
            && let Some(file) = self.files.get_mut(key)
            && self.journal.drop_unowned(Target {
                tree: file.tree,
                path: &file.path,
            })
        {
            file.version = 0;
        }
        Ok(())
    }

    pub(crate) fn active(&self, thread: &str) -> Option<&str> {
        self.sessions.get(thread)?.active.as_deref()
    }

    pub(crate) fn abandon_tool(&mut self, thread: &str, item: &str) -> Result<(), Failure> {
        let session = self.sessions.get_mut(thread).ok_or(Failure::Identity)?;
        let pending = session.pending.remove(item).ok_or(Failure::Incomplete)?;
        self.pending_bytes -= pending.bytes();
        if session.pending.is_empty() {
            session.active = None;
        }
        Ok(())
    }

    pub(crate) fn absorb(&mut self, key: &str, text: Option<&str>) -> Result<(), Failure> {
        if self.interrupted || self.writing(key) {
            return Err(Failure::Unverified);
        }
        let file = self.files.get_mut(key).ok_or(Failure::Path)?;
        if file.present.then_some(file.text.as_str()) == text {
            return Ok(());
        }
        let after = text.unwrap_or_default();
        safe_lines(&file.path, after)?;
        let cost = self.retained - file.text.len() + after.len();
        if cost > MAX_RETAINED {
            return Err(Failure::Limit);
        }
        if file.version > 0 {
            let target = Target {
                tree: file.tree,
                path: &file.path,
            };
            self.journal.absorb(target, self.item_count + 1, after)?;
            self.item_count += 1;
            file.version += 1;
        }
        file.present = text.is_some();
        file.text = after.to_owned();
        self.retained = cost;
        Ok(())
    }

    pub(crate) fn pending(&self, thread: &str) -> bool {
        self.sessions
            .get(thread)
            .is_some_and(|s| !s.pending.is_empty())
    }

    pub(crate) fn registered_paths(&self, session: u64) -> impl Iterator<Item = &str> {
        self.sessions
            .values()
            .find(|state| state.id == session)
            .into_iter()
            .flat_map(|state| &state.allowed)
            .filter_map(|key| self.files.get(key))
            .map(|file| file.path.as_str())
    }

    pub(crate) fn follow(&mut self, thread: &str, root: &Path, path: &str) -> Result<(), Failure> {
        let key = root
            .join(path)
            .into_os_string()
            .into_string()
            .map_err(|_| Failure::Path)?;
        let file = self.files.get(&key).ok_or(Failure::Path)?;
        if !file.present || file.path != path || self.writing(&key) {
            return Err(Failure::Unverified);
        }
        let state = self.sessions.get_mut(thread).ok_or(Failure::Identity)?;
        if self.registrations >= MAX_EVENTS {
            return Err(Failure::Limit);
        }
        if state.allowed.insert(key) {
            self.registrations += 1;
        }
        Ok(())
    }

    pub(crate) fn writing(&self, path: &str) -> bool {
        self.sessions
            .values()
            .any(|s| s.pending.values().any(|set| set.patches.contains_key(path)))
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    pub(crate) fn matches_snapshot(&self, key: &str, text: Option<&str>) -> bool {
        self.files
            .get(key)
            .is_some_and(|file| file.present.then_some(file.text.as_str()) == text)
    }

    pub(crate) fn expected(&self, thread: &str, item: &str, key: &str) -> Result<String, Failure> {
        let file = self.files.get(key).ok_or(Failure::Path)?;
        self.sessions
            .get(thread)
            .and_then(|session| session.pending.get(item))
            .and_then(|pending| pending.input.as_ref())
            .ok_or(Failure::Incomplete)?
            .apply(file.present.then_some(file.text.as_str()))
    }

    pub(crate) fn present(&self, path: &str) -> Option<bool> {
        self.files.get(path).map(|file| file.present)
    }

    pub fn bind_snapshot(
        &mut self,
        session: u64,
        thread: &str,
        tree: u64,
        root: &Path,
        path: &str,
        text: Option<&str>,
    ) -> Result<(), Failure> {
        let key = root.join(path);
        let key = key.to_str().ok_or(Failure::Path)?;
        if self.present(key).is_some_and(|p| p != text.is_some()) {
            return Err(Failure::Revision);
        }
        self.bind(
            session,
            thread,
            tree,
            root,
            &[(path, text.unwrap_or_default())],
        )?;
        self.files.get_mut(key).ok_or(Failure::Path)?.present = text.is_some();
        Ok(())
    }

    pub fn bind(
        &mut self,
        session: u64,
        thread: &str,
        tree: u64,
        root: &Path,
        files: &[(&str, &str)],
    ) -> Result<(), Failure> {
        if !valid_id(thread)
            || self
                .sessions
                .iter()
                .any(|(key, s)| (s.id == session) != (key == thread))
        {
            return Err(Failure::Identity);
        }
        if self.interrupted {
            return Err(Failure::Unverified);
        }
        if !root.is_absolute()
            || root.as_os_str().len() > 4096
            || root.components().any(|c| c == Component::ParentDir)
            || self
                .roots
                .iter()
                .any(|(id, path)| (*id == tree) != (path == root))
        {
            return Err(Failure::Path);
        }
        if files.is_empty() || files.len() + self.registrations > MAX_EVENTS {
            return Err(Failure::Limit);
        }
        let mut keys = BTreeSet::new();
        let mut cost = self.retained;
        for &(path, text) in files {
            validate_target(Target { tree, path })?;
            let key = root
                .join(path)
                .into_os_string()
                .into_string()
                .map_err(|_| Failure::Path)?;
            if self
                .sessions
                .get(thread)
                .is_some_and(|s| s.allowed.contains(&key))
                || !keys.insert(key.clone())
            {
                return Err(Failure::Duplicate);
            }
            if let Some(file) = self.files.get(&key) {
                if file.tree != tree || file.path != path || file.text != text {
                    return Err(Failure::Revision);
                }
            } else {
                safe_lines(path, text)?;
                cost += text.len();
                if cost > MAX_RETAINED {
                    return Err(Failure::Limit);
                }
            }
        }
        self.retained = cost;
        self.registrations += files.len();
        let state = self
            .sessions
            .entry(thread.to_owned())
            .or_insert_with(|| Session {
                id: session,
                allowed: BTreeSet::new(),
                active: None,
                turns: BTreeSet::new(),
                pending: BTreeMap::new(),
            });
        state.allowed.extend(keys);
        self.roots.insert(tree, root.to_owned());
        for &(path, text) in files {
            self.files
                .entry(root.join(path).to_string_lossy().into_owned())
                .or_insert_with(|| File {
                    present: true,
                    tree,
                    path: path.to_owned(),
                    version: 0,
                    text: text.to_owned(),
                });
        }
        Ok(())
    }

    pub fn interrupt(&mut self) {
        self.interrupted = true;
        for &tree in self.roots.keys() {
            self.journal.interrupt(tree);
        }
    }

    pub fn receive(
        &mut self,
        frame: &[u8],
        read: impl FnMut(u64, &str) -> Result<String, Failure>,
    ) -> Result<usize, Failure> {
        self.guarded(|stream| stream.decode(&edit_event::parse(frame)?, read))
    }

    pub(crate) fn receive_value(
        &mut self,
        raw: &serde_json::Value,
        read: impl FnMut(u64, &str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        self.guarded(|stream| {
            if serde_json::to_vec(raw).map_err(|_| Failure::Patch)?.len() > MAX_BYTES {
                return Err(Failure::Limit);
            }
            let mut actions = Actions::new();
            match edit_event::decode(raw, Some(&mut actions))? {
                Some(event) => stream.handle(event, actions, None, read),
                None => Ok(0),
            }
        })
    }

    fn decode(
        &mut self,
        raw: &serde_json::Value,
        mut read: impl FnMut(u64, &str) -> Result<String, Failure>,
    ) -> Result<usize, Failure> {
        match edit_event::codex(raw)? {
            Some(event) => self.handle(event, Actions::new(), None, |tree, path| {
                read(tree, path).map(Some)
            }),
            None => Ok(0),
        }
    }

    pub fn receive_event(
        &mut self,
        event: EditEvent<'_>,
        mut read: impl FnMut(u64, &str) -> Result<String, Failure>,
    ) -> Result<usize, Failure> {
        self.guarded(|stream| {
            stream.handle(event, Actions::new(), None, |tree, path| {
                read(tree, path).map(Some)
            })
        })
    }

    fn guarded(
        &mut self,
        apply: impl FnOnce(&mut Self) -> Result<usize, Failure>,
    ) -> Result<usize, Failure> {
        if self.interrupted {
            return Err(Failure::Unverified);
        }
        let result = apply(self);
        if result.is_err() {
            self.interrupt();
        }
        result
    }

    fn handle(
        &mut self,
        event: EditEvent<'_>,
        actions: Actions,
        input: Option<TextChange>,
        read: impl FnMut(u64, &str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        let (thread, turn, phase) = match &event {
            EditEvent::Turn {
                thread,
                turn,
                phase,
            }
            | EditEvent::Files {
                thread,
                turn,
                phase,
                ..
            } => (*thread, *turn, *phase),
        };
        if !valid_id(thread) || !valid_id(turn) {
            return Err(Failure::Identity);
        }
        let EditEvent::Files { item, files, .. } = event else {
            return self.turn(thread, turn, phase).map(|()| 0);
        };
        let item = self.item((thread, turn, item), &files, actions, input)?;
        match phase {
            Phase::Start => self.begin(item).map(|()| 0),
            Phase::Finish => self.finish(item, &files, read),
        }
    }

    fn turn(&mut self, thread: &str, turn: &str, phase: Phase) -> Result<(), Failure> {
        let state = self.sessions.get_mut(thread).ok_or(Failure::Identity)?;
        if !state.pending.is_empty() {
            return Err(Failure::Incomplete);
        }
        if phase == Phase::Finish {
            if state.active.as_deref() != Some(turn) {
                return Err(Failure::Identity);
            }
            state.active = None;
            return Ok(());
        }
        if state.active.is_some() || state.turns.contains(turn) {
            return Err(Failure::Duplicate);
        }
        if self.turn_count >= MAX_EVENTS {
            return Err(Failure::Limit);
        }
        self.turn_count += 1;
        state.turns.insert(turn.to_owned());
        state.active = Some(turn.to_owned());
        Ok(())
    }

    fn item<'a>(
        &self,
        (thread, turn, id): (&'a str, &'a str, &'a str),
        files: &[FilePatch<'_>],
        mut actions: Actions,
        input: Option<TextChange>,
    ) -> Result<Item<'a>, Failure> {
        let state = self.sessions.get(thread).ok_or(Failure::Identity)?;
        if state.active.as_deref() != Some(turn) || !valid_id(id) {
            return Err(Failure::Identity);
        }
        if files.len() > MAX_EVENTS {
            return Err(Failure::Limit);
        }
        let mut patches = BTreeMap::new();
        let mut budget = MAX_BYTES - thread.len() - turn.len() - id.len();
        for &FilePatch { path, diff } in files {
            budget = budget
                .checked_sub(path.len())
                .and_then(|n| n.checked_sub(diff.len()))
                .ok_or(Failure::Limit)?;
            if !state.allowed.contains(path) {
                return Err(Failure::Path);
            }
            let action = actions.remove(path).unwrap_or(Action::Update);
            if self.files[path].present != action.before() {
                return Err(Failure::Revision);
            }
            if patches
                .insert(path.to_owned(), (action, diff.to_owned()))
                .is_some()
            {
                return Err(Failure::Duplicate);
            }
        }
        let first = patches.keys().next().ok_or(Failure::Incomplete)?;
        let tree = self.files[first].tree;
        if patches.keys().any(|path| self.files[path].tree != tree) {
            return Err(Failure::Identity);
        }
        Ok(Item {
            thread,
            turn,
            id,
            tree,
            work: Pending { patches, input },
        })
    }

    fn begin(&mut self, item: Item<'_>) -> Result<(), Failure> {
        let state = self.sessions.get(item.thread).ok_or(Failure::Identity)?;
        if state.pending.contains_key(item.id) {
            return Err(Failure::Incomplete);
        }
        let mut running = self.sessions.values().flat_map(|s| s.pending.values());
        if running.any(|set| {
            set.patches
                .keys()
                .any(|path| item.work.patches.contains_key(path))
        }) {
            return Err(Failure::Unverified);
        }
        let bytes = item.work.bytes();
        if self.pending_bytes + bytes > MAX_RETAINED {
            return Err(Failure::Limit);
        }
        self.pending_bytes += bytes;
        self.sessions
            .get_mut(item.thread)
            .ok_or(Failure::Identity)?
            .pending
            .insert(item.id.to_owned(), item.work);
        Ok(())
    }

    fn finish(
        &mut self,
        item: Item<'_>,
        files: &[FilePatch<'_>],
        read: impl FnMut(u64, &str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        let state = self
            .sessions
            .get_mut(item.thread)
            .ok_or(Failure::Identity)?;
        let pending = state.pending.remove(item.id).ok_or(Failure::Incomplete)?;
        if pending != item.work {
            return Err(Failure::Incomplete);
        }
        self.pending_bytes -= pending.bytes();
        let operation = Operation {
            session: state.id,
            turn: state.turns.len() as u64,
            item: self.item_count + 1,
        };
        let patches = &item.work.patches;
        let (snapshots, retained) = self.snapshots(&item, read)?;
        let lifecycle = self.lifecycle(patches, &snapshots)?;
        let batch: Vec<_> = snapshots
            .iter()
            .map(|(&path, after)| {
                let file = &self.files[path];
                Change {
                    operation,
                    target: Target {
                        tree: item.tree,
                        path: &file.path,
                    },
                    revision: file.version + 1,
                    before: &file.text,
                    after,
                }
            })
            .collect();
        let receipt = EditReceipt {
            thread: item.thread,
            turn: item.turn,
            item: item.id,
            root: &self.roots[&item.tree],
        };
        self.journal
            .record_batch(receipt, &batch, files, lifecycle)?;
        self.item_count += 1;
        self.retained = retained;
        for (path, text) in snapshots {
            if let Some(file) = self.files.get_mut(path) {
                file.present = patches[path].0.after();
                file.text = text;
                file.version += 1
            }
        }
        Ok(patches.len())
    }

    fn snapshots<'a>(
        &self,
        item: &'a Item<'_>,
        mut read: impl FnMut(u64, &str) -> Result<Option<String>, Failure>,
    ) -> Result<(Snapshots<'a>, usize), Failure> {
        let patches = &item.work.patches;
        let replaced: usize = patches.keys().map(|path| self.files[path].text.len()).sum();
        let mut retained = self.retained - replaced;
        let mut snapshots = Snapshots::new();
        for (path, (action, _)) in patches {
            let snapshot = read(item.tree, &self.files[path].path)?;
            if snapshot.is_some() != action.after() {
                return Err(Failure::Revision);
            }
            let text = snapshot.unwrap_or_default();
            if text.len() > MAX_BYTES || text.len() + retained > MAX_RETAINED {
                return Err(Failure::Limit);
            }
            retained += text.len();
            snapshots.insert(path, text);
        }
        Ok((snapshots, retained))
    }

    fn lifecycle<'a>(
        &self,
        patches: &'a BTreeMap<String, (Action, String)>,
        snapshots: &Snapshots<'_>,
    ) -> Result<BTreeMap<&'a str, (Action, Vec<Edit>)>, Failure> {
        let mut lifecycle = BTreeMap::new();
        for (path, (action, diff)) in patches {
            let file = &self.files[path];
            let after = &snapshots[path.as_str()];
            match action {
                Action::Create if after != diff => return Err(Failure::Patch),
                Action::Delete if file.text != *diff => return Err(Failure::Patch),
                Action::Create | Action::Delete => {
                    let whole = Edit {
                        old: 0..file.text.lines().count(),
                        new: 0..after.lines().count(),
                    };
                    lifecycle.insert(path.as_str(), (action.clone(), vec![whole]));
                }
                Action::MoveFrom(dest) => {
                    let moved = snapshots.get(dest.as_str()).ok_or(Failure::Incomplete)?;
                    let target = &self.files[dest].path;
                    let (from, to) = moved_lines(file, (dest, target, moved), diff)?;
                    lifecycle.insert(path.as_str(), (Action::MoveFrom(target.clone()), from));
                    lifecycle.insert(dest.as_str(), (Action::MoveTo(file.path.clone()), to));
                }
                _ => {}
            }
        }
        Ok(lifecycle)
    }
}

fn moved_lines(
    file: &File,
    (dest, target, moved): (&str, &str, &str),
    diff: &str,
) -> Result<(Vec<Edit>, Vec<Edit>), Failure> {
    let patch = diff
        .strip_suffix(&format!("\n\nMoved to: {dest}"))
        .ok_or(Failure::Patch)?;
    let old = safe_lines(&file.path, &file.text)?;
    let new = safe_lines(target, moved)?;
    if patch.is_empty() && moved == file.text {
        return Ok(Default::default());
    }
    let edits = crate::impact_patch::verify(&old, &new, patch)?;
    let removed = edits.iter().filter(|edit| !edit.old.is_empty());
    let added = edits.iter().filter(|edit| !edit.new.is_empty());
    Ok((
        removed
            .map(|edit| Edit {
                old: edit.old.clone(),
                new: 0..0,
            })
            .collect(),
        added
            .map(|edit| Edit {
                old: 0..0,
                new: edit.new.clone(),
            })
            .collect(),
    ))
}
