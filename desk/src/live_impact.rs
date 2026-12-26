use crate::impact::{
    Change, CodexReceipt, Failure, Journal, MAX_BYTES, MAX_EVENTS, MAX_RETAINED, Operation, Target,
    safe_lines, validate_target,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

struct File {
    tree: u64,
    path: String,
    version: u64,
    text: String,
}

struct Session {
    id: u64,
    allowed: BTreeSet<String>,
    active: Option<String>,
    turns: BTreeSet<String>,
    pending: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Default)]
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
}

fn identifier(value: &Value) -> Result<&str, Failure> {
    value
        .as_str()
        .filter(|s| valid_id(s))
        .ok_or(Failure::Identity)
}

fn valid_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
}

impl LiveImpact {
    pub(crate) fn pending(&self, thread: &str) -> bool {
        self.sessions
            .get(thread)
            .is_some_and(|s| !s.pending.is_empty())
    }

    pub(crate) fn writing(&self, path: &str) -> bool {
        self.sessions
            .values()
            .any(|s| s.pending.values().any(|set| set.contains_key(path)))
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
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
        if self.interrupted {
            return Err(Failure::Unverified);
        }
        let result = self.handle(frame, read);
        if result.is_err() {
            self.interrupt()
        }
        result
    }

    fn handle(
        &mut self,
        frame: &[u8],
        mut read: impl FnMut(u64, &str) -> Result<String, Failure>,
    ) -> Result<usize, Failure> {
        if frame.len() > MAX_BYTES {
            return Err(Failure::Limit);
        }
        let event: Value = serde_json::from_slice(frame).map_err(|_| Failure::Patch)?;
        let method = event["method"].as_str().ok_or(Failure::Incomplete)?;
        let params = &event["params"];
        let item = &params["item"];
        match method {
            "turn/started" | "turn/completed" => {}
            "item/started" | "item/completed" => {
                let kind = item["type"]
                    .as_str()
                    .filter(|kind| valid_id(kind))
                    .ok_or(Failure::Incomplete)?;
                if kind != "fileChange" {
                    return Ok(0);
                }
            }
            _ => return Ok(0),
        }
        let thread = identifier(&params["threadId"])?;
        let state = self.sessions.get_mut(thread).ok_or(Failure::Identity)?;
        if method.starts_with("turn/") {
            let turn = identifier(&params["turn"]["id"])?;
            if !state.pending.is_empty() {
                return Err(Failure::Incomplete);
            }
            if method == "turn/started" {
                if state.active.is_some() || state.turns.contains(turn) {
                    return Err(Failure::Duplicate);
                }
                if self.turn_count >= MAX_EVENTS {
                    return Err(Failure::Limit);
                }
                self.turn_count += 1;
                state.turns.insert(turn.to_owned());
                state.active = Some(turn.to_owned());
            } else {
                if state.active.as_deref() != Some(turn) {
                    return Err(Failure::Identity);
                }
                state.active = None;
            }
            return Ok(0);
        }
        let turn = identifier(&params["turnId"])?;
        if state.active.as_deref() != Some(turn) {
            return Err(Failure::Identity);
        }
        let item_id = identifier(&item["id"])?;
        let files = item["changes"].as_array().ok_or(Failure::Patch)?;
        let mut patches = BTreeMap::new();
        let mut bytes = 0;
        for change in files {
            let path = change["path"].as_str().ok_or(Failure::Path)?;
            if !state.allowed.contains(path) {
                return Err(Failure::Path);
            }
            if change["kind"]["type"] != "update" || !change["kind"]["move_path"].is_null() {
                return Err(Failure::Unsupported);
            }
            let diff = change["diff"].as_str().ok_or(Failure::Patch)?;
            bytes += diff.len();
            if patches.insert(path.to_owned(), diff.to_owned()).is_some() {
                return Err(Failure::Duplicate);
            }
        }
        let first = patches.keys().next().ok_or(Failure::Incomplete)?;
        let tree = self.files[first].tree;
        if patches.keys().any(|path| self.files[path].tree != tree) {
            return Err(Failure::Identity);
        }
        if method == "item/started" {
            if item["status"] != "inProgress" || state.pending.contains_key(item_id) {
                return Err(Failure::Incomplete);
            }
            if self.sessions.values().any(|s| {
                s.pending
                    .values()
                    .any(|set| set.keys().any(|p| patches.contains_key(p)))
            }) {
                return Err(Failure::Unverified);
            }
            if self.pending_bytes + bytes > MAX_RETAINED {
                return Err(Failure::Limit);
            }
            self.pending_bytes += bytes;
            self.sessions
                .get_mut(thread)
                .ok_or(Failure::Identity)?
                .pending
                .insert(item_id.to_owned(), patches);
            return Ok(0);
        }
        if item["status"] != "completed" || state.pending.remove(item_id).as_ref() != Some(&patches)
        {
            return Err(Failure::Incomplete);
        }
        self.pending_bytes -= bytes;
        let operation = Operation {
            session: state.id,
            turn: state.turns.len() as u64,
            item: self.item_count + 1,
        };
        let replaced: usize = patches.keys().map(|path| self.files[path].text.len()).sum();
        let mut cost = self.retained - replaced;
        let mut snapshots = Vec::new();
        for path in patches.keys() {
            let file = &self.files[path];
            let text = read(tree, &file.path)?;
            if text.len() > MAX_BYTES || text.len() + cost > MAX_RETAINED {
                return Err(Failure::Limit);
            }
            cost += text.len();
            snapshots.push(text);
        }
        let batch: Vec<_> = patches
            .keys()
            .zip(&snapshots)
            .map(|(path, after)| {
                let file = &self.files[path];
                Change {
                    operation,
                    target: Target {
                        tree,
                        path: &file.path,
                    },
                    revision: file.version + 1,
                    before: &file.text,
                    after,
                }
            })
            .collect();
        let receipt = CodexReceipt {
            thread,
            turn,
            item: item_id,
            root: &self.roots[&tree],
        };
        self.journal.record_codex_batch(receipt, &batch, frame)?;
        self.item_count += 1;
        self.retained = cost;
        for (path, text) in patches.keys().zip(snapshots) {
            if let Some(file) = self.files.get_mut(path) {
                file.text = text;
                file.version += 1
            }
        }
        Ok(patches.len())
    }
}
