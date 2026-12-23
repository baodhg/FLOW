use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use ignore::WalkBuilder;
use regex::Regex;
use serde::Serialize;

const MAX_SOURCE_BYTES: u64 = 512 * 1024;
const MAX_DATA_BYTES: u64 = 32 * 1024;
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
        | \b(ghp_|gho_|github_pat_|sk-|xox[abp]-|AKIA)[A-Za-z0-9_-]{16,}
        | ://[^/\s:@]+:[^/\s:@]+@"#,
    )
    .ok()
});
static UNQUOTED_SECRET: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
        ^[\s-]*[\w.-]*(api[_-]?key|passw(or)?d|secret|token)[\w.-]*\s*[:=]\s*[^\s"'$<{\#][^\s]{7,}"#,
    )
    .ok()
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    SecretPath,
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
        let root = root
            .canonicalize()
            .with_context(|| format!("cannot open workspace {}", root.display()))?;
        ensure!(
            root.is_dir(),
            "workspace {} is not a directory",
            root.display()
        );
        ensure!(
            SECRET_PATH.is_some() && SECRET_VALUE.is_some() && UNQUOTED_SECRET.is_some(),
            "secret filters failed to compile"
        );
        let mut workspace = Self::default();
        let walker = WalkBuilder::new(&root)
            .require_git(false)
            .follow_links(false)
            .filter_entry(|entry| {
                entry.depth() == 0
                    || !entry.file_type().is_some_and(|kind| kind.is_dir())
                    || !is_build_dir(&entry.file_name().to_string_lossy())
            })
            .build();
        for entry in walker {
            let Ok(entry) = entry else {
                workspace.skip(SkipReason::Unreadable);
                continue;
            };
            if !entry.file_type().is_some_and(|kind| kind.is_file()) {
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
                    workspace.redacted_lines += redacted;
                    workspace.files.push(file);
                }
                Err(reason) => workspace.skip(reason),
            }
        }
        workspace.files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(workspace)
    }

    fn skip(&mut self, reason: SkipReason) {
        *self.skipped.entry(reason).or_default() += 1;
    }
}

fn is_build_dir(name: &str) -> bool {
    BUILD_DIRS.contains(&name)
}

fn read_source(path: &Path, relative: &str) -> Result<(SourceFile, usize), SkipReason> {
    let lower = relative.to_lowercase();
    if SECRET_PATH
        .as_ref()
        .is_none_or(|pattern| pattern.is_match(&lower))
    {
        return Err(SkipReason::SecretPath);
    }
    let name = lower.rsplit('/').next().unwrap_or(&lower);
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
    let (lines, redacted) = redact(&text, CONFIG_EXTENSIONS.contains(&extension));
    Ok((
        SourceFile {
            path: relative.to_owned(),
            lines,
        },
        redacted,
    ))
}

fn redact(text: &str, is_config: bool) -> (Vec<String>, usize) {
    let mut inside_key = false;
    let mut redacted = 0;
    let lines = text
        .lines()
        .map(|line| {
            let key_starts = line.contains("-----BEGIN") && line.contains("PRIVATE KEY");
            let secret = inside_key
                || key_starts
                || SECRET_VALUE
                    .as_ref()
                    .is_none_or(|pattern| pattern.is_match(line))
                || (is_config
                    && UNQUOTED_SECRET
                        .as_ref()
                        .is_none_or(|pattern| pattern.is_match(line)));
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
