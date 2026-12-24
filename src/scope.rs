use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::error::{Error, ErrorCode, Result};
use crate::search::Hit;
use crate::workspace::SourceFile;

const MAX_LINES: usize = 96;
static CONTAINER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:export|default|abstract|pub)\s+)*(?:class|mod|impl)\s+([\w$]+).*\{\s*$")
        .ok()
});
static ROUTINE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:export|default|public|private|protected|pub|static|async|override|readonly)\s+)*(?:(fn|function)\s+)?([\w$]+)\s*(?:<[^>]+>)?\([^;]*\)\s*(?:(?:->|:)[^;]+)?\{\s*$").ok()
});

#[derive(Serialize)]
pub(crate) struct Routine<'a> {
    pub path: &'a str,
    pub owner: Option<&'a str>,
    pub name: &'a str,
    pub start: usize,
    pub end: usize,
}

impl Routine<'_> {
    pub fn contains(&self, path: &str, start: usize, end: usize) -> bool {
        self.path == path && self.start <= start && end <= self.end
    }

    pub fn excerpt(&self, files: &[SourceFile]) -> Option<Hit> {
        let file = files.iter().find(|file| file.path == self.path)?;
        Some(Hit {
            path: self.path.to_owned(),
            start_line: self.start,
            end_line: self.end,
            score: 0.0,
            text: file.lines.get(self.start - 1..self.end)?.join("\n"),
        })
    }
}

pub(crate) fn routines(files: &[SourceFile]) -> Result<Vec<Routine<'_>>> {
    let (Some(container), Some(routine)) = (CONTAINER.as_ref(), ROUTINE.as_ref()) else {
        return Err(Error::new(
            ErrorCode::Internal,
            "invalid routine detection pattern",
        ));
    };
    let mut out = Vec::new();
    for file in files {
        let Some((_, extension)) = file.path.rsplit_once('.') else {
            continue;
        };
        if !matches!(extension, "ts" | "tsx" | "js" | "jsx" | "mjs" | "rs") {
            continue;
        }
        let mut owner = None;
        for (i, line) in file.lines.iter().enumerate() {
            let trimmed = line.trim_start();
            let indent = line.len() - trimmed.len();
            if trimmed.starts_with('}') && owner.is_some_and(|(level, _)| indent <= level) {
                owner = None;
            }
            if !trimmed.trim_end().ends_with('{') {
                continue;
            }
            if let Some(name) = container.captures(trimmed).and_then(|c| c.get(1)) {
                owner = Some((indent, name.as_str()));
                continue;
            }
            let Some(c) = routine.captures(trimmed) else {
                continue;
            };
            let Some(name) = c.get(2).map(|m| m.as_str()) else {
                continue;
            };
            if matches!(
                name,
                "if" | "while" | "for" | "switch" | "catch" | "match" | "loop" | "with"
            ) || (c.get(1).is_none() && (extension == "rs" || owner.is_none()))
            {
                continue;
            }
            let tail = &file.lines[i + 1..file.lines.len().min(i + MAX_LINES)];
            let Some(offset) = tail.iter().position(|next| {
                !next.trim().is_empty() && next.len() - next.trim_start().len() <= indent
            }) else {
                continue;
            };
            if !matches!(tail[offset].trim(), "}" | "};") {
                continue;
            }
            out.push(Routine {
                path: &file.path,
                owner: owner.map(|(_, name)| name),
                name,
                start: i + 1,
                end: i + 2 + offset,
            });
        }
    }
    Ok(out)
}

pub(crate) fn named<'a>(routines: &'a [Routine<'a>], text: &str) -> Option<&'a Routine<'a>> {
    let names: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$')
        .filter(|word| word.contains('_') || word.chars().skip(1).any(char::is_uppercase))
        .collect();
    let mut matching = routines.iter().filter(|item| names.contains(&item.name));
    let first = matching.next()?;
    matching.next().is_none().then_some(first)
}
