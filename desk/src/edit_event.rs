use serde_json::Value;

pub(crate) const MAX_BYTES: usize = 256 * 1024;
pub(crate) const MAX_EVENTS: usize = 2048;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Failure {
    HistoryReset,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Start,
    Finish,
}

pub struct FilePatch<'a> {
    pub path: &'a str,
    pub diff: &'a str,
}

pub enum EditEvent<'a> {
    Turn {
        thread: &'a str,
        turn: &'a str,
        phase: Phase,
    },
    Files {
        thread: &'a str,
        turn: &'a str,
        item: &'a str,
        phase: Phase,
        files: Vec<FilePatch<'a>>,
    },
}

pub(crate) fn valid_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
}

pub(crate) fn parse(frame: &[u8]) -> Result<Value, Failure> {
    if frame.len() > MAX_BYTES {
        return Err(Failure::Limit);
    }
    serde_json::from_slice(frame).map_err(|_| Failure::Patch)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Update,
    Create,
    Delete,
    MoveFrom(String),
    MoveTo(String),
}

impl Action {
    pub(crate) fn peer_bytes(&self) -> usize {
        match self {
            Self::MoveFrom(path) | Self::MoveTo(path) => path.len(),
            _ => 0,
        }
    }

    pub(crate) fn before(&self) -> bool {
        matches!(self, Self::Update | Self::Delete | Self::MoveFrom(_))
    }

    pub(crate) fn after(&self) -> bool {
        matches!(self, Self::Update | Self::Create | Self::MoveTo(_))
    }
}

pub(crate) type Actions = std::collections::BTreeMap<String, Action>;

pub(crate) fn codex(event: &Value) -> Result<Option<EditEvent<'_>>, Failure> {
    decode(event, None)
}

pub(crate) fn decode<'a>(
    event: &'a Value,
    mut actions: Option<&mut Actions>,
) -> Result<Option<EditEvent<'a>>, Failure> {
    let method = event["method"].as_str().ok_or(Failure::Incomplete)?;
    let params = &event["params"];
    let item = &params["item"];
    let phase = match method {
        "turn/started" | "item/started" => Phase::Start,
        "turn/completed" | "item/completed" => Phase::Finish,
        _ => return Ok(None),
    };
    let thread = || params["threadId"].as_str().ok_or(Failure::Identity);
    if method.starts_with("turn/") {
        return Ok(Some(EditEvent::Turn {
            thread: thread()?,
            turn: params["turn"]["id"].as_str().ok_or(Failure::Identity)?,
            phase,
        }));
    }
    let kind = item["type"]
        .as_str()
        .filter(|s| valid_id(s))
        .ok_or(Failure::Incomplete)?;
    if kind != "fileChange" {
        return Ok(None);
    }
    let expected = match phase {
        Phase::Start => "inProgress",
        Phase::Finish => "completed",
    };
    if item["status"] != expected {
        return Err(Failure::Incomplete);
    }
    let changes = item["changes"].as_array().ok_or(Failure::Patch)?;
    if changes.len() > MAX_EVENTS {
        return Err(Failure::Limit);
    }
    let mut files = Vec::with_capacity(changes.len());
    for change in changes {
        let path = change["path"].as_str().ok_or(Failure::Path)?;
        let diff = change["diff"].as_str().ok_or(Failure::Patch)?;
        let kind = &change["kind"];
        if !kind["movePath"].is_null() {
            return Err(Failure::Unsupported);
        }
        if kind["type"] == "update" && kind["move_path"].is_null() {
            files.push(FilePatch { path, diff });
            continue;
        }
        let actions = actions.as_deref_mut().ok_or(Failure::Unsupported)?;
        let action = match kind["type"].as_str() {
            Some("add") if kind["move_path"].is_null() => Action::Create,
            Some("delete") if kind["move_path"].is_null() => Action::Delete,
            Some("update") => {
                let dest = kind["move_path"].as_str().ok_or(Failure::Path)?;
                if actions
                    .insert(dest.into(), Action::MoveTo(path.into()))
                    .is_some()
                {
                    return Err(Failure::Duplicate);
                }
                files.push(FilePatch {
                    path: dest,
                    diff: "",
                });
                Action::MoveFrom(dest.into())
            }
            _ => return Err(Failure::Unsupported),
        };
        if actions.insert(path.into(), action).is_some() {
            return Err(Failure::Duplicate);
        }
        files.push(FilePatch { path, diff });
    }
    Ok(Some(EditEvent::Files {
        thread: thread()?,
        turn: params["turnId"].as_str().ok_or(Failure::Identity)?,
        item: item["id"].as_str().ok_or(Failure::Identity)?,
        phase,
        files,
    }))
}
