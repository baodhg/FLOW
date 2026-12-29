use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::workspace::{REDACTED, hide_secret_lines};

const MAX_LINES: usize = 2000;
const LINES_AFTER_ERROR: usize = 200;
const MAX_CHARACTERS: usize = 4000;

static TIME: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^\d{4}-\d\d-\d\dT[\d:.]+Z ?").ok());
static UNSEEN: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[^\[\]]|[\p{Cc}&&[^\t]]|[\p{Cf}&&[^\x{200c}\x{200d}]]",
    )
    .ok()
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    Text,
    Group,
    Warning,
    Error,
    Redacted,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LogLine {
    pub kind: LogKind,
    pub text: String,
    pub omitted: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CheckLog {
    pub lines: Vec<LogLine>,
    pub omitted_before: usize,
    pub omitted_after: usize,
}

impl CheckLog {
    pub fn read(bytes: &[u8]) -> Self {
        let text = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        let text = text.trim_start_matches('\u{feff}');
        let text = text.strip_suffix('\n').unwrap_or(text);
        let (kinds, lines): (Vec<_>, Vec<_>) = text
            .split(['\n', '\r'])
            .map(marked)
            .filter(|(_, line)| !line.starts_with("##[endgroup]"))
            .unzip();
        let failed = kinds.iter().rposition(|kind| *kind == LogKind::Error);
        let end = failed.map_or(lines.len(), |at| {
            lines.len().min(at + 1 + LINES_AFTER_ERROR)
        });
        let start = end.saturating_sub(MAX_LINES);
        let (safe, _) = hide_secret_lines(&lines[start..end].join("\n"));
        let lines_shown = kinds[start..end]
            .iter()
            .zip(safe.split('\n').chain(std::iter::repeat("")))
            .map(|(kind, text)| shown(*kind, text));
        Self {
            lines: lines_shown.collect(),
            omitted_before: start,
            omitted_after: lines.len() - end,
        }
    }
}

fn marked(line: &str) -> (LogKind, String) {
    let line = replaced(&TIME, line);
    let line = replaced(&UNSEEN, &line);
    let markers = [
        ("##[group]", LogKind::Group),
        ("##[warning]", LogKind::Warning),
        ("##[error]", LogKind::Error),
    ];
    for (marker, kind) in markers {
        if let Some(rest) = line.strip_prefix(marker) {
            return (kind, rest.to_owned());
        }
    }
    (LogKind::Text, line)
}

fn replaced(pattern: &LazyLock<Option<Regex>>, line: &str) -> String {
    pattern.as_ref().map_or_else(
        || line.to_owned(),
        |pattern| pattern.replace_all(line, "").into_owned(),
    )
}

fn shown(kind: LogKind, text: &str) -> LogLine {
    if text == REDACTED {
        return LogLine {
            kind: LogKind::Redacted,
            text: String::new(),
            omitted: 0,
        };
    }
    let kept: String = text.chars().take(MAX_CHARACTERS).collect();
    LogLine {
        kind,
        omitted: text.chars().count() - kept.chars().count(),
        text: kept,
    }
}
