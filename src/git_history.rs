use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{DiffReport, OmittedFile, diff_between, diff_of, read, unquote};
use crate::process::{EMPTY_TREE, read_git_as_user, run_git};
use crate::workspace::{
    REDACTED, diff_skip_reason, is_config_path, read_file, read_new_text, secret_lines,
    secret_skip_reason,
};

const FIELD: char = '\u{1f}';
pub const MAX_COMMITS: usize = 2000;
const IMAGE_LIMIT: Duration = Duration::from_secs(10);
const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const BLAME_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub authored_at: u64,
    pub refs: Vec<String>,
    pub subject: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct History {
    pub commits: Vec<Commit>,
    pub has_more: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct CommitDetail {
    pub commit: Commit,
    pub message: String,
    pub diff: DiffReport,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FileVersion {
    Head,
    Worktree,
    Staged,
    Branch { branch: String },
    Commit { commit: String },
}

#[derive(Clone, Debug, Serialize)]
pub struct FileText {
    pub lines: Vec<String>,
    pub redacted_lines: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Blame {
    pub commits: Vec<BlamedCommit>,
    pub lines: Vec<Option<usize>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BlamedCommit {
    pub id: String,
    pub author: String,
    pub authored_at: u64,
    pub subject: String,
}

const FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s";

pub fn history(
    worktree: &Path,
    path: Option<&str>,
    limit: usize,
    all_branches: bool,
) -> Result<History> {
    let limit = limit.clamp(1, MAX_COMMITS);
    if let Some(path) = path {
        plain_path(path)?;
    }
    if read(worktree, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_err() && !all_branches {
        return Ok(History {
            commits: Vec::new(),
            has_more: false,
        });
    }
    let count = format!("--max-count={}", limit + 1);
    let mut args = vec![
        "log",
        "-z",
        "--topo-order",
        "--decorate=full",
        "--no-show-signature",
        FORMAT,
        &count,
    ];
    if all_branches {
        args.extend(["--branches", "--remotes"]);
    }
    args.push("--");
    let place = path.map(|path| format!(":(top,literal){path}"));
    args.extend(place.as_deref());
    let listed = read(worktree, &args)?;
    let mut commits = listed
        .split_terminator('\0')
        .map(parse_commit)
        .collect::<Result<Vec<_>>>()?;
    let has_more = commits.len() > limit;
    commits.truncate(limit);
    Ok(History { commits, has_more })
}

pub fn branches_with(worktree: &Path, commit: &str) -> Result<Vec<String>> {
    full_id(commit)?;
    let place = format!("--contains={commit}");
    let args = [
        "for-each-ref",
        "--format=%(refname:lstrip=2)",
        &place,
        "refs/heads",
    ];
    Ok(read(worktree, &args)?.lines().map(str::to_owned).collect())
}

#[derive(Clone, Debug)]
pub struct AddedLines {
    pub commit: String,
    pub committed_at: u64,
    pub files: Option<BTreeMap<String, Option<BTreeSet<usize>>>>,
}

const COMMITS_AT_ONCE: usize = 25;

pub fn added_lines(worktree: &Path, commits: &[String]) -> Result<Vec<AddedLines>> {
    require(
        commits.len() <= MAX_COMMITS,
        ErrorCode::InvalidArgument,
        || format!("at most {MAX_COMMITS} commits can be read"),
    )?;
    for commit in commits {
        full_id(commit)?;
    }
    let mut found = Vec::new();
    for chunk in commits.chunks(COMMITS_AT_ONCE) {
        if let Some(read) = read_added(worktree, chunk, true)? {
            found.extend(read);
            continue;
        }
        for commit in chunk {
            let alone = std::slice::from_ref(commit);
            let read = match read_added(worktree, alone, true)? {
                Some(read) => read,
                None => read_added(worktree, alone, false)?.unwrap_or_default(),
            };
            found.extend(read);
        }
    }
    Ok(found)
}

fn read_added(
    worktree: &Path,
    commits: &[String],
    has_diff: bool,
) -> Result<Option<Vec<AddedLines>>> {
    let mut args = vec![
        "-c",
        "core.quotePath=false",
        "log",
        "--no-walk=unsorted",
        "--no-show-signature",
        "--format=%x1e%H%x1f%ct",
    ];
    if has_diff {
        args.extend([
            "--patch",
            "--unified=0",
            "--no-renames",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--src-prefix=a/",
            "--dst-prefix=b/",
        ]);
    } else {
        args.push("--no-patch");
    }
    args.extend(commits.iter().map(String::as_str));
    args.push("--");
    let done = run_git(&args, worktree, BLAME_LIMIT)
        .map_err(|error| Error::new(ErrorCode::WorkspaceUnreadable, error.to_string()))?;
    if done.stdout_truncated {
        return Ok(None);
    }
    require(done.success, ErrorCode::WorkspaceUnreadable, || {
        done.stderr.trim().to_owned()
    })?;
    let commits = done.stdout.split('\u{1e}').skip(1);
    Ok(Some(
        commits
            .filter_map(|text| parse_added(text, has_diff))
            .collect(),
    ))
}

fn parse_added(text: &str, has_diff: bool) -> Option<AddedLines> {
    let (head, body) = text.split_once('\n').unwrap_or((text, ""));
    let (commit, time) = head.split_once(FIELD)?;
    let mut files = BTreeMap::new();
    let mut path = String::new();
    let mut lines = body.split('\n');
    while let Some(line) = lines.next() {
        if let Some(name) = line.strip_prefix("--- ") {
            path = side_path(name, "a/").unwrap_or_default();
        } else if let Some(name) = line.strip_prefix("+++ ") {
            if let Some(name) = side_path(name, "b/") {
                path = name;
                files.insert(path.clone(), Some(BTreeSet::new()));
            } else {
                files.insert(path.clone(), None);
            }
        } else if line.starts_with("@@ ") {
            let mut ranges = line.split(' ').skip(1).map(|range| {
                let (first, count) = range[1..].split_once(',').unwrap_or((&range[1..], "1"));
                let number = |text: &str| text.parse::<usize>().unwrap_or_default();
                (number(first), number(count))
            });
            let (_, removed) = ranges.next()?;
            let (first, added) = ranges.next()?;
            if let Some(Some(known)) = files.get_mut(&path) {
                known.extend(first..first + added);
            }
            let mut left = removed + added;
            while left > 0 {
                left -= usize::from(!lines.next()?.starts_with('\\'));
            }
        }
    }
    Some(AddedLines {
        commit: commit.to_owned(),
        committed_at: time.parse().ok()?,
        files: has_diff.then_some(files),
    })
}

fn side_path(name: &str, prefix: &str) -> Option<String> {
    let name = name.trim_end_matches('\t');
    unquote(name)
        .unwrap_or_else(|| name.to_owned())
        .strip_prefix(prefix)
        .map(str::to_owned)
}

pub fn commit_detail(
    worktree: &Path,
    commit: &str,
    ignores_whitespace: bool,
) -> Result<CommitDetail> {
    let id = commit_id(worktree, commit)?;
    let shown = read(
        worktree,
        &[
            "log",
            "-z",
            "--max-count=1",
            "--decorate=full",
            "--no-show-signature",
            FORMAT,
            &id,
        ],
    )?;
    let commit = parse_commit(shown.trim_end_matches('\0'))?;
    let message = read(
        worktree,
        &[
            "log",
            "--max-count=1",
            "--no-show-signature",
            "--format=%B",
            &id,
        ],
    )?;
    let parent = commit.parents.first().map_or(EMPTY_TREE, String::as_str);
    let sides = [parent, &id];
    let mut diff = diff_between(worktree, parent, parent, &sides, false)?;
    if ignores_whitespace {
        let spaced = diff;
        let sides = ["--ignore-all-space", parent, &id];
        diff = diff_between(worktree, parent, parent, &sides, false)?;
        let kept: BTreeSet<_> = diff.files.iter().map(|file| file.path.as_str()).collect();
        let hidden = spaced
            .files
            .iter()
            .filter(|file| !kept.contains(file.path.as_str()))
            .map(|file| OmittedFile {
                status: Some(file.status),
                ..OmittedFile::new(&file.path, "whitespace_only")
            })
            .collect::<Vec<_>>();
        diff.omitted
            .retain(|file| !hidden.iter().any(|other| other.path == file.path));
        diff.omitted.extend(hidden);
        diff.omitted.sort_by(|a, b| a.path.cmp(&b.path));
    }
    Ok(CommitDetail {
        commit,
        message: message.trim_end().to_owned(),
        diff,
    })
}

pub fn file_diff(
    worktree: &Path,
    path: &str,
    before: Option<&FileVersion>,
    after: &FileVersion,
    ignores_whitespace: bool,
) -> Result<DiffReport> {
    open_path(path)?;
    let old = match before {
        None => Some(EMPTY_TREE.to_owned()),
        Some(FileVersion::Staged) if matches!(after, FileVersion::Worktree) => None,
        Some(FileVersion::Worktree | FileVersion::Staged) => {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "these two versions cannot be compared",
            ));
        }
        Some(version) => revision_of(worktree, version)?,
    };
    let new = match after {
        FileVersion::Worktree => None,
        FileVersion::Staged => Some("--cached".to_owned()),
        version => revision_of(worktree, version)?,
    };
    let mut sides = Vec::new();
    if ignores_whitespace {
        sides.push("--ignore-all-space");
    }
    if matches!(after, FileVersion::Staged) {
        sides.extend(new.as_deref().into_iter().chain(old.as_deref()));
    } else {
        sides.extend(old.as_deref().into_iter().chain(new.as_deref()));
    }
    let base = old.as_deref().unwrap_or("index");
    let has_untracked = matches!(after, FileVersion::Worktree);
    diff_of(worktree, base, base, &sides, has_untracked, Some(path))
}

fn refused(path: &str, reason: &str) -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        format!("{path:?} is not shown: {reason}"),
    )
}

fn open_path(path: &str) -> Result<()> {
    plain_path(path)?;
    secret_skip_reason(path).map_or(Ok(()), |reason| Err(refused(path, reason)))
}

pub fn file_version(worktree: &Path, path: &str, version: &FileVersion) -> Result<FileText> {
    open_path(path)?;
    let text = if let Some(object) = object_of(worktree, path, version)? {
        read(worktree, &["cat-file", "blob", &object])?
    } else if diff_skip_reason(path).is_none() {
        let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
        let (file, redacted_lines) = read_file(Path::new(top.trim_end_matches('\n')), path)?;
        return Ok(FileText {
            lines: file.lines,
            redacted_lines,
        });
    } else {
        let place = format!(":(top,literal){path}");
        let mut args = vec!["ls-files", "--cached", "--others", "--exclude-standard"];
        args.extend(["--", &place]);
        let known = read(worktree, &args)?;
        require(!known.is_empty(), ErrorCode::InvalidArgument, || {
            format!("{path:?} is not shown: ignored by the repository")
        })?;
        let file = disk_file(worktree, path)?.ok_or_else(|| refused(path, "not_found"))?;
        read_new_text(&file).map_err(|reason| refused(path, &reason.to_string()))?
    };
    if text.contains('\0') {
        return Err(refused(path, "not_text"));
    }
    let mut lines = text.lines().map(str::to_owned).collect::<Vec<_>>();
    let shown = text.lines().collect::<Vec<_>>();
    let mut redacted_lines = 0;
    for (line, is_secret) in lines
        .iter_mut()
        .zip(secret_lines(&shown, is_config_path(path)))
    {
        if is_secret {
            REDACTED.clone_into(line);
            redacted_lines += 1;
        }
    }
    Ok(FileText {
        lines,
        redacted_lines,
    })
}

pub fn file_on_disk(worktree: &Path, path: &str) -> Result<PathBuf> {
    plain_path(path)?;
    disk_file(worktree, path)?.ok_or_else(|| refused(path, "not_found"))
}

fn disk_file(worktree: &Path, path: &str) -> Result<Option<PathBuf>> {
    let unreadable = |error: std::io::Error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot read the file").caused_by(error)
    };
    let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
    let top = Path::new(top.trim_end_matches('\n')).canonicalize();
    let file = top.map_err(unreadable)?.join(path);
    let real = match file.canonicalize() {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        real => real.map_err(unreadable)?,
    };
    if real != file || !file.is_file() {
        return Err(refused(path, "not_a_file"));
    }
    Ok(Some(file))
}

fn revision_of(worktree: &Path, version: &FileVersion) -> Result<Option<String>> {
    Ok(Some(match version {
        FileVersion::Worktree => return Ok(None),
        FileVersion::Head => "HEAD".to_owned(),
        FileVersion::Staged => ":0".to_owned(),
        FileVersion::Commit { commit } => commit_id(worktree, commit)?,
        FileVersion::Branch { branch } => {
            let name = format!("refs/heads/{branch}");
            let tip = read(worktree, &["show-ref", "--verify", "--hash", &name]);
            let tip = tip.map_err(|_| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    format!("branch {branch:?} was not found"),
                )
            })?;
            tip.trim_end().to_owned()
        }
    }))
}

fn object_of(worktree: &Path, path: &str, version: &FileVersion) -> Result<Option<String>> {
    let revision = revision_of(worktree, version)?;
    Ok(revision.map(|revision| format!("{revision}:{path}")))
}

pub fn image_version(worktree: &Path, path: &str, version: &FileVersion) -> Result<Option<Image>> {
    open_path(path)?;
    let unreadable = |error: anyhow::Error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot read the image").caused_by(error)
    };
    let bytes = if let Some(object) = object_of(worktree, path, version)? {
        let named = ["rev-parse", "--verify", "--quiet", &object];
        let Ok(blob) = read(worktree, &named) else {
            return Ok(None);
        };
        let blob = blob.trim_end();
        let size = read(worktree, &["cat-file", "-s", blob])?;
        if size.trim_end().parse().unwrap_or(u64::MAX) > MAX_IMAGE_BYTES {
            return Err(refused(path, "too_large"));
        }
        let args = ["cat-file", "blob", blob];
        let most = MAX_IMAGE_BYTES as usize;
        let done = read_git_as_user(&args, worktree, IMAGE_LIMIT, &[], &[], most);
        let done = done.map_err(unreadable)?;
        require(done.success, ErrorCode::WorkspaceUnreadable, || {
            done.stderr.trim().to_owned()
        })?;
        done.stdout
    } else {
        let Some(file) = disk_file(worktree, path)? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        fs::File::open(&file)
            .and_then(|source| source.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|error| unreadable(error.into()))?;
        if bytes.len() as u64 > MAX_IMAGE_BYTES {
            return Err(refused(path, "too_large"));
        }
        bytes
    };
    let media_type = media_type(&bytes).ok_or_else(|| refused(path, "not an image"))?;
    Ok(Some(Image { media_type, bytes }))
}

fn media_type(bytes: &[u8]) -> Option<&'static str> {
    let starts = |mark: &[u8]| bytes.starts_with(mark);
    let boxed = |mark: &[u8]| bytes.get(8..12) == Some(mark);
    if starts(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if starts(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        Some("image/gif")
    } else if starts(b"RIFF") && boxed(b"WEBP") {
        Some("image/webp")
    } else if starts(b"\0\0\x01\0") {
        Some("image/x-icon")
    } else if bytes.get(4..8) == Some(b"ftyp") && boxed(b"avif") {
        Some("image/avif")
    } else {
        None
    }
}

pub fn blame(worktree: &Path, path: &str) -> Result<Blame> {
    plain_path(path)?;
    let unreadable = |reason: &str| Error::new(ErrorCode::WorkspaceUnreadable, reason);
    let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
    let top = Path::new(top.trim_end_matches('\n'));
    let (file, _) = read_file(top, path)?;
    let mut found = Blame {
        commits: Vec::new(),
        lines: vec![None; file.lines.len()],
    };
    if read(top, &["ls-tree", "-z", "HEAD", "--", path]).is_ok_and(|listed| listed.is_empty()) {
        return Ok(found);
    }
    let args = ["blame", "--incremental", "--no-textconv", "--", path];
    let done = run_git(&args, top, BLAME_LIMIT).map_err(|error| unreadable(&error.to_string()))?;
    require(done.success, ErrorCode::WorkspaceUnreadable, || {
        done.stderr.trim().to_owned()
    })?;
    require(
        !done.stdout_truncated,
        ErrorCode::WorkspaceUnreadable,
        || "the blame of this file exceeded the size limit".to_owned(),
    )?;
    let mut known = BTreeMap::<&str, usize>::new();
    let mut at = None;
    let mut starts_group = true;
    for line in done.stdout.lines() {
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        if starts_group {
            starts_group = false;
            let numbers = value.split(' ').map(str::parse).collect::<Vec<_>>();
            let [Ok(_), Ok(first), Ok(count)] = numbers[..] else {
                return Err(unreadable("cannot read the blame of this file"));
            };
            at = key.bytes().any(|byte| byte != b'0').then(|| {
                *known.entry(key).or_insert_with(|| {
                    found.commits.push(BlamedCommit {
                        id: key.to_owned(),
                        ..BlamedCommit::default()
                    });
                    found.commits.len() - 1
                })
            });
            let first: usize = first;
            for slot in found
                .lines
                .iter_mut()
                .skip(first.saturating_sub(1))
                .take(count)
            {
                *slot = at;
            }
            continue;
        }
        starts_group = key == "filename";
        let Some(commit) = at.and_then(|at| found.commits.get_mut(at)) else {
            continue;
        };
        match key {
            "author" => value.clone_into(&mut commit.author),
            "author-time" => commit.authored_at = value.parse().unwrap_or(0),
            "summary" => value.clone_into(&mut commit.subject),
            _ => {}
        }
    }
    Ok(found)
}

fn plain_path(path: &str) -> Result<()> {
    let mut parts = Path::new(path).components();
    require(
        !path.is_empty() && parts.all(|part| matches!(part, Component::Normal(_))),
        ErrorCode::InvalidArgument,
        || format!("{path:?} is not a file of this repository"),
    )
}

fn full_id(commit: &str) -> Result<()> {
    require(
        commit.len() >= 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()),
        ErrorCode::InvalidArgument,
        || format!("{commit:?} is not a full commit id"),
    )
}

pub(crate) fn commit_id(worktree: &Path, commit: &str) -> Result<String> {
    let refuse = || {
        Error::new(
            ErrorCode::InvalidArgument,
            format!("{commit:?} is not a commit of this repository"),
        )
    };
    full_id(commit)?;
    let object = format!("{commit}^{{commit}}");
    let found = read(worktree, &["rev-parse", "--verify", "--quiet", &object]);
    Ok(found.map_err(|_| refuse())?.trim_end().to_owned())
}

fn parse_commit(line: &str) -> Result<Commit> {
    let fields = line.splitn(6, FIELD).collect::<Vec<_>>();
    let [id, parents, author, time, refs, subject] = fields[..] else {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot read the commit list",
        ));
    };
    let names = refs.split(", ").filter_map(|name| {
        let name = name.strip_prefix("HEAD -> ").unwrap_or(name);
        let name = name.strip_prefix("tag: ").unwrap_or(name);
        let kinds = ["refs/heads/", "refs/remotes/", "refs/tags/"];
        kinds.iter().find_map(|kind| name.strip_prefix(kind))
    });
    Ok(Commit {
        id: id.to_owned(),
        parents: parents.split_whitespace().map(str::to_owned).collect(),
        author: author.to_owned(),
        authored_at: time.parse().unwrap_or(0),
        refs: names
            .filter(|name| !name.ends_with("/HEAD"))
            .map(str::to_owned)
            .collect(),
        subject: subject.to_owned(),
    })
}
