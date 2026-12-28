use crate::edit_event::{Action, FilePatch};
use crate::impact::Failure;
use crate::impact_patch::{Side, rewind};
use std::path::Path;
use std::time::UNIX_EPOCH;

pub(super) type Read<'a> = &'a mut dyn FnMut(&str) -> Result<Option<String>, Failure>;

fn before(text: String, patch: &str) -> String {
    match rewind(&text, patch) {
        Some(Side::After(before)) => before,
        Some(Side::Before) | None => text,
    }
}

pub(super) fn settled(text: String, patch: &str) -> Option<String> {
    match rewind(&text, patch)? {
        Side::After(before) => Some(before),
        Side::Before => Some(text),
    }
}

fn created_since(target: &Path, started: Option<u64>) -> bool {
    let created = target
        .symlink_metadata()
        .and_then(|meta| meta.created())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    match (created, started) {
        (Some(created), Some(started)) => created.as_millis() >= u128::from(started),
        _ => false,
    }
}

pub(super) fn baseline(
    root: &Path,
    file: &FilePatch<'_>,
    action: &Action,
    started: Option<u64>,
    read: Read<'_>,
) -> Result<Option<String>, Failure> {
    let relative = |absolute: &str| {
        Path::new(absolute)
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .map(str::to_owned)
            .ok_or(Failure::Path)
    };
    let path = relative(file.path)?;
    match action {
        Action::Create | Action::MoveTo(_) => {
            if super::present(root, &path)? && !created_since(&root.join(&path), started) {
                return Err(Failure::Path);
            }
            Ok(None)
        }
        Action::Update => Ok(read(&path)?.map(|text| before(text, file.diff))),
        Action::Delete => Ok(Some(read(&path)?.unwrap_or_else(|| file.diff.to_owned()))),
        Action::MoveFrom(dest) => {
            if let Some(text) = read(&path)? {
                return Ok(Some(text));
            }
            let patch = file
                .diff
                .strip_suffix(&format!("\n\nMoved to: {dest}"))
                .ok_or(Failure::Path)?;
            Ok(read(&relative(dest)?)?.map(|text| before(text, patch)))
        }
    }
}
