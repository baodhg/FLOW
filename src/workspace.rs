use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use ignore::WalkBuilder;
use regex::Regex;
use schemars::JsonSchema;
use serde::Serialize;

use crate::error::{Error, ErrorCode, Result, require};

const MAX_SOURCE_BYTES: u64 = 512 * 1024;
const MAX_DATA_BYTES: u64 = 32 * 1024;
const GIT_DIR: &str = ".git";
const REDACTED: &str = "[redacted]";

const BUILD_DIRS: &[&str] = &[
    "node_modules",
    "vendor",
    "target",
    "dist",
    "build",
    "out",
    "coverage",
    "__pycache__",
    "venv",
];
const LOCK_FILES: &[&str] = &[
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "cargo.lock",
    "go.sum",
    "uv.lock",
    "poetry.lock",
];
const CONFIG_EXTENSIONS: &[&str] = &[
    "yaml",
    "yml",
    "toml",
    "ini",
    "conf",
    "cfg",
    "properties",
    "tfvars",
];
const DATA_EXTENSIONS: &[&str] = &["json", "jsonl", "csv", "tsv", "xml", "svg", "txt"];

static SECRET_PATH: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)
        (^|/)[^/]*\.env(\.[^/]*)?(/|$)
        | \.(pem|key|p12|pfx|jks|keystore|tfstate|kdbx)$
        | (^|/)id_(rsa|dsa|ecdsa|ed25519)[^/]*$
        | (^|/)(credentials?|secrets?|service[-_]?account[^/]*)\.(json|ya?ml|toml|ini|txt)$",
    )
    .ok()
});
static SECRET_VALUE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
        (api[_-]?key|passw(or)?d|secret|(access|auth|refresh)[_-]?token)["']?\s*[:=]\s*["'][^"'\s]{8,}["']
        | ^\s*api[_-]?key\s*=\s*[A-Za-z0-9_./+=-]{8,}
        | \b(ghp_|gho_|github_pat_|sk-|xox[abp]-|AKIA)[A-Za-z0-9_-]{16,}
        | ://[^/\s:@]+:[^/\s:@]+@"#,
    )
    .ok()
});
static HARNESS_SECRET: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
        (?P<label>\b(?:[\w.-]*(?:api[_-]?key|passw(?:or)?d|secret|token)[\w.-]*|mật\s+khẩu)
        (?:\*\*|["'])?\s*(?:\+?=|:)\s*)
        (?P<value>"(?:\\.|[^"\\])*"|'[^']*'|[^\s`;,)&|]+)"#,
    )
    .ok()
});

pub(crate) fn redact_harness(text: &str) -> (String, usize) {
    let mut inside_key = false;
    let mut count = 0;
    let lines = text
        .lines()
        .map(|line| {
            let private =
                inside_key || (line.contains("-----BEGIN") && line.contains("PRIVATE KEY"));
            inside_key = private && !line.contains("-----END");
            let cleaned = match (private, HARNESS_SECRET.as_ref(), SECRET_VALUE.as_ref()) {
                (false, Some(fields), Some(tokens)) => {
                    let masked = fields.replace_all(line, |capture: &regex::Captures<'_>| {
                        let label = &capture["label"];
                        let value = &capture["value"];
                        let prose = label.trim_end().ends_with(':')
                            && value.starts_with(char::is_lowercase)
                            && value
                                .chars()
                                .all(|c| c.is_alphabetic() || ".()".contains(c))
                            && capture.get(0).is_some_and(|matched| {
                                matched.start() == 0
                                    && line[matched.end()..].split_whitespace().count() >= 2
                            });
                        if prose
                            || (label.trim().eq_ignore_ascii_case("max_tokens=")
                                && value.parse::<u64>().is_ok())
                        {
                            capture[0].to_owned()
                        } else {
                            format!("{label}{REDACTED}")
                        }
                    });
                    tokens.replace_all(&masked, REDACTED).into_owned()
                }
                _ => REDACTED.to_owned(),
            };
            count += usize::from(cleaned != line);
            cleaned
        })
        .collect::<Vec<_>>();
    (lines.join("\n"), count)
}

static SHELL_REFERENCE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
    \b\w+\+?=(?:
        "\$(?:\w+|\{\w+\}|\([\w./\x20-]+\))"
        | \$(?:\w+|\{\w+\}|\([\w./\x20-]+\))
        | `[\w./\x20-]+`
    ) (?:$|[\s;|&)])"#,
    )
    .ok()
});
static SHELL_METADATA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:(?:max_tokens|token_count)=\d+|token_file=/[\w./-]+|secret_name=[\w.-]+)(?:$|[\s;|&)])").ok()
});
static SHELL_SECRET: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:^|\W)\w*(?:api[_-]?key|passw(?:or)?d|secret|token)\w*\+?=[^\s;]"#).ok()
});
static UNQUOTED_SECRET: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
        ^[\s-]*[\w.-]*(api[_-]?key|passw(or)?d|secret|token)[\w.-]*\s*[:=]\s*[^\s"'$<{\#][^\s]{7,}"#,
    )
    .ok()
});

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceFile {
    pub path: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    SecretPath,
    Hidden,
    BuildDirectory,
    LockOrMinified,
    TooLarge,
    NotText,
    Unreadable,
}

#[derive(Debug, Default)]
pub struct Workspace {
    pub files: Vec<SourceFile>,
    pub skipped: BTreeMap<SkipReason, usize>,
    pub redacted_lines: usize,
}

impl Workspace {
    pub fn scan(root: &Path) -> Result<Self> {
        let root = root.canonicalize().map_err(|error| {
            let message = format!("cannot open workspace {}", root.display());
            Error::new(ErrorCode::WorkspaceUnreadable, message).caused_by(error)
        })?;
        require(root.is_dir(), ErrorCode::WorkspaceUnreadable, || {
            format!("workspace {} is not a directory", root.display())
        })?;
        require(
            SECRET_PATH.is_some()
                && SECRET_VALUE.is_some()
                && SHELL_REFERENCE.is_some()
                && SHELL_METADATA.is_some()
                && SHELL_SECRET.is_some()
                && UNQUOTED_SECRET.is_some(),
            ErrorCode::Internal,
            || "secret filters failed to compile".to_owned(),
        )?;
        let mut workspace = Self::default();
        let walker = WalkBuilder::new(&root)
            .require_git(false)
            .follow_links(false)
            .hidden(false)
            .filter_entry(|entry| {
                let parent = entry.path().parent().and_then(Path::file_name);
                entry.depth() < 2
                    || !parent.is_some_and(|name| is_closed_dir(&name.to_string_lossy()))
            })
            .build();
        for entry in walker {
            let Ok(entry) = entry else {
                workspace.skip(SkipReason::Unreadable);
                continue;
            };
            let name = entry.file_name().to_string_lossy();
            let kind = entry.file_type();
            if entry.depth() == 0 || name == GIT_DIR {
                continue;
            }
            if kind.is_some_and(|kind| kind.is_dir()) {
                if is_hidden(&name) {
                    workspace.skip(SkipReason::Hidden);
                } else if is_closed_dir(&name) {
                    workspace.skip(SkipReason::BuildDirectory);
                }
                continue;
            }
            if !kind.is_some_and(|kind| kind.is_file()) {
                continue;
            }
            let relative = entry
                .path()
                .strip_prefix(&root)
                .unwrap_or(entry.path())
                .to_string_lossy()
                .replace('\\', "/");
            match read_source(entry.path(), &relative) {
                Ok((file, redacted)) => {
                    require(
                        !file.path.chars().any(is_display_control),
                        ErrorCode::WorkspaceUnreadable,
                        || {
                            "source path contains a control character or Unicode separator"
                                .to_owned()
                        },
                    )?;
                    workspace.redacted_lines += redacted;
                    workspace.files.push(file);
                }
                Err(reason) => workspace.skip(reason),
            }
        }
        workspace.files.sort_by(|a, b| a.path.cmp(&b.path));
        tracing::info!(
            files = workspace.files.len(),
            skipped = workspace.skipped.values().sum::<usize>(),
            redacted_lines = workspace.redacted_lines,
            "scanned workspace"
        );
        Ok(workspace)
    }

    fn skip(&mut self, reason: SkipReason) {
        *self.skipped.entry(reason).or_default() += 1;
    }
}

pub(crate) fn is_display_control(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

fn is_closed_dir(name: &str) -> bool {
    is_hidden(name) || BUILD_DIRS.contains(&name)
}

fn read_source(
    path: &Path,
    relative: &str,
) -> std::result::Result<(SourceFile, usize), SkipReason> {
    let lower = relative.to_lowercase();
    if SECRET_PATH
        .as_ref()
        .is_none_or(|pattern| pattern.is_match(&lower))
    {
        return Err(SkipReason::SecretPath);
    }
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if is_hidden(name) {
        return Err(SkipReason::Hidden);
    }
    if LOCK_FILES.contains(&name) || name.contains(".min.") {
        return Err(SkipReason::LockOrMinified);
    }
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    let limit = if DATA_EXTENSIONS.contains(&extension) {
        MAX_DATA_BYTES
    } else {
        MAX_SOURCE_BYTES
    };
    let size = fs::metadata(path)
        .map_err(|_| SkipReason::Unreadable)?
        .len();
    if size > limit {
        return Err(SkipReason::TooLarge);
    }
    let bytes = fs::read(path).map_err(|_| SkipReason::Unreadable)?;
    if bytes.contains(&0) {
        return Err(SkipReason::NotText);
    }
    let text = String::from_utf8(bytes).map_err(|_| SkipReason::NotText)?;
    let shell = matches!(extension, "sh" | "bash" | "zsh" | "ksh" | "dash")
        || text.lines().next().is_some_and(|line| {
            line.starts_with("#!")
                && line.split_whitespace().any(|word| {
                    matches!(
                        word.rsplit('/').next(),
                        Some("sh" | "bash" | "zsh" | "ksh" | "dash")
                    )
                })
        });
    let (lines, redacted) = redact_lines(&text, CONFIG_EXTENSIONS.contains(&extension), shell);
    Ok((
        SourceFile {
            path: relative.to_owned(),
            lines,
        },
        redacted,
    ))
}

pub fn redact(text: &str, is_config: bool) -> (Vec<String>, usize) {
    redact_lines(text, is_config, false)
}

fn redact_lines(text: &str, is_config: bool, shell: bool) -> (Vec<String>, usize) {
    let mut inside_key = false;
    let mut redacted = 0;
    let lines = text
        .lines()
        .map(|line| {
            let key_starts = line.contains("-----BEGIN") && line.contains("PRIVATE KEY");
            let filtered: Option<String> = if shell
                && let (Some(reference), Some(metadata)) =
                    (SHELL_REFERENCE.as_ref(), SHELL_METADATA.as_ref())
            {
                let cleaned = reference.replace_all(line, " ");
                Some(metadata.replace_all(&cleaned, " ").into_owned())
            } else {
                None
            };
            let candidate = filtered.as_deref().unwrap_or(line);
            let secret = inside_key
                || key_starts
                || SECRET_VALUE
                    .as_ref()
                    .is_none_or(|pattern| pattern.is_match(candidate))
                || (shell
                    && SHELL_SECRET
                        .as_ref()
                        .is_none_or(|pattern| pattern.is_match(candidate)))
                || ((is_config || shell)
                    && UNQUOTED_SECRET
                        .as_ref()
                        .is_none_or(|pattern| pattern.is_match(candidate)));
            if key_starts {
                inside_key = true;
            }
            if line.contains("-----END") {
                inside_key = false;
            }
            if secret {
                redacted += 1;
                REDACTED.to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect();
    (lines, redacted)
}
