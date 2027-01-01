use crate::impact::{Failure, MAX_RETAINED, Scope, Target};
use crate::live_impact::LiveImpact;
use flow_local::git::checked_out_branch;
use flow_local::landed_commits::LandedFile;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

mod baseline;
mod channel;
mod claude;
mod diff;
mod service;
pub(crate) use channel::{IMPACT_SERVER_VARIABLE, Listener};
pub(crate) use claude::forward_claude;
pub use diff::{MissedEdit, SessionDiff};
pub(crate) use service::{EditSource, ImpactService, Owners, SessionImpacts};
#[cfg(test)]
mod tests;

const MAX_MISSED: usize = 16;
const MAX_PARKED: usize = 16;

#[derive(Default)]
pub(crate) struct SessionImpactRegistry {
    groups: Mutex<BTreeMap<(PathBuf, u64, u64), Weak<Group>>>,
}

struct Group {
    directory: File,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    members: BTreeMap<u64, Option<u64>>,
    seated: BTreeSet<u64>,
    missed: BTreeMap<u64, Missed>,
    revision: u64,
    stream: LiveImpact,
    generation: u64,
    branch: Option<String>,
    parked: Vec<Parked>,
    forgotten: usize,
}

struct Parked {
    branch: String,
    stream: LiveImpact,
    commit: String,
    texts: BTreeMap<String, Option<String>>,
    joined: Joined,
}

#[derive(Clone, Default)]
struct Joined {
    tip: String,
    heads: Vec<String>,
    commits: Vec<String>,
    landed: BTreeMap<String, BTreeMap<String, LandedFile>>,
    texts: BTreeMap<(String, String), String>,
}

#[derive(Default)]
struct Missed {
    total: usize,
    edits: Vec<MissedEdit>,
}

pub(crate) struct Seat {
    session: u64,
    group: Arc<Group>,
}

impl Drop for Seat {
    fn drop(&mut self) {
        if let Ok(mut state) = self.group.state.lock() {
            state.seated.remove(&self.session);
            state.members.remove(&self.session);
            state.missed.remove(&self.session);
        }
    }
}

impl State {
    fn miss(&mut self, session: u64, path: String, reason: Failure) {
        let missed = self.missed.entry(session).or_default();
        missed.total += 1;
        if missed.edits.len() < MAX_MISSED {
            missed.edits.push(MissedEdit { path, reason });
        }
    }

    fn arrive(&mut self, branch: Option<String>) {
        if branch.is_none() || self.branch == branch {
            return;
        }
        let Some(left) = std::mem::replace(&mut self.branch, branch) else {
            return;
        };
        self.revision += 1;
        let known = self
            .parked
            .iter()
            .position(|parked| Some(&parked.branch) == self.branch.as_ref());
        let mut next = match known {
            Some(index) => {
                let mut stream = self.parked.remove(index).stream;
                stream.adopt(&self.stream);
                stream
            }
            None => self.stream.clone(),
        };
        next.land();
        let stream = std::mem::replace(&mut self.stream, next);
        if stream.journal().is_empty() {
            return;
        }
        self.parked.push(Parked {
            branch: left,
            stream,
            commit: String::new(),
            texts: BTreeMap::new(),
            joined: Joined::default(),
        });
        if self.parked.len() > MAX_PARKED {
            self.parked.remove(0);
            self.forgotten += 1;
        }
    }

    fn reset(&mut self) {
        self.generation += 1;
        self.revision += 1;
        self.stream = LiveImpact::default();
    }
}

struct Member {
    session: u64,
    root: PathBuf,
    group: Arc<Group>,
    thread: Option<String>,
    generation: u64,
}

#[derive(Serialize, Deserialize)]
enum Request {
    Follow {
        path: String,
        editing: bool,
    },
    Track {
        thread: String,
        path: String,
        text: Option<String>,
    },
    Event {
        frame: Value,
        after: BTreeMap<String, Option<String>>,
    },
    Review {
        path: String,
        text: Option<String>,
    },
    Interrupt,
}

#[derive(Serialize, Deserialize, Debug)]
pub(crate) struct Review {
    pub lines: Vec<usize>,
    pub history: Vec<String>,
}

#[derive(Serialize, Deserialize)]
enum Reply {
    Tracked { reset: bool },
    Count(usize),
    View(Review),
}

impl SessionImpactRegistry {
    fn member(&self, session: u64, root: &Path) -> io::Result<Member> {
        let root = root.canonicalize()?;
        let directory = File::open(&root)?;
        let meta = directory.metadata()?;
        if !meta.is_dir() {
            return Err(io::Error::other("invalid impact directory"));
        }
        let mut groups = self
            .groups
            .lock()
            .map_err(|_| io::Error::other("impact registry unavailable"))?;
        groups.retain(|_, g| g.strong_count() != 0);
        let slot = groups
            .entry((root.clone(), meta.dev(), meta.ino()))
            .or_default();
        let group = slot.upgrade().unwrap_or_else(|| {
            let group = Arc::new(Group {
                directory,
                state: Mutex::default(),
            });
            *slot = Arc::downgrade(&group);
            group
        });
        group
            .state
            .lock()
            .map_err(|_| io::Error::other("impact registry unavailable"))?
            .members
            .insert(session, None);
        Ok(Member {
            session,
            root,
            group,
            thread: None,
            generation: 0,
        })
    }

    pub(crate) fn seat(&self, session: u64, root: &Path) -> io::Result<Seat> {
        let group = self.member(session, root)?.group.clone();
        let mut state = group
            .state
            .lock()
            .map_err(|_| io::Error::other("impact registry unavailable"))?;
        state.seated.insert(session);
        state.members.insert(session, None);
        drop(state);
        Ok(Seat { session, group })
    }

    pub(crate) fn join(&self, session: u64, root: &Path) -> io::Result<Link> {
        let member = self.member(session, root)?;
        Ok(Link::new(member.root.clone(), Route::Local(member)))
    }
}

impl Drop for Member {
    fn drop(&mut self) {
        let Ok(mut state) = self.group.state.lock() else {
            return;
        };
        if !state.seated.contains(&self.session) {
            state.members.remove(&self.session);
        }
        if self.generation == state.generation
            && self
                .thread
                .as_ref()
                .is_some_and(|id| state.stream.pending(id))
        {
            state.reset();
        }
    }
}

impl Member {
    fn check_root(&self) -> Result<(), Failure> {
        let original = self
            .group
            .directory
            .metadata()
            .map_err(|_| Failure::Unverified)?;
        let current = self
            .root
            .symlink_metadata()
            .map_err(|_| Failure::Unverified)?;
        if !current.is_dir() || (current.dev(), current.ino()) != (original.dev(), original.ino()) {
            return Err(Failure::Unverified);
        }
        Ok(())
    }

    fn handle(&mut self, request: Request) -> Result<Reply, Failure> {
        self.check_root()?;
        let branch = checked_out_branch(&self.root);
        let mut state = self.group.state.lock().map_err(|_| Failure::Unverified)?;
        state.arrive(branch);
        if let Request::Track { thread, path, text } = request {
            if self.thread.as_ref().is_some_and(|id| id != &thread) {
                return Err(Failure::Identity);
            }
            let key = self.root.join(&path);
            let key = key.to_str().ok_or(Failure::Path)?;
            if state.stream.present(key).is_some() && !state.stream.writing(key) {
                state.stream.refresh(key, text.as_deref())?;
            }
            state.stream.bind_snapshot(
                self.session,
                &thread,
                1,
                &self.root,
                &path,
                text.as_deref(),
            )?;
            let reset = self.thread.is_some() && self.generation != state.generation;
            self.generation = state.generation;
            state.members.insert(self.session, Some(self.generation));
            self.thread = Some(thread);
            return Ok(Reply::Tracked { reset });
        }
        let thread = self.thread.as_deref().ok_or(Failure::Identity)?;
        if self.generation != state.generation {
            return Err(Failure::Unverified);
        }
        match request {
            Request::Event { frame, mut after } => {
                if frame["params"]["threadId"] != thread {
                    return Err(Failure::Identity);
                }
                state.revision += 1;
                if frame["method"] == "item/started" {
                    refresh_changed(&mut state.stream, &self.root, &frame)?;
                }
                let result = state.stream.receive_value(&frame, |_, path| {
                    after.remove(path).ok_or(Failure::Incomplete)
                });
                if result.is_err() {
                    state.reset()
                }
                result.map(Reply::Count)
            }
            Request::Follow { path, editing } => {
                let target = Target {
                    tree: 1,
                    path: &path,
                };
                crate::impact::validate_target(target)?;
                if !state.stream.journal().owns_lines(self.session, target) {
                    return Err(Failure::Path);
                }
                if editing {
                    state.stream.follow(thread, &self.root, &path)?;
                }
                Ok(Reply::Tracked { reset: false })
            }
            Request::Review { path, text } => {
                let target = Target {
                    tree: 1,
                    path: &path,
                };
                if !state
                    .stream
                    .registered_paths(self.session)
                    .any(|allowed| allowed == path)
                    && !state.stream.journal().owns_lines(self.session, target)
                {
                    return Err(Failure::Path);
                }
                let absolute = self.root.join(&path);
                if state
                    .stream
                    .writing(absolute.to_str().ok_or(Failure::Path)?)
                {
                    return Err(Failure::Unverified);
                }
                if state
                    .stream
                    .present(absolute.to_str().ok_or(Failure::Path)?)
                    != Some(text.is_some())
                {
                    return Err(Failure::Revision);
                }
                let text = text.unwrap_or_default();
                let journal = state.stream.journal();
                let scope = Scope::Session(self.session);
                let mut entries = journal.history(scope).filter(|e| e.path == path).peekable();
                let lines: Vec<_> = journal
                    .current(scope, target, &text)?
                    .added
                    .into_iter()
                    .map(|row| row.0)
                    .collect();
                if entries.peek().is_none() && lines.is_empty() {
                    return Err(Failure::Unverified);
                }
                let mut history = Vec::new();
                for entry in entries {
                    use crate::edit_event::Action;
                    match &entry.action {
                        Action::Create => history.push("Created file".into()),
                        Action::Delete => history.push("Deleted file".into()),
                        Action::MoveFrom(dest) => history.push(format!("Moved to: {dest}")),
                        Action::MoveTo(source) => history.push(format!("Moved from: {source}")),
                        Action::Update => {}
                    }
                    for (old, new) in entry.changes() {
                        history.extend(old.into_iter().map(|s| format!("- {s}")));
                        history.extend(new.into_iter().map(|s| format!("+ {s}")));
                    }
                }
                Ok(Reply::View(Review { lines, history }))
            }
            Request::Interrupt => {
                state.reset();
                Err(Failure::Unverified)
            }
            Request::Track { .. } => Err(Failure::Duplicate),
        }
    }
}

fn refresh_changed(stream: &mut LiveImpact, root: &Path, frame: &Value) -> Result<(), Failure> {
    use crate::edit_event::{Action, Actions, EditEvent, decode};
    let mut actions = Actions::new();
    let Some(EditEvent::Files { files, .. }) = decode(frame, Some(&mut actions))? else {
        return Ok(());
    };
    let started = frame["params"]["item"]["startedAtMs"].as_u64();
    for file in files {
        let key = file.path;
        let Some(path) = Path::new(key)
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .filter(|_| stream.present(key).is_some() && !stream.writing(key))
        else {
            continue;
        };
        let action = actions.get(key).unwrap_or(&Action::Update);
        if stream.is_stale(key) {
            let mut read = |path: &str| snapshot(root, path);
            let before = baseline::baseline(root, &file, action, started, &mut read)?;
            stream.refresh(key, before.as_deref())?;
        } else if matches!(action, Action::Update)
            && let Ok(Some(text)) = snapshot(root, path)
            && !stream.matches_snapshot(key, Some(&text))
            && let Some(before) = baseline::settled(text, file.diff)
        {
            stream.absorb(key, Some(&before))?;
        }
    }
    Ok(())
}

enum Route {
    Local(Member),
    Remote(channel::Connection),
}

pub(crate) struct Link {
    root: PathBuf,
    route: Route,
    allowed: BTreeMap<PathBuf, String>,
    start: Option<Value>,
}

impl Link {
    fn new(root: PathBuf, route: Route) -> Self {
        Self {
            root,
            route,
            allowed: BTreeMap::new(),
            start: None,
        }
    }
    fn call(&mut self, request: Request) -> Result<Reply, Failure> {
        match &mut self.route {
            Route::Local(member) => member.handle(request),
            Route::Remote(connection) => connection.exchange(request),
        }
    }

    pub(crate) fn registered(&self, path: &str) -> bool {
        self.allowed
            .get(&self.root.join(path))
            .is_some_and(|p| p == path)
    }

    pub(crate) fn follow(&mut self, path: &str, editing: bool) -> Result<(), Failure> {
        if self.registered(path) {
            return Ok(());
        }
        crate::impact::validate_target(Target { tree: 1, path })?;
        match self.call(Request::Follow {
            path: path.into(),
            editing,
        })? {
            Reply::Tracked { reset: false } => {
                if editing {
                    self.allowed.insert(self.root.join(path), path.into());
                }
                Ok(())
            }
            _ => Err(Failure::Incomplete),
        }
    }

    pub(crate) fn tracking(&self) -> bool {
        !self.allowed.is_empty()
    }

    pub(crate) fn track<'a>(
        &mut self,
        thread: &str,
        path: &str,
        text: impl Into<Option<&'a str>>,
    ) -> Result<bool, Failure> {
        let Reply::Tracked { reset } = self.call(Request::Track {
            thread: thread.into(),
            path: path.into(),
            text: text.into().map(str::to_owned),
        })?
        else {
            return Err(Failure::Incomplete);
        };
        if reset {
            self.allowed.clear()
        }
        self.allowed.insert(self.root.join(path), path.into());
        Ok(reset)
    }

    pub(crate) fn review<'a>(
        &mut self,
        path: &str,
        text: impl Into<Option<&'a str>>,
    ) -> Result<Review, Failure> {
        match self.call(Request::Review {
            path: path.into(),
            text: text.into().map(str::to_owned),
        })? {
            Reply::View(view) => Ok(view),
            _ => Err(Failure::Incomplete),
        }
    }

    pub(crate) fn event(
        &mut self,
        frame: &Value,
        read: impl FnMut(&str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        let result = self.forward(frame, read);
        if result.is_err() {
            self.start = None;
            let _ = self.call(Request::Interrupt);
            self.allowed.clear();
        }
        result
    }

    fn prepare_paths(
        &mut self,
        frame: &Value,
        mut read: impl FnMut(&str) -> Result<Option<String>, Failure>,
    ) -> Result<(), Failure> {
        use crate::edit_event::{Action, Actions, EditEvent, decode, valid_id};
        let mut actions = Actions::new();
        let Some(EditEvent::Files {
            thread,
            turn,
            item,
            files,
            ..
        }) = decode(frame, Some(&mut actions))?
        else {
            return Err(Failure::Incomplete);
        };
        if ![thread, turn, item].into_iter().all(valid_id) || files.is_empty() {
            return Err(Failure::Identity);
        }
        if files.len() > crate::edit_event::MAX_EVENTS {
            return Err(Failure::Limit);
        }
        if let Some(start) = &self.start {
            let params = &start["params"];
            if params["threadId"] != thread || params["turn"]["id"] != turn {
                return Err(Failure::Identity);
            }
        } else if !self.tracking() {
            return Err(Failure::Incomplete);
        }
        let started = frame["params"]["item"]["startedAtMs"].as_u64();
        for file in &files {
            if let Some(Action::MoveFrom(dest)) = actions.get(file.path)
                && !file.diff.ends_with(&format!("\n\nMoved to: {dest}"))
            {
                return Err(Failure::Path);
            }
        }
        for file in files {
            if self.allowed.contains_key(Path::new(file.path)) {
                continue;
            }
            let path = self.relative(file.path)?;
            let action = actions.get(file.path).unwrap_or(&Action::Update);
            if action.before() && self.tracking() {
                match self.follow(&path, true) {
                    Ok(()) => continue,
                    Err(Failure::Path) => {}
                    Err(error) => return Err(error),
                }
            }
            let before = baseline::baseline(&self.root, &file, action, started, &mut read)?;
            if before.is_some() != action.before() {
                return Err(Failure::Revision);
            }
            if self.track(thread, &path, before.as_deref())? && self.start.is_none() {
                return Err(Failure::Unverified);
            }
        }
        if let Some(frame) = self.start.take() {
            self.call(Request::Event {
                frame,
                after: BTreeMap::new(),
            })?;
        }
        Ok(())
    }

    fn relative(&self, absolute: &str) -> Result<String, Failure> {
        let path = Path::new(absolute)
            .strip_prefix(&self.root)
            .ok()
            .and_then(Path::to_str)
            .ok_or(Failure::Path)?;
        crate::impact::validate_target(Target { tree: 1, path })?;
        if self.root.join(path).as_os_str() != std::ffi::OsStr::new(absolute) {
            return Err(Failure::Path);
        }
        Ok(path.to_owned())
    }

    fn forward(
        &mut self,
        frame: &Value,
        mut read: impl FnMut(&str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        let mut after = BTreeMap::new();
        let params = &frame["params"];
        let method = frame["method"].as_str().ok_or(Failure::Incomplete)?;
        let event = if matches!(method, "turn/started" | "turn/completed") {
            let event = serde_json::json!({"method":method,"params":{"threadId":params["threadId"],"turn":{"id":params["turn"]["id"]}}});
            if !self.tracking() {
                if method == "turn/started" {
                    if self.start.replace(event).is_some() {
                        return Err(Failure::Duplicate);
                    }
                } else {
                    self.start = None;
                }
                return Ok(0);
            }
            event
        } else {
            let item = &params["item"];
            let kind = item["type"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or(Failure::Incomplete)?;
            if kind != "fileChange" {
                return Ok(0);
            }
            if method == "item/started" {
                self.prepare_paths(frame, &mut read)?;
            }
            if method == "item/completed" {
                let mut total = 0;
                for file in item["changes"].as_array().ok_or(Failure::Patch)? {
                    let source = file["path"].as_str().ok_or(Failure::Path)?;
                    for name in std::iter::once(source).chain(file["kind"]["move_path"].as_str()) {
                        let key = Path::new(name);
                        let path = self.allowed.get(key).ok_or(Failure::Path)?;
                        if after.contains_key(path) {
                            return Err(Failure::Duplicate);
                        }
                        let text = read(path)?;
                        total += text.as_ref().map_or(0, String::len);
                        if total > MAX_RETAINED {
                            return Err(Failure::Limit);
                        }
                        after.insert(path.clone(), text);
                    }
                }
            }
            frame.clone()
        };
        match self.call(Request::Event {
            frame: event,
            after,
        })? {
            Reply::Count(count) => Ok(count),
            _ => Err(Failure::Incomplete),
        }
    }
}

fn present(root: &Path, path: &str) -> Result<bool, Failure> {
    crate::impact::validate_target(Target { tree: 1, path })?;
    let mut target = root.to_owned();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        match target.symlink_metadata() {
            Ok(meta) if meta.is_dir() => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound && target != root => {
                return Ok(false);
            }
            _ => return Err(Failure::Path),
        }
        target.push(part);
        if parts.peek().is_none() {
            match target.symlink_metadata() {
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
                Ok(meta) if meta.is_file() => {}
                _ => return Err(Failure::Unverified),
            }
        }
    }
    Ok(true)
}

pub(crate) fn snapshot(root: &Path, path: &str) -> Result<Option<String>, Failure> {
    if !present(root, path)? {
        return Ok(None);
    }
    flow_local::workspace::read_snapshot(root, path)
        .map(Some)
        .map_err(|_| Failure::Unverified)
}
