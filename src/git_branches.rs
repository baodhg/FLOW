use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{checked_out_branch, read};
use crate::git_history::commit_id;
use crate::git_write::{HOOK_LIMIT, LOCAL_LIMIT, Pending, Writer, pending, without_credentials};

const REMOTE_LIMIT: Duration = Duration::from_secs(300);
const FIELD: char = '\u{1f}';

#[derive(Clone, Debug, Serialize)]
pub struct Branches {
    pub local: Vec<LocalBranch>,
    pub remote: Vec<String>,
    pub stashes: Vec<Stash>,
    pub push_target: Option<PushTarget>,
}

#[derive(Clone, Debug, Serialize)]
pub struct LocalBranch {
    pub name: String,
    pub commit: String,
    pub upstream: Option<String>,
    pub worktree: Option<String>,
    pub committed_at: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Stash {
    pub commit: String,
    pub message: String,
    pub created_at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PushTarget {
    pub remote: String,
    pub address: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictSide {
    Current,
    Incoming,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GitAction {
    Switch {
        branch: String,
    },
    CreateBranch {
        name: String,
        from: Option<String>,
    },
    Merge {
        branch: String,
    },
    Rebase {
        onto: String,
    },
    CherryPick {
        commit: String,
    },
    Revert {
        commit: String,
    },
    Continue,
    Abort,
    Resolve {
        path: String,
        side: ConflictSide,
    },
    Stash {
        message: String,
    },
    Unstash {
        commit: String,
    },
    DropStash {
        commit: String,
    },
    RestoreStash {
        commit: String,
        message: String,
    },
    DeleteBranch {
        branch: String,
        commit: String,
        loses_commits: bool,
    },
    RestoreBranch {
        branch: String,
        commit: String,
        upstream: Option<String>,
    },
    Fetch,
    Pull,
    Push,
    Sync,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GitOutcome {
    Done,
    Conflicted,
    LosesCommits(usize),
}

impl GitAction {
    pub fn disturbs_agents(&self) -> bool {
        !matches!(
            self,
            Self::Fetch
                | Self::Push
                | Self::Continue
                | Self::Resolve { .. }
                | Self::DropStash { .. }
                | Self::RestoreStash { .. }
                | Self::DeleteBranch { .. }
                | Self::RestoreBranch { .. }
        )
    }
}

pub fn branches(worktree: &Path) -> Result<Branches> {
    let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
    let top = top.trim_end_matches('\n');
    let refs = read(
        worktree,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)%1f%(upstream:short)%1f%(worktreepath)%1f%(committerdate:unix)%1f%(symref)%1f%(objectname)",
            "refs/heads",
            "refs/remotes",
        ],
    )?;
    let mut found = Branches {
        local: Vec::new(),
        remote: Vec::new(),
        stashes: stashes(worktree)?,
        push_target: push_target(worktree)?,
    };
    for line in refs.lines() {
        let fields = line.split(FIELD).collect::<Vec<_>>();
        let [name, upstream, tree, time, symref, commit] = fields[..] else {
            return Err(Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot read the branch list",
            ));
        };
        let filled = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        if let Some(name) = name.strip_prefix("refs/heads/") {
            found.local.push(LocalBranch {
                name: name.to_owned(),
                commit: commit.to_owned(),
                upstream: filled(upstream),
                worktree: filled(tree).filter(|tree| tree != top),
                committed_at: time.parse().unwrap_or(0),
            });
        } else if let Some(name) = name.strip_prefix("refs/remotes/")
            && symref.is_empty()
        {
            found.remote.push(name.to_owned());
        }
    }
    Ok(found)
}

fn stashes(worktree: &Path) -> Result<Vec<Stash>> {
    let listed = read(
        worktree,
        &["stash", "list", "-z", "--format=%H%x1f%ct%x1f%gs"],
    )?;
    let entries = listed.split_terminator('\0').filter_map(|entry| {
        let mut fields = entry.splitn(3, FIELD);
        Some(Stash {
            commit: fields.next()?.to_owned(),
            created_at: fields.next()?.parse().ok()?,
            message: fields.next()?.to_owned(),
        })
    });
    Ok(entries.collect())
}

pub(crate) fn push_target(worktree: &Path) -> Result<Option<PushTarget>> {
    let remotes = read(worktree, &["remote"])?;
    let remotes = remotes.lines().collect::<Vec<_>>();
    let configured = checked_out_branch(worktree).and_then(|branch| {
        let key = format!("branch.{branch}.remote");
        read(worktree, &["config", "--get", &key]).ok()
    });
    let configured = configured.as_deref().map(str::trim_end);
    let remote = configured
        .filter(|remote| remotes.contains(remote))
        .or_else(|| remotes.iter().copied().find(|remote| *remote == "origin"))
        .or_else(|| (remotes.len() == 1).then(|| remotes[0]));
    let Some(remote) = remote else {
        return Ok(None);
    };
    let address = read(worktree, &["remote", "get-url", "--push", remote])?;
    Ok(Some(PushTarget {
        remote: remote.to_owned(),
        address: without_credentials(address.trim_end()),
    }))
}

impl Writer<'_> {
    pub fn act(&self, action: &GitAction, expected: Option<&str>) -> Result<GitOutcome> {
        require(
            checked_out_branch(&self.top).as_deref() == expected,
            ErrorCode::InvalidArgument,
            || "the worktree switched branches; read the changes again".to_owned(),
        )?;
        if let GitAction::DeleteBranch {
            branch,
            commit,
            loses_commits: false,
        } = action
        {
            let lost = self.commits_only_on(branch, commit)?;
            if lost > 0 {
                return Ok(GitOutcome::LosesCommits(lost));
            }
        }
        let done = self.start(action);
        let Err(error) = done else {
            return Ok(GitOutcome::Done);
        };
        let can_conflict = matches!(
            action,
            GitAction::Merge { .. }
                | GitAction::Rebase { .. }
                | GitAction::CherryPick { .. }
                | GitAction::Revert { .. }
                | GitAction::Continue
                | GitAction::Unstash { .. }
                | GitAction::Pull
                | GitAction::Sync
        );
        if can_conflict && !self.text(&["ls-files", "--unmerged"])?.is_empty() {
            return Ok(GitOutcome::Conflicted);
        }
        Err(error)
    }

    fn start(&self, action: &GitAction) -> Result<()> {
        let run = |args: &[&str], limit| self.run(args, &[], limit).map(drop);
        match action {
            GitAction::Switch { branch } => {
                self.branch(branch, &["refs/heads"])?;
                run(&["switch", "--no-guess", branch], HOOK_LIMIT)
            }
            GitAction::CreateBranch { name, from } => {
                self.new_name(name)?;
                let mut args = vec!["switch", "--create", name];
                if let Some(from) = from {
                    self.branch(from, &["refs/heads", "refs/remotes"])?;
                    args.push(from);
                }
                run(&args, HOOK_LIMIT)
            }
            GitAction::Merge { branch } => {
                self.branch(branch, &["refs/heads", "refs/remotes"])?;
                run(&["merge", "--no-edit", branch], HOOK_LIMIT)
            }
            GitAction::Rebase { onto } => {
                self.branch(onto, &["refs/heads", "refs/remotes"])?;
                run(&["rebase", onto], HOOK_LIMIT)
            }
            GitAction::CherryPick { commit } => self.replay(&["cherry-pick"], commit),
            GitAction::Revert { commit } => self.replay(&["revert", "--no-edit"], commit),
            GitAction::Continue => run(&[self.operation()?, "--continue"], HOOK_LIMIT),
            GitAction::Abort => run(&[self.operation()?, "--abort"], HOOK_LIMIT),
            GitAction::Resolve { path, side } => {
                self.locate(path)?;
                let (flag, stage) = match side {
                    ConflictSide::Current => ("--ours", "2"),
                    ConflictSide::Incoming => ("--theirs", "3"),
                };
                let unmerged = self.text(&["ls-files", "--unmerged", "--", path])?;
                require(!unmerged.is_empty(), ErrorCode::InvalidArgument, || {
                    format!("{path} has no conflict")
                })?;
                let mut stages = unmerged
                    .lines()
                    .filter_map(|line| line.split('\t').next()?.split(' ').nth(2));
                if !stages.any(|found| found == stage) {
                    return self.quiet(&["rm", "--quiet", "--force", "--", path]);
                }
                self.quiet(&["checkout", flag, "--", path])?;
                self.quiet(&["add", "--", path])
            }
            GitAction::Stash { message } => {
                let before = stashes(&self.top)?.len();
                let mut args = vec!["stash", "push", "--include-untracked"];
                if !message.trim().is_empty() {
                    args.extend(["--message", message]);
                }
                run(&args, LOCAL_LIMIT)?;
                require(
                    stashes(&self.top)?.len() > before,
                    ErrorCode::InvalidArgument,
                    || "there is no change to stash".to_owned(),
                )
            }
            GitAction::Unstash { commit } => {
                run(&["stash", "pop", &self.stash(commit)?], LOCAL_LIMIT)
            }
            GitAction::DropStash { commit } => {
                run(&["stash", "drop", &self.stash(commit)?], LOCAL_LIMIT)
            }
            GitAction::RestoreStash { commit, message } => {
                require(
                    self.stash(commit).is_err(),
                    ErrorCode::InvalidArgument,
                    || "the stash is already there".to_owned(),
                )?;
                let id = commit_id(&self.top, commit)?;
                run(&["stash", "store", "--message", message, &id], LOCAL_LIMIT)
            }
            GitAction::DeleteBranch { branch, commit, .. } => {
                self.at_tip(branch, commit)?;
                run(&["branch", "-D", branch], LOCAL_LIMIT)
            }
            GitAction::RestoreBranch {
                branch,
                commit,
                upstream,
            } => {
                self.new_name(branch)?;
                let id = commit_id(&self.top, commit)?;
                run(&["branch", "--no-track", branch, &id], LOCAL_LIMIT)?;
                match upstream {
                    Some(from) if self.branch(from, &["refs/heads", "refs/remotes"]).is_ok() => {
                        let place = format!("--set-upstream-to={from}");
                        run(&["branch", &place, branch], LOCAL_LIMIT)
                    }
                    _ => Ok(()),
                }
            }
            GitAction::Fetch => run(&["fetch"], REMOTE_LIMIT),
            GitAction::Pull => self.pull(),
            GitAction::Push => self.push(),
            GitAction::Sync => {
                if self.sync_changes_files()? {
                    self.pull()?;
                }
                self.push()
            }
        }
    }

    pub fn sync_changes_files(&self) -> Result<bool> {
        self.run(&["fetch"], &[], REMOTE_LIMIT)?;
        let incoming = self.text(&["rev-list", "--count", "HEAD..@{upstream}"])?;
        Ok(incoming != "0")
    }

    fn pull(&self) -> Result<()> {
        let branch = checked_out_branch(&self.top).unwrap_or_default();
        let own = format!("branch.{branch}.rebase");
        let is_set = |key: &str| self.text(&["config", "--get", key]).is_ok();
        let has_choice = ["pull.rebase", "pull.ff", &own].into_iter().any(is_set);
        let mut args = vec!["pull", "--no-edit"];
        if !has_choice {
            args.push("--no-rebase");
        }
        self.run(&args, &[], HOOK_LIMIT).map(drop)
    }

    fn new_name(&self, name: &str) -> Result<()> {
        require(
            !name.starts_with('-') && self.quiet(&["check-ref-format", "--branch", name]).is_ok(),
            ErrorCode::InvalidArgument,
            || format!("{name:?} is not a valid branch name"),
        )
    }

    fn at_tip(&self, branch: &str, commit: &str) -> Result<()> {
        self.branch(branch, &["refs/heads"])?;
        let tip = self.text(&["rev-parse", &format!("refs/heads/{branch}")])?;
        require(tip == commit, ErrorCode::InvalidArgument, || {
            format!("branch {branch:?} moved; read the branches again")
        })
    }

    fn commits_only_on(&self, branch: &str, commit: &str) -> Result<usize> {
        self.at_tip(branch, commit)?;
        let others = format!("--exclude={branch}");
        let args = ["rev-list", "--count", commit, "--not", &others];
        let count = self.text(&[&args[..], &["--branches", "--remotes", "--tags"]].concat())?;
        count.parse().map_err(|_| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot count the commits of the branch",
            )
        })
    }

    fn stash(&self, commit: &str) -> Result<String> {
        let listed = stashes(&self.top)?;
        let at = listed.iter().position(|stash| stash.commit == commit);
        at.map(|at| format!("stash@{{{at}}}"))
            .ok_or_else(|| Error::new(ErrorCode::InvalidArgument, "the stash is no longer there"))
    }

    fn replay(&self, command: &[&str], commit: &str) -> Result<()> {
        let id = commit_id(&self.top, commit)?;
        let parents = self.text(&["rev-list", "--parents", "--max-count=1", &id])?;
        let mut args = command.to_vec();
        if parents.split(' ').count() > 2 {
            args.extend(["--mainline", "1"]);
        }
        args.push(&id);
        self.run(&args, &[], HOOK_LIMIT).map(drop)
    }

    fn push(&self) -> Result<()> {
        let refuse = |reason: &str| Error::new(ErrorCode::InvalidArgument, reason);
        let branch = checked_out_branch(&self.top)
            .ok_or_else(|| refuse("check out a branch before pushing"))?;
        let target = push_target(&self.top)?
            .ok_or_else(|| refuse("the repository has no remote to push to"))?;
        let merge = self
            .text(&["config", "--get", &format!("branch.{branch}.merge")])
            .unwrap_or_default();
        let into = if merge.starts_with("refs/heads/") {
            merge
        } else {
            format!("refs/heads/{branch}")
        };
        let refspec = format!("refs/heads/{branch}:{into}");
        self.run(
            &[
                "push",
                "--no-force",
                "--set-upstream",
                &target.remote,
                &refspec,
            ],
            &[],
            HOOK_LIMIT,
        )
        .map(drop)
    }

    fn branch(&self, name: &str, folders: &[&str]) -> Result<()> {
        let exists = |folder: &&str| {
            let full = format!("{folder}/{name}");
            self.quiet(&["show-ref", "--verify", "--quiet", &full])
                .is_ok()
        };
        require(
            !name.starts_with('-') && folders.iter().any(exists),
            ErrorCode::InvalidArgument,
            || format!("branch {name:?} was not found"),
        )
    }

    fn operation(&self) -> Result<&'static str> {
        match pending(&self.top)? {
            Some(Pending::Merge) => Ok("merge"),
            Some(Pending::Rebase) => Ok("rebase"),
            Some(Pending::CherryPick) => Ok("cherry-pick"),
            Some(Pending::Revert) => Ok("revert"),
            None => Err(Error::new(
                ErrorCode::InvalidArgument,
                "no merge or rebase is in progress",
            )),
        }
    }
}
