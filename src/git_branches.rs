use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{checked_out_branch, read};
use crate::git_history::commit_id;
use crate::git_write::{
    HOOK_LIMIT, LOCAL_LIMIT, PATCH_OPTIONS, Pending, Writer, pending, without_credentials,
};

const REMOTE_LIMIT: Duration = Duration::from_secs(300);
const CONFIRM_LIMIT: Duration = Duration::from_secs(30);
const TRIES: u32 = 4;
const PAUSE: Duration = Duration::from_millis(100);
const TRACKING: &str = "refs/remotes/";
const LOCAL: &str = "refs/heads/";
const SHORT: usize = 7;
const PINNED: &str = "-0-g";
const PINNED_LENGTH: usize = 12;
const MAX_OUTGOING: usize = 100;
const FIELD: char = '\u{1f}';

#[derive(PartialEq)]
struct Work {
    patch: Option<String>,
    words: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Branches {
    pub local: Vec<LocalBranch>,
    pub remote: Vec<RemoteBranch>,
    pub stashes: Vec<Stash>,
    pub push_target: Option<PushTarget>,
    pub outgoing: Option<Outgoing>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outgoing {
    pub branch: String,
    pub commit: String,
    pub commits: Vec<OutgoingCommit>,
    pub omitted: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OutgoingCommit {
    pub id: String,
    pub subject: String,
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
pub struct RemoteBranch {
    pub name: String,
    pub commit: String,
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
    pub addresses: Vec<String>,
    pub fetch_address: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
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
        commit: String,
    },
    Rebase {
        onto: String,
        commit: String,
    },
    CherryPick {
        commit: String,
    },
    Revert {
        commit: String,
    },
    Continue,
    Skip,
    Abort,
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
    Push {
        branch: String,
        commit: String,
        to: Vec<String>,
    },
    Sync {
        branch: String,
        commit: String,
        to: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GitOutcome {
    Done,
    Conflicted,
    LosesCommits(usize),
    NewCommits(usize),
}

impl GitAction {
    pub fn name(&self) -> String {
        let action = serde_json::to_value(self).unwrap_or_default();
        action["kind"].as_str().unwrap_or("git").replace('_', " ")
    }

    pub fn uses_stashes(&self) -> bool {
        matches!(
            self,
            Self::Stash { .. }
                | Self::Unstash { .. }
                | Self::DropStash { .. }
                | Self::RestoreStash { .. }
        )
    }

    pub fn only_moves_commits(&self) -> bool {
        matches!(self, Self::Fetch | Self::Push { .. })
    }

    pub fn disturbs_agents(&self) -> bool {
        !matches!(
            self,
            Self::Fetch
                | Self::Push { .. }
                | Self::Continue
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
    let writer = Writer::open(worktree, &[])?;
    let push_target = writer.push_target(checked_out_branch(&writer.top).as_deref())?;
    let mut found = Branches {
        outgoing: match &push_target {
            Some(target) => writer.outgoing(&target.remote)?,
            None => None,
        },
        local: Vec::new(),
        remote: Vec::new(),
        stashes: stashes(worktree)?,
        push_target,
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
            found.remote.push(RemoteBranch {
                name: name.to_owned(),
                commit: commit.to_owned(),
            });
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
    let writer = Writer::open(worktree, &[])?;
    writer.push_target(checked_out_branch(&writer.top).as_deref())
}

pub(crate) fn without_pin(name: &str) -> &str {
    match name.rsplit_once(PINNED) {
        Some((branch, commit))
            if commit.len() == PINNED_LENGTH
                && commit.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
        {
            branch
        }
        _ => name,
    }
}

enum Landing {
    Landed(String),
    Missing,
    Refused,
    Unknown,
}

impl Writer<'_> {
    fn outgoing(&self, remote: &str) -> Result<Option<Outgoing>> {
        let Some(branch) = checked_out_branch(&self.top) else {
            return Ok(None);
        };
        let Some(commit) = self.tip(&format!("{LOCAL}{branch}")) else {
            return Ok(None);
        };
        let base = self
            .tip(&format!("{TRACKING}{remote}/{branch}"))
            .unwrap_or_else(|| format!("--remotes={remote}"));
        let range = [&*commit, "--not", &*base];
        let most = format!("--max-count={MAX_OUTGOING}");
        let listed = [
            &["log", "--no-show-signature", "--format=%H%x1f%s", &most],
            &range[..],
        ];
        let listed = self.text(&listed.concat())?;
        let commits = listed.lines().filter_map(|line| {
            let (id, subject) = line.split_once(FIELD)?;
            Some(OutgoingCommit {
                id: id.to_owned(),
                subject: subject.to_owned(),
            })
        });
        let commits = commits.collect::<Vec<_>>();
        let total = self.text(&[&["rev-list", "--count"], &range[..]].concat())?;
        let total: usize = total.parse().unwrap_or(commits.len());
        Ok(Some(Outgoing {
            branch,
            commit,
            omitted: total.saturating_sub(commits.len()),
            commits,
        }))
    }

    fn push_target(&self, branch: Option<&str>) -> Result<Option<PushTarget>> {
        let remotes = self.text(&["remote"])?;
        let remotes = remotes.lines().collect::<Vec<_>>();
        let configured = branch.and_then(|branch| {
            let key = format!("branch.{branch}.remote");
            self.text(&["config", "--get", &key]).ok()
        });
        let remote = configured
            .as_deref()
            .filter(|remote| remotes.contains(remote))
            .or_else(|| remotes.iter().copied().find(|remote| *remote == "origin"))
            .or_else(|| (remotes.len() == 1).then(|| remotes[0]));
        let Some(remote) = remote else {
            return Ok(None);
        };
        let addresses = self.push_addresses(remote)?;
        let fetch_address = self.text(&["remote", "get-url", remote])?;
        Ok(Some(PushTarget {
            remote: remote.to_owned(),
            addresses: addresses
                .iter()
                .map(|one| without_credentials(one))
                .collect(),
            fetch_address: without_credentials(&fetch_address),
        }))
    }

    fn push_addresses(&self, remote: &str) -> Result<Vec<String>> {
        let listed = self.text(&["remote", "get-url", "--push", "--all", remote])?;
        Ok(listed.lines().map(str::to_owned).collect())
    }

    fn shown_target(&self, branch: &str, shown: &[String]) -> Result<PushTarget> {
        let target = self.push_target(Some(branch))?.ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "the repository has no remote to push to",
            )
        })?;
        require(
            target.addresses == shown,
            ErrorCode::InvalidArgument,
            || {
                format!(
                    "the push destination changed to {}; check it and push again",
                    target.addresses.join(", ")
                )
            },
        )?;
        Ok(target)
    }

    pub fn act(&self, action: &GitAction, expected: Option<&str>) -> Result<GitOutcome> {
        let names_its_branch = matches!(action, GitAction::Push { .. } | GitAction::Sync { .. });
        require(
            names_its_branch || checked_out_branch(&self.top).as_deref() == expected,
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
        if matches!(action, GitAction::Skip) {
            require(
                pending(&self.top)? != Some(Pending::Merge),
                ErrorCode::InvalidArgument,
                || "a merge has no commit to skip".to_owned(),
            )?;
        }
        let done = self.start(action);
        let error = match done {
            Ok(outcome) => return Ok(outcome),
            Err(error) => error,
        };
        let can_conflict = matches!(
            action,
            GitAction::Merge { .. }
                | GitAction::Rebase { .. }
                | GitAction::CherryPick { .. }
                | GitAction::Revert { .. }
                | GitAction::Continue
                | GitAction::Skip
                | GitAction::Unstash { .. }
                | GitAction::Pull
                | GitAction::Sync { .. }
        );
        if can_conflict && !self.text(&["ls-files", "--unmerged"])?.is_empty() {
            return Ok(GitOutcome::Conflicted);
        }
        Err(error)
    }

    fn start(&self, action: &GitAction) -> Result<GitOutcome> {
        let run = |args: &[&str], limit| self.run(args, &[], limit).map(drop);
        let done = match action {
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
            GitAction::Merge { branch, commit } => return self.merge(branch, commit),
            GitAction::Rebase { onto, commit } => return self.rebase(onto, commit),
            GitAction::CherryPick { commit } => self.replay(&["cherry-pick"], commit),
            GitAction::Revert { commit } => self.replay(&["revert", "--no-edit"], commit),
            GitAction::Continue => run(&[self.operation()?, "--continue"], HOOK_LIMIT),
            GitAction::Skip => run(&[self.operation()?, "--skip"], HOOK_LIMIT),
            GitAction::Abort => run(&[self.operation()?, "--abort"], HOOK_LIMIT),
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
                let restored = format!("{branch} is restored");
                match upstream {
                    Some(from) if self.branch(from, &["refs/heads", "refs/remotes"]).is_ok() => {
                        let place = format!("--set-upstream-to={from}");
                        run(&["branch", &place, branch], LOCAL_LIMIT).map_err(|error| {
                            Error::partly_done(&restored, "its upstream is not set", error)
                        })
                    }
                    _ => Ok(()),
                }
            }
            GitAction::Fetch => self.fetching(&["fetch"], REMOTE_LIMIT),
            GitAction::Pull => self.pull(),
            GitAction::Push { branch, commit, to } => self.push(branch, commit, to),
            GitAction::Sync { branch, commit, to } => return self.sync(branch, commit, to),
        };
        done.map(|()| GitOutcome::Done)
    }

    fn fetching(&self, args: &[&str], limit: Duration) -> Result<()> {
        self.repeating(args, limit, |reason| reason.contains(TRACKING))
    }

    fn repeating(
        &self,
        args: &[&str],
        limit: Duration,
        is_passing: impl Fn(&str) -> bool,
    ) -> Result<()> {
        let mut attempt = 1;
        loop {
            match self.run(args, &[], limit) {
                Err(error) if attempt < TRIES && is_passing(&error.to_string()) => {
                    thread::sleep(PAUSE * attempt);
                    attempt += 1;
                }
                done => return done.map(drop),
            }
        }
    }

    pub fn sync_changes_files(&self, branch: &str) -> Result<bool> {
        self.fetching(&["fetch"], REMOTE_LIMIT)?;
        let incoming = self.text(&[
            "rev-list",
            "--count",
            &format!("{LOCAL}{branch}..{branch}@{{upstream}}"),
        ])?;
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
        self.fetching(&args, HOOK_LIMIT)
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

    fn merge(&self, branch: &str, commit: &str) -> Result<GitOutcome> {
        let (id, place) = self.shown_on(branch, commit)?;
        let kind = match place.starts_with(LOCAL) {
            true => "branch",
            false => "remote-tracking branch",
        };
        let source = format!("{id}\t\t{kind} '{branch}' of .\n");
        let title = ["fmt-merge-msg", "--no-log"];
        let title = self.run(&title, source.as_bytes(), LOCAL_LIMIT)?;
        let title = String::from_utf8_lossy(&title);
        let source = self.named(branch, &id);
        self.run(&["merge", "-m", title.trim(), &source], &[], HOOK_LIMIT)?;
        self.left_behind(&id, &place)
    }

    fn rebase(&self, onto: &str, commit: &str) -> Result<GitOutcome> {
        let (id, place) = self.shown_on(onto, commit)?;
        self.run(&["rebase", &self.named(onto, &id)], &[], HOOK_LIMIT)?;
        self.left_behind(&id, &place)
    }

    fn shown_on(&self, branch: &str, commit: &str) -> Result<(String, String)> {
        let folder = match self.branch(branch, &["refs/heads"]) {
            Ok(()) => LOCAL,
            Err(_) => TRACKING,
        };
        self.branch(branch, &["refs/heads", "refs/remotes"])?;
        let place = format!("{folder}{branch}");
        Ok((self.reached_by(&place, branch, commit)?, place))
    }

    fn named(&self, branch: &str, commit: &str) -> String {
        let name = format!("{branch}{PINNED}{}", &commit[..PINNED_LENGTH]);
        match self.tip(&name).as_deref() == Some(commit) {
            true => name,
            false => commit.to_owned(),
        }
    }

    fn left_behind(&self, commit: &str, place: &str) -> Result<GitOutcome> {
        Ok(match self.count(&[place, "--not", commit])? {
            0 => GitOutcome::Done,
            newer => GitOutcome::NewCommits(newer),
        })
    }

    fn on_branch(&self, branch: &str, commit: &str) -> Result<String> {
        self.branch(branch, &["refs/heads"])?;
        self.reached_by(&format!("{LOCAL}{branch}"), branch, commit)
    }

    fn reached_by(&self, place: &str, branch: &str, commit: &str) -> Result<String> {
        let id = commit_id(&self.top, commit)?;
        let is_there = self.quiet(&["merge-base", "--is-ancestor", &id, place]);
        require(is_there.is_ok(), ErrorCode::InvalidArgument, || {
            let short = &id[..SHORT];
            format!(
                "{short} is no longer on {branch}: its history was rewritten; read the commits again"
            )
        })?;
        Ok(id)
    }

    fn sync(&self, branch: &str, commit: &str, shown: &[String]) -> Result<GitOutcome> {
        self.shown_target(branch, shown)?;
        let seen = self.on_branch(branch, commit)?;
        let push = |commit: &str| self.push(branch, commit, shown);
        if !self.sync_changes_files(branch)? {
            return push(&seen).map(|()| GitOutcome::Done);
        }
        require(
            checked_out_branch(&self.top).as_deref() == Some(branch),
            ErrorCode::InvalidArgument,
            || format!("the worktree left {branch}, so it cannot be pulled here"),
        )?;
        let place = format!("{LOCAL}{branch}");
        let upstream = format!("{branch}@{{upstream}}");
        let own = |tip: &str| -> Result<BTreeSet<String>> {
            let listed = self.text(&["rev-list", tip, "--not", &upstream])?;
            Ok(listed.lines().map(str::to_owned).collect())
        };
        let known = own(&seen)?;
        self.pull()?;
        let finish = || {
            let tip = self.text(&["rev-parse", &place])?;
            let unseen = self.unseen(&known, &own(&tip)?)?;
            if unseen > 0 {
                return Ok(GitOutcome::NewCommits(unseen));
            }
            push(&tip).map(|()| GitOutcome::Done)
        };
        finish().map_err(|error| Error::partly_done("the pull is done", "the push is not", error))
    }

    fn unseen(&self, known: &BTreeSet<String>, now: &BTreeSet<String>) -> Result<usize> {
        let added = self.works(now.difference(known))?;
        if added.is_empty() {
            return Ok(0);
        }
        let mut known = self.works(known.difference(now))?;
        let mut unseen = 0;
        for work in added {
            match known.iter().position(|other| *other == work) {
                Some(at) => drop(known.swap_remove(at)),
                None => unseen += 1,
            }
        }
        Ok(unseen)
    }

    fn works<'a>(&self, commits: impl Iterator<Item = &'a String>) -> Result<Vec<Work>> {
        let commits: String = commits.map(|id| format!("{id}\n")).collect();
        if commits.is_empty() {
            return Ok(Vec::new());
        }
        let log = |options: &[&str]| {
            let command = ["log", "--stdin", "--no-walk", "--no-show-signature"];
            self.run(
                &[&command, options].concat(),
                commits.as_bytes(),
                LOCAL_LIMIT,
            )
        };
        let shown = [
            "--patch",
            "--diff-merges=remerge",
            "--full-index",
            "--format=commit %H",
        ];
        let patches = log(&[&shown[..], &PATCH_OPTIONS].concat())?;
        let marks = self.run(&["patch-id", "--verbatim"], &patches, LOCAL_LIMIT)?;
        let marks = String::from_utf8_lossy(&marks);
        let marks: BTreeMap<_, _> = marks
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(mark, id)| (id, mark))
            .collect();
        let told = log(&["-z", "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%B"])?;
        let told = String::from_utf8_lossy(&told);
        let mut works = Vec::new();
        for commit in told.split_terminator('\0') {
            let mut parts = commit.splitn(3, FIELD);
            let mut part = || parts.next().unwrap_or_default();
            let (id, parents, words) = (part(), part(), part());
            let patch = marks.get(id).map(|mark| (*mark).to_owned());
            if patch.is_some() || parents.split(' ').count() != 2 {
                works.push(Work {
                    patch,
                    words: words.trim_end().to_owned(),
                });
            }
        }
        Ok(works)
    }

    fn count(&self, revisions: &[&str]) -> Result<usize> {
        self.text(&[&["rev-list", "--count"], revisions].concat())?
            .parse()
            .map_err(|_| Error::new(ErrorCode::WorkspaceUnreadable, "cannot count the commits"))
    }

    fn push(&self, branch: &str, commit: &str, shown: &[String]) -> Result<()> {
        let target = self.shown_target(branch, shown)?;
        let id = self.on_branch(branch, commit)?;
        let refspec = format!("{id}:{LOCAL}{branch}");
        let tracking = format!("{TRACKING}{}/{branch}", target.remote);
        let before = self.tip(&tracking);
        let places = self.push_addresses(&target.remote)?;
        let args = ["push", "--no-force", &target.remote, &refspec];
        if let Err(error) = self.run(&args, &[], HOOK_LIMIT) {
            let after = self.tip(&tracking);
            if after == before || after.as_ref() != Some(&id) {
                match self.landing(&places, branch, &id, &error) {
                    Landing::Landed(tip) if places.len() == 1 => {
                        self.record_landing(&tracking, before.as_deref(), &tip, &target.remote);
                        if let Err(unset) = self.follow(branch, &target.remote) {
                            let missing = format!(
                                "the upstream is not set ({unset}) and the push did not finish"
                            );
                            return Err(Error::partly_done(
                                "the remote has the commits",
                                &missing,
                                error,
                            ));
                        }
                    }
                    Landing::Landed(_) => {}
                    Landing::Missing => {
                        let reason = format!(
                            "the push did not finish, and the remote does not have the commits: {error}"
                        );
                        return Err(Error::new(error.code, reason));
                    }
                    Landing::Refused => return Err(error),
                    Landing::Unknown => {
                        let reason = format!(
                            "the push did not finish, and it is not known whether the remote has the commits; fetch to find out: {error}"
                        );
                        return Err(Error::new(ErrorCode::OutcomeUnknown, reason));
                    }
                }
            }
            let landed = match target.addresses.len() {
                1 => "the remote has the commits",
                _ => "at least one address has the commits",
            };
            return Err(Error::partly_done(landed, "the push did not finish", error));
        }
        self.follow(branch, &target.remote).map_err(|error| {
            Error::partly_done("the push is done", "the upstream is not set", error)
        })
    }

    fn record_landing(&self, tracking: &str, before: Option<&str>, tip: &str, remote: &str) {
        let key = format!("remote.{remote}.fetch");
        let mapped = format!("+{LOCAL}*:{TRACKING}{remote}/*");
        let is_mapped = self
            .text(&["config", "--get-all", &key])
            .is_ok_and(|specs| specs.lines().any(|spec| spec == mapped));
        if is_mapped {
            let _ = self.quiet(&["update-ref", tracking, tip, before.unwrap_or("")]);
        }
    }

    fn landing(&self, places: &[String], branch: &str, id: &str, error: &Error) -> Landing {
        let said = error.to_string();
        let answers = said.lines().map(str::trim_start);
        if answers.filter(|line| line.starts_with("! [")).count() >= places.len() {
            return Landing::Refused;
        }
        let place = format!("{LOCAL}{branch}");
        let mut found = Landing::Missing;
        for address in places {
            let args = ["ls-remote", "--", address, &place];
            let Ok(listed) = self.run(&args, &[], CONFIRM_LIMIT) else {
                found = Landing::Unknown;
                continue;
            };
            let listed = String::from_utf8_lossy(&listed);
            let tip = listed.lines().find_map(|line| {
                let (tip, name) = line.split_once('\t')?;
                (name == place).then_some(tip)
            });
            let Some(tip) = tip else { continue };
            if tip == id
                || self
                    .quiet(&["merge-base", "--is-ancestor", id, tip])
                    .is_ok()
            {
                return Landing::Landed(tip.to_owned());
            }
            if self.quiet(&["cat-file", "-e", tip]).is_err() {
                found = Landing::Unknown;
            }
        }
        found
    }

    fn follow(&self, branch: &str, remote: &str) -> Result<()> {
        let [from, merge] = ["remote", "merge"].map(|name| format!("branch.{branch}.{name}"));
        let place = format!("{LOCAL}{branch}");
        let is_set = |key: &str, value: &str| {
            self.text(&["config", "--get", key])
                .is_ok_and(|set| set == value)
        };
        if is_set(&from, remote) && is_set(&merge, &place) {
            return Ok(());
        }
        let tracking = format!("{TRACKING}{remote}/{branch}");
        if self.tip(&tracking).is_some() {
            let upstream = format!("--set-upstream-to={remote}/{branch}");
            return self.settle(&["branch", &upstream, branch]);
        }
        self.settle(&["config", &from, remote])?;
        self.settle(&["config", &merge, &place])
    }

    fn settle(&self, args: &[&str]) -> Result<()> {
        self.repeating(args, LOCAL_LIMIT, |_| true)
    }

    fn tip(&self, name: &str) -> Option<String> {
        self.text(&["rev-parse", "--verify", "--quiet", name]).ok()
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
