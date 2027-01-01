use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, ErrorCode, Result, require};
use crate::exposed_secrets::{ExposedSecret, exposed_secrets};
use crate::git::{DiffReport, checked_out_branch, diff_between, read, read_over};
use crate::git_index::{PATIENCE, PrivateIndex, RETRY, over};
use crate::process::{EMPTY_TREE, MAX_ANSWER_BYTES, read_git_as_user, run_git_as_user};

pub(crate) const LOCAL_LIMIT: Duration = Duration::from_secs(30);
pub(crate) const HOOK_LIMIT: Duration = Duration::from_secs(600);
const MAX_ASIDE_NAME: usize = 200;
const MARKER_SIZE: usize = 7;
const READINGS: usize = 3;
const READING_PATIENCE: Duration = Duration::from_secs(1);
const MAX_REASON_BYTES: usize = 8 * 1024;
const MAX_PATCH_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pending {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

#[derive(Clone, Debug, Serialize)]
pub struct Changes {
    pub branch: Option<String>,
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub is_pushed: bool,
    pub pending: Option<Pending>,
    pub rebasing: Option<String>,
    pub conflicts: Vec<String>,
    pub staged_revision: Option<String>,
    pub staged: DiffReport,
    pub unstaged: DiffReport,
    pub stamps: BTreeMap<String, String>,
    pub secrets: Vec<ExposedSecret>,
    pub is_settled: bool,
}

type NumberedLines = BTreeSet<(usize, String)>;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Lines {
    pub removed: NumberedLines,
    pub added: NumberedLines,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Pick {
    pub path: String,
    pub old_path: Option<String>,
    pub seen: Option<String>,
    pub lines: Option<Lines>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Discarded {
    pub path: String,
    before: Option<Kept>,
    after: Option<String>,
    conflicted_at: Option<String>,
}

#[derive(Debug)]
pub struct Unrestored {
    pub files: Vec<(Discarded, Error)>,
}

impl fmt::Display for Unrestored {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reasons = self.files.iter().map(|(_, error)| error.to_string());
        formatter.write_str(&reasons.collect::<Vec<_>>().join("; "))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Kept {
    blob: String,
    executable: bool,
}

pub struct Writer<'a> {
    pub(crate) top: PathBuf,
    environment: &'a [(&'a str, &'a str)],
}

enum Content {
    File { text: Vec<u8>, mode: u32 },
    Link(PathBuf),
}

pub(crate) enum Replacement {
    Text(Vec<u8>),
    Stage(u8),
    Absent,
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Forward,
    Reverse,
}

pub fn changes(worktree: &Path) -> Result<Changes> {
    let top = top_of(worktree)?;
    let index = read(
        &top,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    )?;
    let index = Path::new(index.trim_end_matches('\n'));
    let started = Instant::now();
    let mut before = Listing::read(&top, index)?;
    retry_snapshot(
        || {
            let place = placement(&before.entries);
            let found = changes_at(worktree, &before, &place);
            let after = Listing::read(&top, index)?;
            let same_index = before.index == after.index && after.index == index_stamp(index)?;
            let is_settled = same_index && after == before;
            let latest = placement(&after.entries);
            let same_staged = same_index
                && place.head == latest.head
                && place.branch == latest.branch
                && before.pending == after.pending
                && latest.conflicts.is_empty();
            before = after;
            let found = found.map(|found| Changes {
                is_settled,
                staged_revision: found.staged_revision.filter(|_| same_staged),
                ..found
            });
            Ok((found, is_settled))
        },
        || started.elapsed(),
    )?
}

fn retry_snapshot<T>(
    mut read: impl FnMut() -> Result<(T, bool)>,
    elapsed: impl Fn() -> Duration,
) -> Result<T> {
    let mut attempt = 1;
    loop {
        let (found, is_settled) = read()?;
        if is_settled || attempt == READINGS || elapsed() > READING_PATIENCE {
            return Ok(found);
        }
        attempt += 1;
    }
}

fn changes_at(worktree: &Path, listing: &Listing, place: &Placement) -> Result<Changes> {
    thread::scope(|scope| {
        let staged = scope.spawn(|| {
            let head = place.head.as_deref().unwrap_or(EMPTY_TREE);
            let revision = revision_at(worktree, None, &format!("{head}\n"))?;
            let sides = ["--cached", head];
            Result::Ok((
                revision,
                diff_between(worktree, "HEAD", "HEAD", &sides, false)?,
            ))
        });
        let unstaged = scope.spawn(|| diff_between(worktree, "index", "index", &[], true));
        let secrets = scope.spawn(|| exposed_secrets(worktree));
        let is_pushed = is_pushed(worktree)?;
        let rebasing = rebased_branch(worktree);
        let (revision, staged) = finish(staged)?;
        Ok(Changes {
            is_pushed,
            pending: listing.pending,
            rebasing,
            staged_revision: place.conflicts.is_empty().then_some(revision),
            staged,
            unstaged: finish(unstaged)?,
            stamps: listing.unstaged_stamps(),
            secrets: finish(secrets)?,
            branch: place.branch.clone(),
            head: place.head.clone(),
            upstream: place.upstream.clone(),
            ahead: place.ahead,
            behind: place.behind,
            conflicts: place.conflicts.clone(),
            is_settled: false,
        })
    })
}

fn finish<T>(reading: thread::ScopedJoinHandle<'_, Result<T>>) -> Result<T> {
    reading
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

#[derive(Default)]
struct Placement {
    branch: Option<String>,
    head: Option<String>,
    upstream: Option<String>,
    ahead: usize,
    behind: usize,
    conflicts: Vec<String>,
}

fn placement(entries: &[Entry]) -> Placement {
    let mut found = Placement::default();
    for Entry { text, path, .. } in entries {
        if let Some(name) = text.strip_prefix("# branch.head ") {
            found.branch = (name != "(detached)").then(|| name.to_owned());
        } else if let Some(commit) = text.strip_prefix("# branch.oid ") {
            found.head = (commit != "(initial)").then(|| commit.to_owned());
        } else if let Some(name) = text.strip_prefix("# branch.upstream ") {
            found.upstream = Some(name.to_owned());
        } else if let Some(counts) = text.strip_prefix("# branch.ab ") {
            let mut counts = counts
                .split(' ')
                .map(|count| count[1..].parse().unwrap_or(0));
            found.ahead = counts.next().unwrap_or(0);
            found.behind = counts.next().unwrap_or(0);
        } else if text.starts_with("u ") {
            found.conflicts.extend(path.clone());
        }
    }
    found
}

#[derive(PartialEq)]
struct Listing {
    index: Option<String>,
    entries: Vec<Entry>,
    stamps: Vec<Option<String>>,
    pending: Option<Pending>,
}

impl Listing {
    fn read(top: &Path, index: &Path) -> Result<Self> {
        let index = index_stamp(index)?;
        let entries = entries(top)?;
        let stamps = entries
            .iter()
            .map(|entry| entry.path.as_ref().map(|path| stamp(top, path)))
            .collect();
        Ok(Self {
            index,
            entries,
            stamps,
            pending: pending(top)?,
        })
    }

    fn unstaged_stamps(&self) -> BTreeMap<String, String> {
        let stamped = self.entries.iter().zip(&self.stamps);
        stamped
            .filter(|(entry, _)| entry.is_unstaged)
            .filter_map(|(entry, stamp)| Some((entry.path.clone()?, stamp.clone()?)))
            .collect()
    }
}

#[derive(PartialEq)]
struct Entry {
    text: String,
    path: Option<String>,
    is_unstaged: bool,
}

fn entries(top: &Path) -> Result<Vec<Entry>> {
    let status = read(
        top,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=all",
            "--no-renames",
            "-z",
        ],
    )?;
    let entries = status.split_terminator('\0').map(|entry| {
        let fields = match entry.as_bytes().first() {
            Some(b'1') => Some(9),
            Some(b'u') => Some(11),
            Some(b'?') => Some(2),
            _ => None,
        };
        let path = fields.and_then(|fields| entry.splitn(fields, ' ').last());
        Entry {
            text: entry.to_owned(),
            path: path.map(str::to_owned),
            is_unstaged: !(entry.starts_with('1') && entry.as_bytes().get(3) == Some(&b'.')),
        }
    });
    Ok(entries.collect())
}

fn stamp(top: &Path, path: &str) -> String {
    let place = top.join(path);
    let Ok(found) = fs::symlink_metadata(&place) else {
        return "absent".to_owned();
    };
    if found.is_dir() {
        let head = read(&place, &["rev-parse", "HEAD"]).unwrap_or_default();
        return format!("folder:{}", head.trim_end());
    }
    metadata_stamp(&found)
}

fn index_stamp(index: &Path) -> Result<Option<String>> {
    match index.metadata() {
        Ok(found) => Ok(Some(metadata_stamp(&found))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot read the Git index metadata",
        )
        .caused_by(error)),
    }
}

fn metadata_stamp(found: &fs::Metadata) -> String {
    [
        found.dev().cast_signed(),
        found.ino().cast_signed(),
        found.ctime(),
        found.ctime_nsec(),
        found.len().cast_signed(),
        found.mode().into(),
    ]
    .map(|part| part.to_string())
    .join(":")
}

fn top_of(worktree: &Path) -> Result<PathBuf> {
    let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
    Ok(PathBuf::from(top.trim_end_matches('\n')))
}

pub fn changes_revision(worktree: &Path) -> Result<String> {
    let top = top_of(worktree)?;
    let mut digest = Sha256::new();
    for Entry { text, path, .. } in entries(&top)? {
        let stamp = path.map(|path| stamp(&top, &path));
        digest.update(format!("{text}\0{}\0", stamp.unwrap_or_default()));
    }
    Ok(hexadecimal(&digest.finalize()))
}

fn hexadecimal(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn is_pushed(worktree: &Path) -> Result<bool> {
    if head_or_empty(worktree) != "HEAD" {
        return Ok(false);
    }
    let args = [
        "for-each-ref",
        "--count=1",
        "--contains=HEAD",
        "refs/remotes",
    ];
    Ok(!read(worktree, &args)?.is_empty())
}

fn index_base(worktree: &Path) -> Result<String> {
    read(
        worktree,
        &["rev-parse", "--verify", "--quiet", head_or_empty(worktree)],
    )
}

fn revision_at(worktree: &Path, index: Option<&Path>, commit: &str) -> Result<String> {
    let raw = read_over(
        worktree,
        &[
            "diff",
            "--cached",
            "--raw",
            "--no-abbrev",
            "--no-renames",
            "-z",
            commit.trim_end(),
            "--",
        ],
        index,
    )?;
    let digest = Sha256::digest(format!("{commit}{raw}"));
    Ok(hexadecimal(&digest))
}

fn head_or_empty(worktree: &Path) -> &'static str {
    match read(worktree, &["rev-parse", "--verify", "--quiet", "HEAD"]) {
        Ok(_) => "HEAD",
        Err(_) => EMPTY_TREE,
    }
}

pub(crate) fn pending(worktree: &Path) -> Result<Option<Pending>> {
    let folder = read(worktree, &["rev-parse", "--absolute-git-dir"])?;
    let folder = Path::new(folder.trim_end());
    let marks = [
        ("rebase-merge", Pending::Rebase),
        ("rebase-apply", Pending::Rebase),
        ("MERGE_HEAD", Pending::Merge),
        ("CHERRY_PICK_HEAD", Pending::CherryPick),
        ("REVERT_HEAD", Pending::Revert),
    ];
    let mark = marks.iter().find(|(name, _)| folder.join(name).exists());
    Ok(mark.map(|(_, pending)| *pending))
}

pub(crate) fn git_file(worktree: &Path, name: &str) -> Option<String> {
    let place = read(worktree, &["rev-parse", "--git-path", name]).ok()?;
    let text = fs::read_to_string(worktree.join(place.trim_end())).ok()?;
    Some(text.trim_end().to_owned())
}

pub(crate) fn rebased_branch(worktree: &Path) -> Option<String> {
    ["rebase-merge/head-name", "rebase-apply/head-name"]
        .iter()
        .find_map(|name| git_file(worktree, name))?
        .strip_prefix("refs/heads/")
        .map(str::to_owned)
}

impl<'a> Writer<'a> {
    pub fn open(worktree: &Path, environment: &'a [(&'a str, &'a str)]) -> Result<Self> {
        Ok(Self {
            top: top_of(worktree)?,
            environment,
        })
    }

    pub fn stage(&self, picks: &[Pick]) -> Result<()> {
        let index = PrivateIndex::copy(&self.top, self.environment)?;
        self.over(&index, |writer| writer.stage_picks(picks))?;
        index.publish(Some(&changed_since_shown))
    }

    fn over<T>(
        &self,
        index: &PrivateIndex<'_>,
        run: impl FnOnce(&Writer<'_>) -> Result<T>,
    ) -> Result<T> {
        let path = index.path();
        let path = path.to_string_lossy();
        run(&Writer {
            top: self.top.clone(),
            environment: &over(self.environment, &path),
        })
    }

    fn stage_picks(&self, picks: &[Pick]) -> Result<()> {
        self.check(picks)?;
        for pick in picks {
            self.check_seen(pick)?;
        }
        for pick in picks {
            match &pick.lines {
                None => {
                    self.check_resolved(&pick.path)?;
                    self.add_seen(pick)?;
                }
                Some(lines) => {
                    let source = self.unstaged_patch(&pick.path)?;
                    let patch = partial_patch(&source, lines, Direction::Forward)?;
                    self.apply(&patch, &["--cached"])?;
                }
            }
        }
        Ok(())
    }

    fn check_seen(&self, pick: &Pick) -> Result<()> {
        let is_seen = pick.lines.is_some()
            || (pick.seen.as_deref() == Some(&*stamp(&self.top, &pick.path))
                && pick
                    .old_path
                    .as_ref()
                    .is_none_or(|old| fs::symlink_metadata(self.top.join(old)).is_err()));
        if is_seen {
            return Ok(());
        }
        Err(changed_since_shown(&pick.path))
    }

    fn add_seen(&self, pick: &Pick) -> Result<()> {
        self.quiet(&with_paths(&["add", "--all", "--"], pick))?;
        self.check_seen(pick)
    }

    fn check_resolved(&self, path: &str) -> Result<()> {
        if self
            .text(&["ls-files", "--unmerged", "--", path])?
            .is_empty()
        {
            return Ok(());
        }
        let text = fs::read(self.top.join(path)).unwrap_or_default();
        require(
            self.marker_size(path, &text)?.is_none(),
            ErrorCode::InvalidArgument,
            || format!("{path} still has conflict markers"),
        )
    }

    pub(crate) fn marker_size(&self, path: &str, text: &[u8]) -> Result<Option<usize>> {
        let args = ["check-attr", "-z", "conflict-marker-size", "--", path];
        let answer = self.text(&args)?;
        let set = answer.split('\0').nth(2).and_then(|size| size.parse().ok());
        let set = set.filter(|size| *size > 0).unwrap_or(MARKER_SIZE);
        if marker_lines(text, set).next().is_some() {
            return Ok(Some(set));
        }
        if set == MARKER_SIZE || marker_lines(text, MARKER_SIZE).next().is_none() {
            return Ok(None);
        }
        let sides = [2, 3].map(|stage| {
            let object = format!(":{stage}:{path}");
            self.run(&["cat-file", "blob", &object], &[], LOCAL_LIMIT)
                .unwrap_or_default()
        });
        let known = sides
            .iter()
            .flat_map(|side| marker_lines(side, MARKER_SIZE))
            .collect::<BTreeSet<_>>();
        let is_left = marker_lines(text, MARKER_SIZE).any(|line| !known.contains(line));
        Ok(is_left.then_some(MARKER_SIZE))
    }

    fn shown_index(&self, staged_revision: &str, base: &str) -> Result<PrivateIndex<'_>> {
        let index = PrivateIndex::copy(&self.top, self.environment)?;
        require(
            revision_at(&self.top, Some(&index.path()), base)? == staged_revision,
            ErrorCode::InvalidArgument,
            || "staged changes are not the ones shown; read them again".to_owned(),
        )?;
        Ok(index)
    }

    pub fn unstage(&self, picks: &[Pick], staged_revision: &str) -> Result<()> {
        let base = index_base(&self.top)?;
        let index = self.shown_index(staged_revision, &base)?;
        self.over(&index, |writer| {
            writer.unstage_picks(picks, base.trim_end())
        })?;
        index.publish_checked(Some(&changed_since_shown), || {
            require(
                index_base(&self.top)? == base,
                ErrorCode::InvalidArgument,
                || "HEAD changed while unstaging; read the changes again".to_owned(),
            )
        })
    }

    fn unstage_picks(&self, picks: &[Pick], base: &str) -> Result<()> {
        self.check(picks)?;
        for pick in picks {
            match &pick.lines {
                None if base != EMPTY_TREE => {
                    self.quiet(&with_paths(&["reset", "-q", base, "--"], pick))?;
                }
                None => self.quiet(&with_paths(&["rm", "-q", "--cached", "--"], pick))?,
                Some(lines) => {
                    let source = self.patch(&["--cached", base], &pick.path)?;
                    let patch = partial_patch(&source, lines, Direction::Reverse)?;
                    self.apply(&patch, &["--cached", "--reverse"])?;
                }
            }
        }
        Ok(())
    }

    pub fn discard(&self, picks: &[Pick]) -> Result<Vec<Discarded>> {
        self.check(picks)?;
        require(
            picks.iter().all(|pick| pick.old_path.is_none()),
            ErrorCode::InvalidArgument,
            || "a renamed file cannot be discarded; discard each path".to_owned(),
        )?;
        let kept = picks
            .iter()
            .map(|pick| self.keep(&pick.path))
            .collect::<Result<Vec<_>>>()?;
        for pick in picks {
            self.check_seen(pick)?;
        }
        let mut discarded = Vec::new();
        for (pick, before) in picks.iter().zip(kept) {
            let after = match self.discard_one(pick, before.as_ref()) {
                Ok(after) => after,
                Err(error) => return Err(self.undo_part(&discarded, error)),
            };
            discarded.push(Discarded {
                path: pick.path.clone(),
                before,
                after,
                conflicted_at: None,
            });
        }
        Ok(discarded)
    }

    fn undo_part(&self, discarded: &[Discarded], error: Error) -> Error {
        let Err(stuck) = self.restore(discarded) else {
            return error;
        };
        let copies = stuck.files.iter().map(|(item, _)| match &item.before {
            Some(kept) => format!("{} is git blob {}", item.path, kept.blob),
            None => format!("{} was absent", item.path),
        });
        let copies = copies.collect::<Vec<_>>().join(", ");
        let reason = format!("{error}; files already discarded stay so: {stuck}; {copies}");
        Error::new(error.code, reason).caused_by(error)
    }

    fn discard_one(&self, pick: &Pick, before: Option<&Kept>) -> Result<Option<String>> {
        if let Some(lines) = &pick.lines {
            let source = self.unstaged_patch(&pick.path)?;
            let patch = partial_patch(&source, lines, Direction::Reverse)?;
            self.apply(&patch, &["--reverse"])?;
            let file = self.top.join(&pick.path);
            if before.is_some_and(|kept| kept.executable) && file.exists() {
                fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).map_err(|error| {
                    let reason = format!("cannot keep {} executable", pick.path);
                    Error::new(ErrorCode::WorkspaceUnreadable, reason).caused_by(error)
                })?;
            }
            return self.after_lines(&pick.path, lines, before);
        }
        let content = match self.is_tracked(&pick.path)? {
            true => Some(self.checked_out(&pick.path, &[])?),
            false => None,
        };
        let after = content.as_ref().map(|content| self.hash(content));
        let after = after.transpose()?;
        let seen = before.map(|kept| &*kept.blob);
        self.swap(&pick.path, seen, &changed_since_shown, || {
            content
                .as_ref()
                .map_or(Ok(()), |content| self.write_new(&pick.path, content))
        })?;
        Ok(after)
    }

    fn after_lines(
        &self,
        path: &str,
        lines: &Lines,
        before: Option<&Kept>,
    ) -> Result<Option<String>> {
        let Ok(text) = fs::read(self.top.join(path)) else {
            return Ok(None);
        };
        let before = match before {
            Some(kept) => self.blob(&kept.blob)?,
            None => Vec::new(),
        };
        if !could_be_left(&before, lines, &text) {
            return Ok(None);
        }
        self.hash_of(&text).map(Some)
    }

    fn checked_out(&self, path: &str, options: &[&str]) -> Result<Content> {
        let unreadable = |error| {
            let reason = format!("cannot read {path} from the index");
            Error::new(ErrorCode::WorkspaceUnreadable, reason).caused_by(error)
        };
        let folder = tempfile::tempdir().map_err(unreadable)?;
        let prefix = format!("--prefix={}/", folder.path().display());
        self.quiet(&[&["checkout-index", &prefix], options, &["--", path]].concat())?;
        let file = folder.path().join(path);
        let read = || {
            let metadata = fs::symlink_metadata(&file)?;
            if metadata.is_symlink() {
                return fs::read_link(&file).map(Content::Link);
            }
            let mode = metadata.permissions().mode();
            fs::read(&file).map(|text| Content::File { text, mode })
        };
        read().map_err(unreadable)
    }

    fn hash(&self, content: &Content) -> Result<String> {
        match content {
            Content::File { text, .. } => self.hash_of(text),
            Content::Link(target) => self.hash_of(target.as_os_str().as_bytes()),
        }
    }

    fn hash_of(&self, text: &[u8]) -> Result<String> {
        let id = self.run(
            &["hash-object", "--no-filters", "--stdin"],
            text,
            LOCAL_LIMIT,
        )?;
        Ok(String::from_utf8_lossy(&id).trim_end().to_owned())
    }

    pub(crate) fn swap(
        &self,
        path: &str,
        seen: Option<&str>,
        changed: &dyn Fn(&str) -> Error,
        put: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let aside = self.set_aside(path)?;
        let found = match &aside {
            Some(aside) => self.fingerprint(aside)?,
            None => None,
        };
        let done = if found.as_deref() == seen {
            put()
        } else {
            Err(changed(path))
        };
        let Some(aside) = aside else {
            return done;
        };
        let aside = self.top.join(aside);
        if let Err(error) = done {
            return Err(self.bring_back(&aside, path, error));
        }
        fs::remove_file(&aside).map_err(|error| {
            let reason = format!("cannot delete {}", aside.display());
            Error::new(ErrorCode::WorkspaceUnreadable, reason).caused_by(error)
        })
    }

    fn set_aside(&self, path: &str) -> Result<Option<String>> {
        let (folder, name) = path.split_at(path.rfind('/').map_or(0, |at| at + 1));
        let name = &name[..name.floor_char_boundary(MAX_ASIDE_NAME)];
        let process = std::process::id();
        let names = (0..).map(|number| format!("{folder}{name}.flow-discard-{process}-{number}"));
        let mut free = names.filter(|name| fs::symlink_metadata(self.top.join(name)).is_err());
        let aside = free.next().unwrap_or_default();
        match fs::rename(self.top.join(path), self.top.join(&aside)) {
            Ok(()) => Ok(Some(aside)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => {
                let reason = format!("cannot move {path} aside");
                Err(Error::new(ErrorCode::WorkspaceUnreadable, reason).caused_by(error))
            }
        }
    }

    fn bring_back(&self, aside: &Path, path: &str, error: Error) -> Error {
        let back = fs::hard_link(aside, self.top.join(path)).and_then(|()| fs::remove_file(aside));
        let Err(stuck) = back else {
            return error;
        };
        let reason = format!(
            "{error}; the earlier content is kept in {}: {stuck}",
            aside.display()
        );
        Error::new(error.code, reason).caused_by(error)
    }

    pub fn restore(&self, discarded: &[Discarded]) -> std::result::Result<(), Unrestored> {
        let files: Vec<_> = discarded
            .iter()
            .filter_map(|item| Some((item.clone(), self.restore_one(item).err()?)))
            .collect();
        if files.is_empty() {
            return Ok(());
        }
        Err(Unrestored { files })
    }

    fn restore_one(&self, item: &Discarded) -> Result<()> {
        self.locate(&item.path)?;
        if self.fingerprint(&item.path)? != item.after {
            return Err(changed_after_discard(&item.path));
        }
        if let Some(head) = &item.conflicted_at {
            self.reopen(&item.path, head)?;
        }
        self.put_back(&item.path, item.before.as_ref(), item.after.as_deref())
    }

    fn put_back(&self, path: &str, before: Option<&Kept>, now: Option<&str>) -> Result<()> {
        let before = match before {
            Some(kept) => Some(Content::File {
                text: self.blob(&kept.blob)?,
                mode: mode_of(kept.executable),
            }),
            None => None,
        };
        self.swap(path, now, &changed_after_discard, || {
            before
                .as_ref()
                .map_or(Ok(()), |content| self.write_new(path, content))
        })
    }

    fn write_new(&self, path: &str, content: &Content) -> Result<()> {
        let file = self.top.join(path);
        let folder = file.parent().unwrap_or(&self.top);
        let written = fs::create_dir_all(folder).and_then(|()| {
            let (text, mode) = match content {
                Content::File { text, mode } => (text, *mode),
                Content::Link(target) => return symlink(target, &file),
            };
            let mut new = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&file)?;
            new.write_all(text)?;
            fs::set_permissions(&file, fs::Permissions::from_mode(mode))
        });
        written.map_err(|error| {
            let reason = match error.kind() {
                ErrorKind::AlreadyExists => format!("{path} was written again meanwhile"),
                _ => format!("cannot write {path}"),
            };
            Error::new(ErrorCode::WorkspaceUnreadable, reason).caused_by(error)
        })
    }

    pub(crate) fn replace_conflicted(
        &self,
        path: &str,
        replace: impl FnOnce(Option<&[u8]>) -> Result<Replacement>,
    ) -> Result<Discarded> {
        let before = self.keep(path)?;
        let text = match &before {
            Some(kept) => Some(self.blob(&kept.blob)?),
            None => None,
        };
        let content = match replace(text.as_deref())? {
            Replacement::Text(text) => Some(Content::File {
                text,
                mode: mode_of(before.as_ref().is_some_and(|kept| kept.executable)),
            }),
            Replacement::Stage(stage) => {
                Some(self.checked_out(path, &[&format!("--stage={stage}")])?)
            }
            Replacement::Absent => None,
        };
        let after = content.as_ref().map(|content| self.hash(content));
        let after = after.transpose()?;
        let seen = before.as_ref().map(|kept| &*kept.blob);
        self.swap(path, seen, &changed_since_shown, || match &content {
            Some(content) => self.write_new(path, content),
            None => self.quiet(&["rm", "--quiet", "--cached", "--force", "--", path]),
        })?;
        if after.is_some()
            && let Err(error) = self.quiet(&["add", "--", path])
        {
            self.put_back(path, before.as_ref(), after.as_deref())?;
            return Err(error);
        }
        Ok(Discarded {
            path: path.to_owned(),
            before,
            after,
            conflicted_at: Some(self.text(&["rev-parse", "HEAD"])?),
        })
    }

    pub fn commit(
        &self,
        message: &str,
        branch: Option<&str>,
        staged_revision: &str,
        picks: &[Pick],
        amend: bool,
    ) -> Result<String> {
        require(
            amend || !message.trim().is_empty(),
            ErrorCode::InvalidArgument,
            || "commit message is empty".to_owned(),
        )?;
        require(
            checked_out_branch(&self.top).as_deref() == branch,
            ErrorCode::InvalidArgument,
            || "the worktree switched branches; read the changes again".to_owned(),
        )?;
        let index = self.shown_index(staged_revision, &index_base(&self.top)?)?;
        if amend {
            self.check_amendable()?;
        }
        let mut args = vec!["-c", "core.abbrev=40", "commit"];
        if amend {
            args.push("--amend");
        }
        args.push(if message.trim().is_empty() {
            "--no-edit"
        } else {
            "--file=-"
        });
        let said = self.over(&index, |writer| {
            if !picks.is_empty() {
                writer.stage_picks(picks)?;
            }
            writer.run(&args, message.as_bytes(), HOOK_LIMIT)
        })?;
        let said = String::from_utf8_lossy(&said);
        let made = made_commit(&said).unwrap_or("HEAD");
        let made = self.text(&["rev-parse", made])?;
        index.publish(None).map_err(|error| {
            Error::partly_done(
                "the commit is done",
                "the staged list is not updated",
                error,
            )
        })?;
        Ok(made)
    }

    fn check_amendable(&self) -> Result<()> {
        let refuse = |reason: &str| Err(Error::new(ErrorCode::InvalidArgument, reason));
        if head_or_empty(&self.top) != "HEAD" {
            return refuse("there is no commit to amend");
        }
        if pending(&self.top)?.is_some() {
            return refuse("finish the merge or rebase before amending");
        }
        if is_pushed(&self.top)? {
            return refuse("the last commit is already pushed; amending it would rewrite history");
        }
        Ok(())
    }

    fn check(&self, picks: &[Pick]) -> Result<()> {
        require(!picks.is_empty(), ErrorCode::InvalidArgument, || {
            "no change was chosen".to_owned()
        })?;
        for pick in picks {
            self.locate(&pick.path)?;
            pick.old_path
                .iter()
                .try_for_each(|path| self.locate(path).map(drop))?;
        }
        Ok(())
    }

    pub(crate) fn locate(&self, path: &str) -> Result<PathBuf> {
        let relative = Path::new(path);
        let is_plain = relative.components().all(|part| match part {
            Component::Normal(name) => !name.eq_ignore_ascii_case(".git"),
            _ => false,
        });
        let folder = self.top.join(relative.parent().unwrap_or(Path::new("")));
        let nearest = folder.ancestors().find(|folder| folder.exists());
        let real_top = self.top.canonicalize().ok();
        let is_inside = nearest
            .and_then(|folder| folder.canonicalize().ok())
            .zip(real_top)
            .is_some_and(|(folder, top)| {
                folder.starts_with(&top)
                    && nearest.is_some_and(|near| {
                        near.strip_prefix(&self.top) == folder.strip_prefix(&top)
                    })
            });
        require(
            !path.is_empty() && is_plain && is_inside,
            ErrorCode::InvalidArgument,
            || format!("{path:?} is not a file of this worktree"),
        )?;
        Ok(self.top.join(relative))
    }

    fn keep(&self, path: &str) -> Result<Option<Kept>> {
        let Ok(metadata) = fs::symlink_metadata(self.top.join(path)) else {
            return Ok(None);
        };
        require(metadata.is_file(), ErrorCode::InvalidArgument, || {
            let kind = if metadata.is_dir() {
                "a submodule"
            } else {
                "not a regular file"
            };
            format!("{path:?} is {kind}; it cannot be discarded")
        })?;
        Ok(Some(Kept {
            blob: self.text(&["hash-object", "-w", "--no-filters", "--", path])?,
            executable: metadata.permissions().mode() & 0o100 != 0,
        }))
    }

    fn fingerprint(&self, path: &str) -> Result<Option<String>> {
        let file = self.top.join(path);
        let Ok(metadata) = fs::symlink_metadata(&file) else {
            return Ok(None);
        };
        if metadata.is_symlink()
            && let Ok(target) = fs::read_link(&file)
        {
            return self.hash(&Content::Link(target)).map(Some);
        }
        self.text(&["hash-object", "--no-filters", "--", path])
            .map(Some)
    }

    pub(crate) fn is_tracked(&self, path: &str) -> Result<bool> {
        Ok(!self.text(&["ls-files", "--", path])?.is_empty())
    }

    fn unstaged_patch(&self, path: &str) -> Result<Vec<u8>> {
        if self.is_tracked(path)? {
            return self.patch(&[], path);
        }
        let mut args = vec!["diff", "--no-index"];
        args.extend(PATCH_OPTIONS);
        args.extend(["--", "/dev/null", path]);
        let found = run_git_as_user(&args, &self.top, LOCAL_LIMIT, &[], self.environment)
            .map_err(failed)?;
        Ok(found.stdout)
    }

    fn patch(&self, sides: &[&str], path: &str) -> Result<Vec<u8>> {
        let mut args = vec!["diff"];
        args.extend(PATCH_OPTIONS);
        args.extend(sides);
        args.extend(["--", path]);
        self.run(&args, &[], LOCAL_LIMIT)
    }

    fn apply(&self, patch: &[u8], options: &[&str]) -> Result<()> {
        let mut args = vec!["apply", "--whitespace=nowarn"];
        args.extend(options);
        args.push("-");
        self.unlocked(&args, patch)
    }

    pub(crate) fn quiet(&self, args: &[&str]) -> Result<()> {
        self.unlocked(args, &[])
    }

    fn unlocked(&self, args: &[&str], input: &[u8]) -> Result<()> {
        let started = Instant::now();
        loop {
            match self.run(args, input, LOCAL_LIMIT) {
                Err(error)
                    if started.elapsed() < PATIENCE
                        && error.to_string().contains("index.lock': File exists") =>
                {
                    thread::sleep(RETRY);
                }
                done => return done.map(drop),
            }
        }
    }

    pub(crate) fn text(&self, args: &[&str]) -> Result<String> {
        let output = self.run(args, &[], LOCAL_LIMIT)?;
        Ok(String::from_utf8_lossy(&output).trim_end().to_owned())
    }

    fn blob(&self, id: &str) -> Result<Vec<u8>> {
        let size = self.text(&["cat-file", "-s", id])?;
        let most = size.parse().unwrap_or(0).max(MAX_ANSWER_BYTES);
        self.read(&["cat-file", "blob", id], &[], LOCAL_LIMIT, most)
    }

    pub(crate) fn run(&self, args: &[&str], input: &[u8], limit: Duration) -> Result<Vec<u8>> {
        self.read(args, input, limit, MAX_ANSWER_BYTES)
    }

    fn read(&self, args: &[&str], input: &[u8], limit: Duration, most: usize) -> Result<Vec<u8>> {
        let done = read_git_as_user(args, &self.top, limit, input, self.environment, most)
            .map_err(failed)?;
        if done.success {
            return Ok(done.stdout);
        }
        let said = [done.stderr, String::from_utf8_lossy(&done.stdout).into()];
        let reason = said.iter().map(|text| text.trim());
        let reason = reason.filter(|text| !text.is_empty()).collect::<Vec<_>>();
        Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            if reason.is_empty() {
                format!("git {} failed", args[0])
            } else {
                tail(&reason.join("\n"), done.stderr_skipped)
            },
        ))
    }
}

fn mode_of(executable: bool) -> u32 {
    if executable { 0o755 } else { 0o644 }
}

fn could_be_left(before: &[u8], lines: &Lines, now: &[u8]) -> bool {
    fn counted<'a>(lines: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, i64> {
        let mut counts = BTreeMap::new();
        for line in lines {
            *counts.entry(line).or_default() += 1;
        }
        counts
    }
    let [before, now] = [before, now].map(String::from_utf8_lossy);
    let mut expected = counted(before.lines());
    for (_, line) in &lines.added {
        match expected.get_mut(line.as_str()) {
            Some(count) => *count -= 1,
            None => return true,
        }
    }
    for (_, line) in &lines.removed {
        *expected.entry(line).or_default() += 1;
    }
    expected.retain(|_, count| *count != 0);
    expected == counted(now.lines())
}

fn marker_lines(text: &[u8], size: usize) -> impl Iterator<Item = &[u8]> {
    text.split(|byte| *byte == b'\n').filter(move |line| {
        line.split_at_checked(size).is_some_and(|(sign, rest)| {
            matches!(sign[0], b'<' | b'>')
                && sign.iter().all(|byte| *byte == sign[0])
                && matches!(rest.first(), None | Some(b' ' | b'\r'))
        })
    })
}

pub(crate) const PATCH_OPTIONS: [&str; 11] = [
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--no-renames",
    "--no-relative",
    "--diff-algorithm=default",
    "--src-prefix=a/",
    "--dst-prefix=b/",
    "--ignore-submodules=dirty",
    "--submodule=short",
    "--unified=3",
];

pub(crate) fn without_credentials(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        shown.push_str(before);
        let host = after
            .find(|letter: char| letter.is_whitespace() || "/'\"".contains(letter))
            .unwrap_or(after.len());
        rest = after[..host]
            .rfind('@')
            .map_or(after, |end| &after[end + 1..]);
    }
    shown + rest
}

pub(crate) fn tail(text: &str, already_skipped: usize) -> String {
    let text = &without_credentials(text);
    let skipped = text.len().saturating_sub(MAX_REASON_BYTES);
    if skipped + already_skipped == 0 {
        return text.to_owned();
    }
    let start = text.ceil_char_boundary(skipped);
    let omitted = start + already_skipped;
    format!("[{omitted} bytes omitted]\n{}", &text[start..])
}

fn made_commit(said: &str) -> Option<&str> {
    said.lines().find_map(|line| {
        let (place, _) = line.strip_prefix('[')?.split_once("] ")?;
        let id = place.rsplit(' ').next()?;
        let is_id = id.len() == 40 && id.bytes().all(|byte| byte.is_ascii_hexdigit());
        is_id.then_some(id)
    })
}

fn changed_since_shown(path: &str) -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        format!("{path} changed since it was shown; read the changes again"),
    )
}

fn changed_after_discard(path: &str) -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        format!("{path} changed after the discard"),
    )
}

fn failed(error: anyhow::Error) -> Error {
    Error::new(ErrorCode::WorkspaceUnreadable, error.to_string())
}

fn with_paths<'p>(command: &[&'p str], pick: &'p Pick) -> Vec<&'p str> {
    let mut args = command.to_vec();
    args.extend(pick.old_path.as_deref());
    args.push(&pick.path);
    args
}

#[derive(Default)]
struct Run<'p> {
    removed: Vec<Change<'p>>,
    added: Vec<Change<'p>>,
}

struct Change<'p> {
    text: &'p [u8],
    is_picked: bool,
    lacks_newline: bool,
}

struct Hunk {
    old: usize,
    new: usize,
    counts: [usize; 2],
    body: Vec<u8>,
    is_changed: bool,
}

impl Hunk {
    fn push(&mut self, sign: u8, change: &Change<'_>) {
        self.body.push(sign);
        self.body.extend_from_slice(change.text);
        if change.lacks_newline {
            self.body
                .extend_from_slice(b"\\ No newline at end of file\n");
        }
        self.counts[0] += usize::from(sign != b'+');
        self.counts[1] += usize::from(sign != b'-');
        self.is_changed |= sign != b' ';
    }

    fn close(&mut self, run: &mut Run<'_>, direction: Direction) {
        let Run { removed, added } = std::mem::take(run);
        for index in 0..removed.len().max(added.len()) {
            if let Some(change) = removed.get(index) {
                if change.is_picked {
                    self.push(b'-', change);
                } else if direction == Direction::Forward {
                    self.push(b' ', change);
                }
            }
            if let Some(change) = added.get(index) {
                if change.is_picked {
                    self.push(b'+', change);
                } else if direction == Direction::Reverse {
                    self.push(b' ', change);
                }
            }
        }
    }
}

fn partial_patch(patch: &[u8], lines: &Lines, direction: Direction) -> Result<Vec<u8>> {
    let refuse = |reason: &str| Error::new(ErrorCode::InvalidArgument, reason);
    require(
        patch.len() <= MAX_PATCH_BYTES,
        ErrorCode::InvalidArgument,
        || "the file is too large to pick lines".to_owned(),
    )?;
    let start = patch
        .windows(4)
        .position(|window| window == b"\n@@ ")
        .ok_or_else(|| refuse("the file has no line changes; read it again"))?;
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut run = Run::default();
    let mut seen = Lines::default();
    let mut at = [0, 0];
    let mut last = b' ';
    let mut all_picked = true;
    for raw in patch[start + 1..].split_inclusive(|byte| *byte == b'\n') {
        let (sign, text) = raw.split_first().unwrap_or((&b' ', b""));
        match sign {
            b'@' => {
                if let Some(hunk) = hunks.last_mut() {
                    hunk.close(&mut run, direction);
                }
                at = starts(raw).ok_or_else(|| refuse("cannot read the diff"))?;
                hunks.push(Hunk {
                    old: at[0],
                    new: at[1],
                    counts: [0, 0],
                    body: Vec::new(),
                    is_changed: false,
                });
            }
            b'\\' => {
                let side = if last == b'-' {
                    &mut run.removed
                } else {
                    &mut run.added
                };
                if last == b' ' {
                    let hunk = hunks
                        .last_mut()
                        .ok_or_else(|| refuse("cannot read the diff"))?;
                    hunk.body.extend_from_slice(raw);
                } else if let Some(change) = side.last_mut() {
                    change.lacks_newline = true;
                }
            }
            b'-' | b'+' => {
                let side = usize::from(*sign == b'+');
                let shown = String::from_utf8_lossy(text);
                let shown = shown.strip_suffix('\n').unwrap_or(&shown);
                let shown = shown.strip_suffix('\r').unwrap_or(shown);
                let key = (at[side], shown.to_owned());
                let (wanted, found, changes) = if side == 0 {
                    (&lines.removed, &mut seen.removed, &mut run.removed)
                } else {
                    (&lines.added, &mut seen.added, &mut run.added)
                };
                let is_picked = wanted.contains(&key);
                if is_picked {
                    found.insert(key);
                }
                all_picked &= is_picked;
                changes.push(Change {
                    text,
                    is_picked,
                    lacks_newline: false,
                });
                at[side] += 1;
            }
            _ => {
                let hunk = hunks
                    .last_mut()
                    .ok_or_else(|| refuse("cannot read the diff"))?;
                hunk.close(&mut run, direction);
                hunk.push(
                    b' ',
                    &Change {
                        text,
                        is_picked: false,
                        lacks_newline: false,
                    },
                );
                at = at.map(|line| line + 1);
            }
        }
        last = *sign;
    }
    if let Some(hunk) = hunks.last_mut() {
        hunk.close(&mut run, direction);
    }
    require(
        seen.removed == lines.removed
            && seen.added == lines.added
            && seen.removed.len() + seen.added.len() > 0,
        ErrorCode::InvalidArgument,
        || "the chosen lines are no longer in the diff; read it again".to_owned(),
    )?;
    let is_submodule = String::from_utf8_lossy(&patch[..start])
        .lines()
        .any(|line| line.ends_with(" 160000"));
    require(
        all_picked || !is_submodule,
        ErrorCode::InvalidArgument,
        || "a submodule pointer can only be picked whole".to_owned(),
    )?;
    let mut built = if all_picked {
        patch[..=start].to_vec()
    } else {
        as_modification(&patch[..=start], direction)
    };
    let mut drift = 0_isize;
    for hunk in hunks.iter().filter(|hunk| hunk.is_changed) {
        let [old, new] = hunk.counts;
        let (first, second) = match direction {
            Direction::Forward => (hunk.old, hunk.old.saturating_add_signed(drift)),
            Direction::Reverse => (hunk.new.saturating_add_signed(-drift), hunk.new),
        };
        let first = if old == 0 {
            first.min(hunk.old)
        } else {
            first.max(1)
        };
        let second = if new == 0 { second } else { second.max(1) };
        built.extend_from_slice(format!("@@ -{first},{old} +{second},{new} @@\n").as_bytes());
        built.extend_from_slice(&hunk.body);
        drift += new.cast_signed() - old.cast_signed();
    }
    Ok(built)
}

fn as_modification(header: &[u8], direction: Direction) -> Vec<u8> {
    let text = String::from_utf8_lossy(header);
    let is_new = text.contains("\nnew file mode ");
    let is_gone = text.contains("\ndeleted file mode ");
    let must_change = match direction {
        Direction::Forward => is_gone,
        Direction::Reverse => is_new,
    };
    if !must_change {
        return header.to_vec();
    }
    let line_of = |prefix: &str| text.lines().find_map(|line| line.strip_prefix(prefix));
    let name = if is_new {
        line_of("+++ ").map(|name| (name.replacen("b/", "a/", 1), name.to_owned()))
    } else {
        line_of("--- ").map(|name| (name.to_owned(), name.replacen("a/", "b/", 1)))
    };
    let (old, new) = name.unwrap_or_default();
    let first = text.lines().next().unwrap_or_default();
    format!("{first}\n--- {old}\n+++ {new}\n").into_bytes()
}

fn starts(header: &[u8]) -> Option<[usize; 2]> {
    let text = String::from_utf8_lossy(header);
    let mut sides = text.split(' ').skip(1).map(|side| {
        let digits = side.trim_start_matches(['-', '+']);
        digits.split(',').next()?.parse().ok()
    });
    Some([sides.next()??, sides.next()??])
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;

    #[test]
    fn hết_ngân_sách_thì_trả_đúng_bản_đọc_cuối() {
        let try_read = |settles_at, elapsed| {
            let mut attempts = 0;
            retry_snapshot(
                || {
                    attempts += 1;
                    let is_settled = settles_at == Some(attempts);
                    Ok(((attempts, is_settled), is_settled))
                },
                || elapsed,
            )
            .unwrap()
        };
        assert_eq!(try_read(Some(2), READING_PATIENCE), (2, true));
        assert_eq!(try_read(None, Duration::ZERO), (3, false));
        assert_eq!(
            try_read(None, READING_PATIENCE + Duration::from_nanos(1)),
            (1, false),
        );
    }
}
