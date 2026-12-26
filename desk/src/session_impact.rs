use crate::impact::{Failure, MAX_RETAINED, Scope, Target};
use crate::live_impact::LiveImpact;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

mod channel;
mod diff;
pub(crate) use channel::Listener;
pub use diff::SessionDiff;
#[cfg(test)]
mod tests;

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
    revision: u64,
    stream: LiveImpact,
    generation: u64,
}

impl State {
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
    Track {
        thread: String,
        path: String,
        text: String,
    },
    Event {
        frame: Value,
        after: BTreeMap<String, String>,
    },
    Review {
        path: String,
        text: String,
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
        state.members.remove(&self.session);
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
    fn handle(&mut self, request: Request) -> Result<Reply, Failure> {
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
        let mut state = self.group.state.lock().map_err(|_| Failure::Unverified)?;
        if let Request::Track { thread, path, text } = request {
            if self.thread.as_ref().is_some_and(|id| id != &thread) {
                return Err(Failure::Identity);
            }
            state
                .stream
                .bind(self.session, &thread, 1, &self.root, &[(&path, &text)])?;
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
                let bytes = serde_json::to_vec(&frame).map_err(|_| Failure::Patch)?;
                state.revision += 1;
                let result = state.stream.receive(&bytes, |_, path| {
                    after.remove(path).ok_or(Failure::Incomplete)
                });
                if result.is_err() {
                    state.reset()
                }
                result.map(Reply::Count)
            }
            Request::Review { path, text } => {
                let target = Target {
                    tree: 1,
                    path: &path,
                };
                let absolute = self.root.join(&path);
                if state
                    .stream
                    .writing(absolute.to_str().ok_or(Failure::Path)?)
                {
                    return Err(Failure::Unverified);
                }
                let journal = state.stream.journal();
                let scope = Scope::Session(self.session);
                let mut entries = journal.history(scope).filter(|e| e.path == path).peekable();
                if entries.peek().is_none() {
                    return Err(Failure::Unverified);
                }
                let lines = journal
                    .current(scope, target, &text)?
                    .added
                    .into_iter()
                    .map(|row| row.0)
                    .collect();
                let mut history = Vec::new();
                for entry in entries {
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

enum Route {
    Local(Member),
    Remote(channel::Connection),
}

pub(crate) struct Link {
    root: PathBuf,
    route: Route,
    allowed: BTreeMap<PathBuf, String>,
}

impl Link {
    fn new(root: PathBuf, route: Route) -> Self {
        Self {
            root,
            route,
            allowed: BTreeMap::new(),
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

    pub(crate) fn tracking(&self) -> bool {
        !self.allowed.is_empty()
    }

    pub(crate) fn track(&mut self, thread: &str, path: &str, text: &str) -> Result<bool, Failure> {
        let Reply::Tracked { reset } = self.call(Request::Track {
            thread: thread.into(),
            path: path.into(),
            text: text.into(),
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

    pub(crate) fn review(&mut self, path: &str, text: &str) -> Result<Review, Failure> {
        if !self.registered(path) {
            return Err(Failure::Path);
        }
        match self.call(Request::Review {
            path: path.into(),
            text: text.into(),
        })? {
            Reply::View(view) => Ok(view),
            _ => Err(Failure::Incomplete),
        }
    }

    pub(crate) fn event(
        &mut self,
        frame: &Value,
        read: impl FnMut(&str) -> Result<String, Failure>,
    ) -> Result<usize, Failure> {
        let result = self.forward(frame, read);
        if result.is_err() {
            let _ = self.call(Request::Interrupt);
            self.allowed.clear();
        }
        result
    }

    fn forward(
        &mut self,
        frame: &Value,
        mut read: impl FnMut(&str) -> Result<String, Failure>,
    ) -> Result<usize, Failure> {
        let mut after = BTreeMap::new();
        let params = &frame["params"];
        let method = frame["method"].as_str().ok_or(Failure::Incomplete)?;
        let event = if matches!(method, "turn/started" | "turn/completed") {
            serde_json::json!({"method":method,"params":{"threadId":params["threadId"],"turn":{"id":params["turn"]["id"]}}})
        } else {
            let item = &params["item"];
            let kind = item["type"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or(Failure::Incomplete)?;
            if kind != "fileChange" {
                return Ok(0);
            }
            if method == "item/completed" {
                let mut total = 0;
                for file in item["changes"].as_array().ok_or(Failure::Patch)? {
                    let key = Path::new(file["path"].as_str().ok_or(Failure::Path)?);
                    let path = self.allowed.get(key).ok_or(Failure::Path)?;
                    if after.contains_key(path) {
                        return Err(Failure::Duplicate);
                    }
                    let text = read(path)?;
                    total += text.len();
                    if total > MAX_RETAINED {
                        return Err(Failure::Limit);
                    }
                    after.insert(path.clone(), text);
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
