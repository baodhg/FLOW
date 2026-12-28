use super::{
    Action, Actions, EditEvent, Failure, FilePatch, LiveImpact, MAX_BYTES, Phase, edit_event,
    safe_lines, valid_id,
};
use std::path::Path;

#[derive(Clone, PartialEq, Eq)]
pub enum TextChange {
    Replace { old: String, new: String, all: bool },
    Write(String),
}

pub struct ToolEdit<'a> {
    pub thread: &'a str,
    pub turn: &'a str,
    pub item: &'a str,
    pub phase: Phase,
    pub root: &'a Path,
    pub path: &'a str,
    pub change: TextChange,
}

impl TextChange {
    pub(super) fn bytes(&self) -> usize {
        match self {
            Self::Replace { old, new, .. } => old.len().saturating_add(new.len()),
            Self::Write(text) => text.len(),
        }
    }

    pub(super) fn apply(&self, before: Option<&str>) -> Result<String, Failure> {
        match self {
            Self::Write(text) => Ok(text.clone()),
            Self::Replace { old, new, all } => {
                let before = before.ok_or(Failure::Revision)?;
                if old.is_empty() || old == new {
                    return Err(Failure::Patch);
                }
                let count = before.matches(old).count();
                if count == 0 || (!all && (count != 1 || before.find(old) != before.rfind(old))) {
                    return Err(Failure::Patch);
                }
                let remaining = before.len() - count * old.len();
                if new.len() > (MAX_BYTES - remaining) / count {
                    return Err(Failure::Limit);
                }
                Ok(before.replace(old, new))
            }
        }
    }
}

impl LiveImpact {
    pub fn receive_claude_edit(
        &mut self,
        thread: &str,
        turn: &str,
        raw: &[u8],
        read: impl FnMut(u64, &str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        self.guarded(|stream| stream.claude_hook(thread, turn, &edit_event::parse(raw)?, read))
    }

    pub(crate) fn begin_claude(
        &mut self,
        thread: &str,
        turn: &str,
        hook: &serde_json::Value,
    ) -> Result<(), Failure> {
        if self.interrupted || hook["hook_event_name"] != "PreToolUse" {
            return Err(Failure::Unverified);
        }
        let boundary = |phase| EditEvent::Turn {
            thread,
            turn,
            phase,
        };
        let unavailable = |_: u64, _: &str| Err(Failure::Incomplete);
        let active = self
            .sessions
            .get(thread)
            .ok_or(Failure::Identity)?
            .active
            .as_deref();
        let opens = active != Some(turn);
        if opens {
            self.handle(boundary(Phase::Start), Actions::new(), None, unavailable)?;
        }
        if let Err(error) = self.claude_hook(thread, turn, hook, unavailable) {
            if opens {
                self.handle(boundary(Phase::Finish), Actions::new(), None, unavailable)?;
            }
            return Err(error);
        }
        Ok(())
    }

    fn claude_hook(
        &mut self,
        thread: &str,
        turn: &str,
        hook: &serde_json::Value,
        read: impl FnMut(u64, &str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        if hook["session_id"] != thread {
            return Err(Failure::Identity);
        }
        let phase = match hook["hook_event_name"].as_str() {
            Some("PreToolUse") => Phase::Start,
            Some("PostToolUse") => Phase::Finish,
            Some("PostToolUseFailure") => return Err(Failure::Incomplete),
            _ => return Err(Failure::Unsupported),
        };
        let input = &hook["tool_input"];
        let field = |name: &str| input[name].as_str().ok_or(Failure::Patch);
        let change = match hook["tool_name"].as_str() {
            Some("Edit") => TextChange::Replace {
                old: field("old_string")?.into(),
                new: field("new_string")?.into(),
                all: match input.get("replace_all") {
                    None => false,
                    Some(value) => value.as_bool().ok_or(Failure::Patch)?,
                },
            },
            Some("Write") => TextChange::Write(field("content")?.into()),
            _ => return Err(Failure::Unsupported),
        };
        self.tool(
            ToolEdit {
                thread,
                turn,
                phase,
                change,
                item: hook["tool_use_id"].as_str().ok_or(Failure::Identity)?,
                root: Path::new(hook["cwd"].as_str().ok_or(Failure::Path)?),
                path: field("file_path")?,
            },
            read,
        )
    }

    pub fn receive_tool_edit(
        &mut self,
        edit: ToolEdit<'_>,
        read: impl FnMut(u64, &str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        self.guarded(|stream| stream.tool(edit, read))
    }

    fn tool(
        &mut self,
        edit: ToolEdit<'_>,
        read: impl FnMut(u64, &str) -> Result<Option<String>, Failure>,
    ) -> Result<usize, Failure> {
        let ToolEdit {
            thread,
            turn,
            item,
            phase,
            root,
            path,
            change,
        } = edit;
        if ![thread, turn, item].into_iter().all(valid_id) {
            return Err(Failure::Identity);
        }
        let state = self.sessions.get(thread).ok_or(Failure::Identity)?;
        if state.active.as_deref() != Some(turn) {
            return Err(Failure::Identity);
        }
        if change.bytes() > MAX_BYTES || path.len() > MAX_BYTES || root.as_os_str().len() > 4096 {
            return Err(Failure::Limit);
        }
        if !state.allowed.contains(path) {
            return Err(Failure::Path);
        }
        let file = &self.files[path];
        if self.roots[&file.tree].as_os_str() != root.as_os_str() {
            return Err(Failure::Path);
        }
        let mut actions = Actions::new();
        if !file.present {
            actions.insert(path.into(), Action::Create);
        }
        let diff = match phase {
            Phase::Start => {
                let after = change.apply(file.present.then_some(file.text.as_str()))?;
                let new = safe_lines(&file.path, &after)?;
                if file.present {
                    patch(&file.text.lines().collect::<Vec<_>>(), &new)?
                } else {
                    after
                }
            }
            Phase::Finish => {
                let pending = state.pending.get(item).ok_or(Failure::Incomplete)?;
                let (_, diff) = pending.patches.get(path).ok_or(Failure::Incomplete)?;
                diff.clone()
            }
        };
        self.handle(
            EditEvent::Files {
                thread,
                turn,
                item,
                phase,
                files: vec![FilePatch { path, diff: &diff }],
            },
            actions,
            Some(change),
            read,
        )
    }
}

fn patch(old: &[&str], new: &[&str]) -> Result<String, Failure> {
    if old == new {
        return Err(Failure::Patch);
    }
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    if start + tail > old.len().min(new.len()) {
        return Err(Failure::Patch);
    }
    let old = &old[start..old.len() - tail];
    let new = &new[start..new.len() - tail];
    let mut out = format!(
        "@@ -{},{} +{},{} @@\n",
        start + usize::from(!old.is_empty()),
        old.len(),
        start + usize::from(!new.is_empty()),
        new.len()
    );
    let mut line = |sign: char, text: &str| {
        out.push(sign);
        out.push_str(text);
        out.push('\n');
    };
    if old.len() == new.len() {
        for (a, b) in old.iter().zip(new) {
            if a == b {
                line(' ', a);
            } else {
                line('-', a);
                line('+', b);
            }
        }
    } else {
        for a in old {
            line('-', a);
        }
        for b in new {
            line('+', b);
        }
    }
    Ok(out)
}
