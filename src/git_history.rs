use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{DiffReport, OmittedFile, diff_between, read};
use crate::process::{EMPTY_TREE, run_git};
use crate::workspace::{REDACTED, diff_skip_reason, is_config_path, read_file, secret_lines};

const FIELD: char = '\u{1f}';
pub const MAX_COMMITS: usize = 2000;
const BLAME_LIMIT: Duration = Duration::from_secs(30);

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
        let hidden = spaced.files.iter().map(|file| file.path.as_str());
        let hidden = hidden
            .filter(|path| !kept.contains(path))
            .map(|path| OmittedFile {
                path: path.to_owned(),
                reason: "whitespace_only".to_owned(),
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

pub fn file_version(worktree: &Path, path: &str, version: &FileVersion) -> Result<FileText> {
    plain_path(path)?;
    let refuse = |reason: &str| {
        Error::new(
            ErrorCode::InvalidArgument,
            format!("{path:?} is not shown: {reason}"),
        )
    };
    if let Some(reason) = diff_skip_reason(path) {
        return Err(refuse(reason));
    }
    let revision = match version {
        FileVersion::Worktree => {
            let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
            let (file, redacted_lines) = read_file(Path::new(top.trim_end_matches('\n')), path)?;
            return Ok(FileText {
                lines: file.lines,
                redacted_lines,
            });
        }
        FileVersion::Staged => ":0".to_owned(),
        FileVersion::Commit { commit } => commit_id(worktree, commit)?,
        FileVersion::Branch { branch } => {
            let name = format!("refs/heads/{branch}");
            let tip = read(worktree, &["show-ref", "--verify", "--hash", &name]);
            let tip = tip.map_err(|_| refuse("the branch was not found"))?;
            tip.trim_end().to_owned()
        }
    };
    let text = read(
        worktree,
        &["cat-file", "blob", &format!("{revision}:{path}")],
    )?;
    if text.contains('\0') {
        return Err(refuse("not_text"));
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

pub(crate) fn commit_id(worktree: &Path, commit: &str) -> Result<String> {
    let refuse = || {
        Error::new(
            ErrorCode::InvalidArgument,
            format!("{commit:?} is not a commit of this repository"),
        )
    };
    require(
        commit.len() >= 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()),
        ErrorCode::InvalidArgument,
        || format!("{commit:?} is not a full commit id"),
    )?;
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
