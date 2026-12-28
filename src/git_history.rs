use std::collections::BTreeSet;
use std::path::{Component, Path};

use serde::Serialize;

use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{DiffReport, OmittedFile, diff_between, read};
use crate::process::EMPTY_TREE;

const FIELD: char = '\u{1f}';
pub const MAX_COMMITS: usize = 2000;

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

const FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s";

pub fn history(
    worktree: &Path,
    path: Option<&str>,
    limit: usize,
    all_branches: bool,
) -> Result<History> {
    let limit = limit.clamp(1, MAX_COMMITS);
    if let Some(path) = path {
        let mut parts = Path::new(path).components();
        require(
            !path.is_empty() && parts.all(|part| matches!(part, Component::Normal(_))),
            ErrorCode::InvalidArgument,
            || format!("{path:?} is not a file of this repository"),
        )?;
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
