pub use crate::impact_patch::Edit;
use crate::impact_patch::verify;
use flow_local::workspace::{diff_skip_reason, is_config_path, secret_lines};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

const MAX_BYTES: usize = 256 * 1024;
const MAX_LINES: usize = 8192;
const MAX_RETAINED: usize = 16 * 1024 * 1024;
const MAX_EVENTS: usize = 2048;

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    Patch,
    Path,
    Sensitive,
    Limit,
    Revision,
    Unverified,
    Duplicate,
    Unsupported,
    Identity,
    Incomplete,
}

pub struct Entry {
    pub operation: Operation,
    pub tree: u64,
    pub path: String,
    pub revision: u64,
    pub before: Arc<str>,
    pub after: Arc<str>,
    pub edits: Vec<Edit>,
}

struct Track {
    base: Arc<str>,
    latest: usize,
    owners: Vec<Option<usize>>,
}

#[derive(Default)]
pub struct Journal {
    files: BTreeMap<(u64, String), Track>,
    history: Vec<Entry>,
    retained: usize,
}

fn validate_target(target: Target<'_>) -> Result<(), Failure> {
    let path = target.path;
    if path.len() > 4096
        || path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| matches!(part, "" | "." | ".."))
        || diff_skip_reason(path).is_some()
    {
        return Err(Failure::Path);
    }
    Ok(())
}

fn safe_lines<'a>(path: &str, text: &'a str) -> Result<Vec<&'a str>, Failure> {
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

pub struct CodexReceipt<'a> {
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
        if message.len() > MAX_BYTES {
            return Err(Failure::Limit);
        }
        let event: serde_json::Value =
            serde_json::from_slice(message).map_err(|_| Failure::Patch)?;
        let params = &event["params"];
        let item = &params["item"];
        if event["method"] != "item/completed"
            || item["type"] != "fileChange"
            || item["status"] != "completed"
        {
            return Err(Failure::Incomplete);
        }
        if [receipt.thread, receipt.turn, receipt.item].contains(&"")
            || params["threadId"] != receipt.thread
            || params["turnId"] != receipt.turn
            || item["id"] != receipt.item
        {
            return Err(Failure::Identity);
        }
        validate_target(change.target)?;
        let [file] = item["changes"].as_array().ok_or(Failure::Patch)?.as_slice() else {
            return Err(Failure::Unsupported);
        };
        let path = file["path"].as_str().ok_or(Failure::Path)?;
        if !receipt.root.is_absolute()
            || receipt.root.join(change.target.path).to_str() != Some(path)
        {
            return Err(Failure::Path);
        }
        if file["kind"]["type"] != "update" || !file["kind"]["move_path"].is_null() {
            return Err(Failure::Unsupported);
        }
        self.record(change, file["diff"].as_str().ok_or(Failure::Patch)?)
    }

    pub fn record(&mut self, change: Change<'_>, patch: &str) -> Result<(), Failure> {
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
        let previous = track.map(|t| &self.history[t.latest]);
        if previous.map_or(Some(1), |e| e.revision.checked_add(1)) != Some(revision)
            || previous.is_some_and(|e| e.after.as_ref() != before)
        {
            return Err(Failure::Revision);
        }
        let old = safe_lines(target.path, before)?;
        let new = safe_lines(target.path, after)?;
        if before == after {
            return Err(Failure::Patch);
        }
        let edits = verify(&old, &new, patch)?;
        let cost = target.path.len()
            + before.len()
            + after.len()
            + edits.len() * size_of::<Edit>()
            + new.len() * size_of::<Option<usize>>();
        if self.retained + cost > MAX_RETAINED {
            return Err(Failure::Limit);
        }
        let latest = self.history.len();
        let before = previous.map_or_else(|| Arc::from(before), |e| e.after.clone());
        let after: Arc<str> = Arc::from(after);
        let track = self.files.entry(key).or_insert_with(|| Track {
            base: before.clone(),
            latest,
            owners: vec![None; old.len()],
        });
        for edit in edits.iter().rev() {
            track.owners.splice(
                edit.old.clone(),
                std::iter::repeat_n(Some(latest), edit.new.len()),
            );
        }
        if track.base == after {
            track.owners.fill(None)
        }
        track.latest = latest;
        self.history.push(Entry {
            operation,
            tree: target.tree,
            path: target.path.to_owned(),
            revision,
            before,
            after,
            edits,
        });
        self.retained += cost;
        Ok(())
    }

    pub fn owner(
        &self,
        target: Target<'_>,
        line: usize,
        current: &str,
    ) -> Result<Option<Operation>, Failure> {
        let track = self
            .files
            .get(&(target.tree, target.path.to_owned()))
            .ok_or(Failure::Unverified)?;
        if self.history[track.latest].after.as_ref() != current {
            return Err(Failure::Unverified);
        }
        let owner = track
            .owners
            .get(line.checked_sub(1).ok_or(Failure::Unverified)?)
            .ok_or(Failure::Unverified)?;
        Ok(owner.map(|id| self.history[id].operation))
    }
}
