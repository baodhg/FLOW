use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use ignore::{WalkBuilder, WalkState};
use regex::Regex;
use schemars::JsonSchema;
use serde::Serialize;

use crate::error::{Error, ErrorCode, Result, require};

const MAX_SOURCE_BYTES: u64 = 512 * 1024;
const MAX_DATA_BYTES: u64 = 32 * 1024;
pub const MAX_LISTED_FILES: usize = 20_000;
const GIT_DIR: &str = ".git";
pub const REDACTED: &str = "[redacted]";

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
        | (^|/)\.(envrc|npmrc|netrc|pypirc|pgpass|htpasswd|git-credentials|dockercfg)$
        | (^|/)\.((aws|ssh|gnupg|kube)/|docker/config\.json$)
        | (^|/)id_(rsa|dsa|ecdsa|ed25519)[^/]*$
        | (^|/)(credentials?|secrets?|service[-_]?account[^/]*)\.(json|ya?ml|toml|ini|txt)$",
    )
    .ok()
});
const TOKEN_PATTERN: &str =
    r"(?i)floc_[0-9a-f]{32}|\b(ghp_|gho_|github_pat_|sk-|xox[abp]-|AKIA)[A-Za-z0-9_-]{16,}";
static TOKEN: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(TOKEN_PATTERN).ok());
static SECRET_VALUE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?ix)
        (api[_-]?key|passw(or)?d|secret|(access|auth|refresh)[_-]?token)["']?\s*[:=]\s*["'][^"'\s]{{8,}}["']
        | ^\s*api[_-]?key\s*=\s*[A-Za-z0-9_./+=-]{{8,}}
        | {TOKEN_PATTERN}
        | ://[^/\s:@]+:[^/\s:@]+@"#,
    ))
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
static SENTENCE_SECRET: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
        (?P<label>[\w.-]*(?:api[_-]?key|passw(?:or)?d|secret|token)[\w.-]*|mật\s+khẩu)
        (?P<mark>\s*[:=]\s*)
        (?P<value>[^\s"'`$<{\#][^\s"'`]{7,})"#,
    )
    .ok()
});
static KEY_BODY: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^\W*[A-Za-z0-9+/]{60,}={0,2}(\\n)?\W*$").ok());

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

impl fmt::Display for SkipReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

#[derive(Debug, Serialize)]
pub struct FolderListing {
    pub entries: Vec<FolderEntry>,
    pub omitted: usize,
}

#[derive(Debug, Serialize)]
pub struct FolderEntry {
    pub name: String,
    pub is_folder: bool,
    pub skipped: Option<SkipReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OmitReason {
    Ignored,
    NotRegular,
    NestedRepository,
    #[serde(untagged)]
    Skipped(SkipReason),
}

#[derive(Debug, Default, Serialize)]
pub struct FileList {
    pub paths: Vec<String>,
    pub omitted: BTreeMap<OmitReason, usize>,
    pub capped: usize,
}

#[derive(Debug)]
pub struct Workspace {
    pub files: Vec<SourceFile>,
    pub skipped: BTreeMap<SkipReason, usize>,
    pub redacted_lines: usize,
    pub redacted_lines_exact: bool,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            skipped: BTreeMap::new(),
            redacted_lines: 0,
            redacted_lines_exact: true,
        }
    }
}

impl Workspace {
    pub fn scan(root: &Path) -> Result<Self> {
        let workspace = Self::walk(root, false, true, || false, |_| {})?;
        require(
            !workspace
                .files
                .iter()
                .any(|file| file.path.chars().any(is_display_control)),
            ErrorCode::WorkspaceUnreadable,
            || "source path contains a control character or Unicode separator".to_owned(),
        )?;
        Ok(workspace)
    }

    pub fn scan_with(
        root: &Path,
        cancelled: impl Fn() -> bool + Send + Sync,
        on_file: impl Fn(&SourceFile) + Send + Sync,
    ) -> Result<Self> {
        Self::walk(root, false, true, cancelled, on_file)
    }

    pub fn scan_exact(root: &Path) -> Result<Self> {
        Self::walk(root, false, false, || false, |_| {})
    }

    pub fn scan_exact_with(
        root: &Path,
        cancelled: impl Fn() -> bool + Send + Sync,
        on_file: impl Fn(&SourceFile) + Send + Sync,
    ) -> Result<Self> {
        Self::walk(root, false, false, cancelled, on_file)
    }

    pub fn scan_repository(root: &Path) -> Result<Self> {
        Self::walk(root, true, true, || false, |_| {})
    }

    pub fn scan_repository_with(
        root: &Path,
        cancelled: impl Fn() -> bool + Send + Sync,
        on_file: impl Fn(&SourceFile) + Send + Sync,
    ) -> Result<Self> {
        Self::walk(root, true, true, cancelled, on_file)
    }

    pub fn join(&mut self, other: Self) {
        self.files.extend(other.files);
        self.redacted_lines += other.redacted_lines;
        self.redacted_lines_exact &= other.redacted_lines_exact;
        for (reason, count) in other.skipped {
            *self.skipped.entry(reason).or_default() += count;
        }
    }

    fn walk(
        root: &Path,
        stops_at_repositories: bool,
        redact_lines: bool,
        cancelled: impl Fn() -> bool + Send + Sync,
        on_file: impl Fn(&SourceFile) + Send + Sync,
    ) -> Result<Self> {
        let root = open_root(root)?;
        let workspace = std::sync::Arc::new(std::sync::Mutex::new(Self::default()));
        let invalid_path = std::sync::atomic::AtomicBool::new(false);
        let excluded = workspace.clone();
        let entries = walker(&root)
            .filter_entry(move |entry| {
                if stops_at_repositories
                    && entry.depth() > 0
                    && entry.file_type().is_some_and(|kind| kind.is_dir())
                    && entry.path().join(GIT_DIR).try_exists().unwrap_or(true)
                {
                    excluded
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .skip(SkipReason::Hidden);
                    return false;
                }
                let parent = entry.path().parent().and_then(Path::file_name);
                let name = entry.file_name().to_string_lossy();
                name != GIT_DIR
                    && (entry.depth() < 2
                        || !parent.is_some_and(|name| is_closed_dir(&name.to_string_lossy())))
            })
            .build_parallel();
        entries.run(|| {
            let root = root.clone();
            let workspace = workspace.clone();
            let invalid_path = &invalid_path;
            let cancelled = &cancelled;
            let on_file = &on_file;
            Box::new(move |entry| {
                if cancelled() {
                    return WalkState::Quit;
                }
                let Ok(entry) = entry else {
                    workspace
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .skip(SkipReason::Unreadable);
                    return WalkState::Continue;
                };
                let name = entry.file_name().to_string_lossy();
                let kind = entry.file_type();
                if entry.depth() == 0 || name == GIT_DIR {
                    return WalkState::Continue;
                }
                if kind.is_some_and(|kind| kind.is_dir()) {
                    if is_hidden(&name) {
                        workspace
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .skip(SkipReason::Hidden);
                    } else if is_closed_dir(&name) {
                        workspace
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .skip(SkipReason::BuildDirectory);
                    }
                    return WalkState::Continue;
                }
                if !kind.is_some_and(|kind| kind.is_file()) {
                    return WalkState::Continue;
                }
                let relative = entry
                    .path()
                    .strip_prefix(&root)
                    .unwrap_or(entry.path())
                    .to_string_lossy()
                    .replace('\\', "/");
                if root.join(&relative) != entry.path() {
                    invalid_path.store(true, std::sync::atomic::Ordering::Relaxed);
                    return WalkState::Quit;
                }
                let outcome = read_source(entry.path(), &relative, redact_lines);
                let mut workspace = workspace
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                match outcome {
                    Ok((file, redacted)) => {
                        on_file(&file);
                        workspace.redacted_lines += redacted;
                        workspace.files.push(file);
                    }
                    Err(reason) => workspace.skip(reason),
                }
                WalkState::Continue
            })
        });
        require(
            !invalid_path.load(std::sync::atomic::Ordering::Relaxed),
            ErrorCode::WorkspaceUnreadable,
            || "a source path cannot be represented exactly".to_owned(),
        )?;
        let mut workspace = std::sync::Arc::try_unwrap(workspace)
            .unwrap_or_else(|_| unreachable!())
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        workspace.redacted_lines_exact = redact_lines;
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

pub fn safe_source_label(label: &str) -> bool {
    !label.chars().any(is_display_control) && redact_harness(label).1 == 0
}

pub(crate) fn is_display_control(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

fn open_root(root: &Path) -> Result<PathBuf> {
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
            && TOKEN.is_some()
            && SHELL_REFERENCE.is_some()
            && SHELL_METADATA.is_some()
            && SHELL_SECRET.is_some()
            && UNQUOTED_SECRET.is_some()
            && KEY_BODY.is_some(),
        ErrorCode::Internal,
        || "secret filters failed to compile".to_owned(),
    )?;
    Ok(root)
}

fn walker(root: &Path) -> WalkBuilder {
    let mut builder = WalkBuilder::new(root);
    builder.require_git(false).follow_links(false).hidden(false);
    builder
}

const OUTSIDE: &str = "is outside the workspace";

pub fn read_file(root: &Path, path: &str) -> Result<(SourceFile, usize)> {
    checked_source(root, path).map(|(file, count, _)| (file, count))
}

pub fn read_snapshot(root: &Path, path: &str) -> Result<String> {
    let root = open_root(root)?;
    let (target, names) = resolve_inside(&root, path, OUTSIDE)?;
    let relative = names.join("/");
    let skipped = |reason: SkipReason| refuse(path, &format!("is not read by FLOW: {reason}"));
    if edit_skip_reason(&relative).is_some() {
        return Err(skipped(SkipReason::SecretPath));
    }
    if !target.is_file() {
        return Err(refuse(path, "is not a file"));
    }
    if !is_listed(&root, &target) {
        return Err(refuse(path, "is ignored by the repository"));
    }
    let text = read_text(&target, MAX_SOURCE_BYTES).map_err(skipped)?;
    let extension = relative.rsplit_once('.').map_or("", |(_, found)| found);
    let (_, count) =
        redact_with_shell(&text, is_config_path(&relative), is_shell(extension, &text));
    if count != 0 {
        return Err(refuse(path, "contains redacted lines"));
    }
    Ok(text)
}

fn checked_source(root: &Path, path: &str) -> Result<(SourceFile, usize, String)> {
    let root = open_root(root)?;
    let (target, names) = resolve_inside(&root, path, OUTSIDE)?;
    let refuse = |why: &str| refuse(path, why);
    let skipped = |reason: SkipReason| refuse(&format!("is not read by FLOW: {reason}"));
    let folders = names.split_last().map_or(&[][..], |(_, folders)| folders);
    for folder in folders {
        if is_hidden(folder) {
            return Err(skipped(SkipReason::Hidden));
        }
        if is_closed_dir(folder) {
            return Err(skipped(SkipReason::BuildDirectory));
        }
    }
    if !target.is_file() {
        return Err(refuse("is not a file"));
    }
    if !is_listed(&root, &target) {
        return Err(refuse("is ignored by the repository"));
    }
    source_text(&target, &names.join("/"), true).map_err(skipped)
}

pub fn open_folder(root: &Path, path: &str) -> Result<PathBuf> {
    let root = open_root(root)?;
    if path == "." {
        return Ok(root);
    }
    folder_inside(&root, path, OUTSIDE)
}

pub fn locate_folder(root: &Path, path: &str) -> Result<PathBuf> {
    let root = open_root(root)?;
    if path.is_empty() {
        return Ok(root);
    }
    folder_inside(
        &root,
        path,
        "is outside the opened folder; open that folder to work in it",
    )
}

fn folder_inside(root: &Path, path: &str, outside: &str) -> Result<PathBuf> {
    let (target, _) = resolve_inside(root, path, outside)?;
    if !target.is_dir() {
        return Err(refuse(path, "is not a folder"));
    }
    Ok(target)
}

fn resolve_inside(root: &Path, path: &str, outside: &str) -> Result<(PathBuf, Vec<String>)> {
    let mut target = root.to_owned();
    let mut names = Vec::new();
    for component in Path::new(path).components() {
        let Component::Normal(name) = component else {
            return Err(refuse(path, outside));
        };
        target.push(name);
        names.push(name.to_string_lossy().into_owned());
        let kind = fs::symlink_metadata(&target)
            .map_err(|error| {
                refuse(path, "is no such file or folder in the workspace").caused_by(error)
            })?
            .file_type();
        if kind.is_symlink() {
            return Err(refuse(path, "goes through a symbolic link"));
        }
    }
    if names.is_empty() {
        return Err(refuse(path, outside));
    }
    Ok((target, names))
}

fn refuse(path: &str, why: &str) -> Error {
    Error::new(ErrorCode::InvalidArgument, format!("{path:?} {why}"))
}

pub fn list_folder(root: &Path, path: &str) -> Result<FolderListing> {
    let (target, names) = listable_folder(root, path)?;
    let unreadable = |error| refuse(path, "cannot be read").caused_by(error);
    let present = fs::read_dir(&target)
        .map_err(unreadable)?
        .filter(|entry| {
            entry
                .as_ref()
                .is_ok_and(|entry| entry.file_name() != GIT_DIR)
        })
        .count();
    let mut entries: Vec<FolderEntry> = walker(&target)
        .max_depth(Some(1))
        .build()
        .flatten()
        .filter(|entry| entry.depth() == 1 && entry.file_name() != GIT_DIR)
        .filter_map(|entry| {
            let kind = entry.file_type()?;
            if !kind.is_dir() && !kind.is_file() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = names
                .iter()
                .chain([&name])
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("/");
            let skipped = if kind.is_dir() {
                folder_skip_reason(&name)
            } else {
                name_skip_reason(&relative)
            };
            Some(FolderEntry {
                name,
                is_folder: kind.is_dir(),
                skipped,
            })
        })
        .collect();
    entries.sort_by_cached_key(|entry| {
        (
            !entry.is_folder,
            entry.name.to_lowercase(),
            entry.name.clone(),
        )
    });
    let omitted = present.saturating_sub(entries.len());
    Ok(FolderListing { entries, omitted })
}

fn listable_folder(root: &Path, path: &str) -> Result<(PathBuf, Vec<String>)> {
    let root = open_root(root)?;
    let (target, names) = if path.is_empty() || path == "." {
        (root, Vec::new())
    } else {
        resolve_inside(&root, path, OUTSIDE)?
    };
    if let Some(reason) = names.iter().find_map(|name| folder_skip_reason(name)) {
        return Err(refuse(path, &format!("is not read by FLOW: {reason}")));
    }
    if !target.is_dir() {
        return Err(refuse(path, "is not a folder"));
    }
    Ok((target, names))
}

struct FolderContents {
    entries: usize,
    is_repository: bool,
}

fn folder_contents(folder: &Path) -> std::io::Result<FolderContents> {
    let mut contents = FolderContents {
        entries: 0,
        is_repository: false,
    };
    for entry in fs::read_dir(folder)? {
        if entry?.file_name() == GIT_DIR {
            contents.is_repository = true;
        } else {
            contents.entries += 1;
        }
    }
    Ok(contents)
}

#[derive(Default)]
struct FileTally {
    list: FileList,
    present: usize,
    walked: usize,
}

impl FileTally {
    fn omit(&mut self, reason: OmitReason) {
        *self.list.omitted.entry(reason).or_default() += 1;
    }

    fn finish(self) -> FileList {
        let mut list = self.list;
        let ignored = self.present.saturating_sub(self.walked);
        if ignored > 0 {
            list.omitted.insert(OmitReason::Ignored, ignored);
        }
        list.capped = list.paths.len().saturating_sub(MAX_LISTED_FILES);
        list.paths.sort_unstable();
        list.paths.truncate(MAX_LISTED_FILES);
        list
    }
}

pub fn list_files(root: &Path, path: &str) -> Result<FileList> {
    let (folder, _) = listable_folder(root, path)?;
    let top = folder_contents(&folder)
        .map_err(|error| refuse(path, "cannot be read").caused_by(error))?;
    let tally = Mutex::new(FileTally {
        present: top.entries,
        ..FileTally::default()
    });
    let entries = walker(&folder)
        .filter_entry(|entry| entry.file_name() != GIT_DIR)
        .build_parallel();
    entries.run(|| {
        Box::new(|entry| {
            let lock = || tally.lock().unwrap_or_else(PoisonError::into_inner);
            let Ok(entry) = entry else {
                lock().omit(OmitReason::Skipped(SkipReason::Unreadable));
                return WalkState::Continue;
            };
            if entry.depth() == 0 {
                return WalkState::Continue;
            }
            let kind = entry.file_type();
            if kind.is_some_and(|kind| kind.is_dir()) {
                let found = match folder_skip_reason(&entry.file_name().to_string_lossy()) {
                    Some(reason) => Err(OmitReason::Skipped(reason)),
                    None => match folder_contents(entry.path()) {
                        Ok(contents) if contents.is_repository => Err(OmitReason::NestedRepository),
                        Ok(contents) => Ok(contents.entries),
                        Err(_) => Err(OmitReason::Skipped(SkipReason::Unreadable)),
                    },
                };
                let mut tally = lock();
                tally.walked += 1;
                return match found {
                    Ok(entries) => {
                        tally.present += entries;
                        WalkState::Continue
                    }
                    Err(reason) => {
                        tally.omit(reason);
                        WalkState::Skip
                    }
                };
            }
            let inside = entry.path().strip_prefix(&folder).unwrap_or(entry.path());
            let relative = inside.to_string_lossy().replace('\\', "/");
            let reason = if kind.is_some_and(|kind| kind.is_file()) {
                name_skip_reason(&relative).map(OmitReason::Skipped)
            } else {
                Some(OmitReason::NotRegular)
            };
            let mut tally = lock();
            tally.walked += 1;
            match reason {
                Some(reason) => tally.omit(reason),
                None => tally.list.paths.push(relative),
            }
            WalkState::Continue
        })
    });
    Ok(tally
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .finish())
}

fn is_listed(root: &Path, target: &Path) -> bool {
    let wanted = target.to_owned();
    walker(root)
        .filter_entry(move |entry| wanted.starts_with(entry.path()))
        .build()
        .flatten()
        .any(|entry| entry.path() == target)
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

fn folder_skip_reason(name: &str) -> Option<SkipReason> {
    if is_hidden(name) {
        return Some(SkipReason::Hidden);
    }
    is_closed_dir(name).then_some(SkipReason::BuildDirectory)
}

fn name_skip_reason(relative: &str) -> Option<SkipReason> {
    if is_sensitive_path(relative) {
        return Some(SkipReason::SecretPath);
    }
    let lower = relative.to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if is_hidden(name) {
        return Some(SkipReason::Hidden);
    }
    (LOCK_FILES.contains(&name) || name.contains(".min.")).then_some(SkipReason::LockOrMinified)
}

fn is_closed_dir(name: &str) -> bool {
    is_hidden(name) || BUILD_DIRS.contains(&name)
}

pub fn is_sensitive_path(relative: &str) -> bool {
    SECRET_PATH
        .as_ref()
        .is_none_or(|pattern| pattern.is_match(&relative.to_lowercase()))
}

pub fn secret_skip_reason(relative: &str) -> Option<&'static str> {
    is_sensitive_path(relative).then_some("sensitive_path")
}

pub fn edit_skip_reason(relative: &str) -> Option<&'static str> {
    let is_git = relative
        .split('/')
        .any(|name| name.eq_ignore_ascii_case(".git"));
    secret_skip_reason(relative).or(is_git.then_some("git_directory"))
}

pub fn diff_skip_reason(relative: &str) -> Option<&'static str> {
    let lower = relative.to_lowercase();
    if let Some(reason) = secret_skip_reason(&lower) {
        return Some(reason);
    }
    if lower.split('/').any(is_hidden) {
        return Some("hidden");
    }
    if lower.split('/').any(is_closed_dir) {
        return Some("build_directory");
    }
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if LOCK_FILES.contains(&name) || name.contains(".min.") {
        return Some("lock_or_minified");
    }
    None
}

fn read_source(
    path: &Path,
    relative: &str,
    redact_lines: bool,
) -> std::result::Result<(SourceFile, usize), SkipReason> {
    source_text(path, relative, redact_lines).map(|(file, count, _)| (file, count))
}

fn source_text(
    path: &Path,
    relative: &str,
    redact_lines: bool,
) -> std::result::Result<(SourceFile, usize, String), SkipReason> {
    let lower = relative.to_lowercase();
    if let Some(reason) = name_skip_reason(relative) {
        return Err(reason);
    }
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    let limit = if DATA_EXTENSIONS.contains(&extension) {
        MAX_DATA_BYTES
    } else {
        MAX_SOURCE_BYTES
    };
    let text = read_text(path, limit)?;
    let (lines, redacted) = if redact_lines {
        redact_with_shell(&text, is_config_path(relative), is_shell(extension, &text))
    } else {
        (text.lines().map(str::to_owned).collect(), 0)
    };
    Ok((
        SourceFile {
            path: relative.to_owned(),
            lines,
        },
        redacted,
        text,
    ))
}

pub fn read_new_text(path: &Path) -> std::result::Result<String, SkipReason> {
    read_text(path, MAX_SOURCE_BYTES)
}

pub fn read_text(path: &Path, limit: u64) -> std::result::Result<String, SkipReason> {
    let size = fs::metadata(path)
        .map_err(|_| SkipReason::Unreadable)?
        .len();
    if size > limit {
        return Err(SkipReason::TooLarge);
    }
    let mut probe = [0; 8192];
    let mut source = fs::File::open(path).map_err(|_| SkipReason::Unreadable)?;
    let read = source
        .read(&mut probe)
        .map_err(|_| SkipReason::Unreadable)?;
    if probe[..read].contains(&0) {
        return Err(SkipReason::NotText);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or_default());
    bytes.extend_from_slice(&probe[..read]);
    source
        .read_to_end(&mut bytes)
        .map_err(|_| SkipReason::Unreadable)?;
    String::from_utf8(bytes).map_err(|_| SkipReason::NotText)
}

pub fn is_config_path(relative: &str) -> bool {
    let lower = relative.to_lowercase();
    lower
        .rsplit_once('.')
        .is_some_and(|(_, extension)| CONFIG_EXTENSIONS.contains(&extension))
}

pub fn secret_lines(fragment: &[&str], is_config: bool) -> Vec<bool> {
    let (safe, _) = redact(&fragment.join("\n"), is_config);
    let mut secret: Vec<bool> = fragment
        .iter()
        .enumerate()
        .map(|(index, line)| {
            safe.get(index).is_some_and(|safe| safe != line)
                || KEY_BODY
                    .as_ref()
                    .is_none_or(|pattern| pattern.is_match(line))
        })
        .collect();
    let first_mark = fragment.iter().position(|line| {
        line.contains("PRIVATE KEY") && (line.contains("-----BEGIN") || line.contains("-----END"))
    });
    if let Some(end) = first_mark
        && !fragment[end].contains("-----BEGIN")
    {
        secret[..=end].fill(true);
    }
    secret
}

pub fn hide_secret_lines(text: &str) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut hidden = 0;
    let shown: Vec<&str> = lines
        .iter()
        .zip(secret_lines(&lines, true))
        .map(|(line, is_secret)| {
            if is_secret || names_secret(line) {
                hidden += 1;
                REDACTED
            } else {
                line
            }
        })
        .collect();
    (shown.join("\n"), hidden)
}

fn names_secret(line: &str) -> bool {
    SENTENCE_SECRET.as_ref().is_none_or(|pattern| {
        pattern.captures_iter(line).any(|found| {
            let value = &found["value"];
            let is_amount = found["label"].to_lowercase().contains("tokens")
                && value
                    .trim_end_matches([',', '.', ';'])
                    .parse::<u64>()
                    .is_ok();
            let is_assigned = &found["mark"] == "=" || value.contains(|c: char| c.is_ascii_digit());
            is_assigned && !is_amount && !value.contains('(')
        })
    })
}

pub fn matching_line_is_secret(relative: &str, line: &str) -> bool {
    let lower = relative.to_lowercase();
    let extension = lower
        .rsplit_once('.')
        .map_or("", |(_, extension)| extension);
    redact(line, CONFIG_EXTENSIONS.contains(&extension))
        .0
        .first()
        .is_some_and(|redacted| redacted == REDACTED)
}

pub fn redact(text: &str, is_config: bool) -> (Vec<String>, usize) {
    redact_with_shell(text, is_config, false)
}

fn is_shell(extension: &str, text: &str) -> bool {
    const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "ksh", "dash"];
    SHELLS.contains(&extension)
        || text.lines().next().is_some_and(|line| {
            line.starts_with("#!")
                && line.split_whitespace().any(|word| {
                    word.rsplit('/')
                        .next()
                        .is_some_and(|name| SHELLS.contains(&name))
                })
        })
}

fn redact_with_shell(text: &str, is_config: bool, shell: bool) -> (Vec<String>, usize) {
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
                || (shell && TOKEN.as_ref().is_none_or(|pattern| pattern.is_match(line)))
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
