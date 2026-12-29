use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::check_log::CheckLog;
use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{DiffLine, checked_out_branch, hunk_lines, read};
use crate::git_branches::{PushTarget, push_target};
use crate::git_write::tail;
use crate::process::{Written, run_gh};

const ESCAPE_FLAG: &str = "--allow-escape-sequences";
const LIMIT: Duration = Duration::from_secs(60);
const MAX_SUBJECTS: usize = 50;
const MAX_COMMITS: usize = 100;
const CODE_LINES: usize = 5;
const LISTED: &str = r"query ($owner: String!, $name: String!, $branch: String!) {
  repository(owner: $owner, name: $name) {
    defaultBranchRef { name }
    squashMergeAllowed
    mergeCommitAllowed
    rebaseMergeAllowed
    pullRequests(headRefName: $branch, first: 10, orderBy: { field: CREATED_AT, direction: DESC }) {
      nodes {
        number
        title
        body
        author { __typename login }
        createdAt
        state
        isDraft
        isCrossRepository
        baseRefName
        headRefOid
        mergeStateStatus
        reviewDecision
        additions
        deletions
        changedFiles
        commits(last: 1) {
          nodes {
            commit {
              statusCheckRollup {
                contexts(first: 100) {
                  totalCount
                  nodes {
                    __typename
                    ... on CheckRun {
                      name
                      status
                      conclusion
                      startedAt
                      completedAt
                      detailsUrl
                      steps(first: 50) {
                        totalCount
                        nodes { name status conclusion startedAt completedAt }
                      }
                      checkSuite { workflowRun { workflow { name } } }
                    }
                    ... on StatusContext { context state createdAt }
                  }
                }
              }
            }
          }
        }
        comments(last: 50) { totalCount nodes { author { __typename login } createdAt body } }
        reviews(last: 50) { totalCount nodes { id author { __typename login } submittedAt body state } }
        reviewThreads(last: 50) {
          totalCount
          nodes {
            isResolved
            isOutdated
            path
            line
            originalLine
            comments(first: 50) {
              totalCount
              nodes { author { __typename login } createdAt body diffHunk pullRequestReview { id } }
            }
          }
        }
      }
    }
  }
}
";

#[derive(Clone, Debug, Serialize)]
pub struct PullRequests {
    pub place: String,
    pub branch: String,
    pub default_base: Option<String>,
    pub methods: Vec<MergeMethod>,
    pub subjects: Vec<String>,
    pub latest: Option<PullRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeMethod {
    Squash,
    Merge,
    Rebase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PullState {
    Open,
    Merged,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Passed,
    Failed,
    Running,
    Queued,
    Cancelled,
    Skipped,
}

#[derive(Clone, Debug, Serialize)]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub description: PullNote,
    pub state: PullState,
    pub is_draft: bool,
    pub base: String,
    pub head: String,
    pub merge_state: String,
    pub review: Option<String>,
    pub added: u64,
    pub removed: u64,
    pub changed_files: u64,
    pub checks: Vec<Check>,
    pub talk: Vec<PullEntry>,
    pub omitted: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Check {
    pub name: String,
    pub workflow: Option<String>,
    pub state: CheckState,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub page: Option<String>,
    pub steps: Vec<CheckStep>,
    pub steps_omitted: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CheckStep {
    pub name: String,
    pub state: CheckState,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CommitCheck {
    pub commit: String,
    pub state: CheckState,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PullNote {
    pub author: Option<String>,
    pub is_bot: bool,
    pub written_at: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PullEntry {
    pub note: PullNote,
    pub verdict: Option<String>,
    pub threads: Vec<CodeThread>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CodeThread {
    pub path: String,
    pub line: Option<u64>,
    pub is_resolved: bool,
    pub is_outdated: bool,
    pub code: Vec<DiffLine>,
    pub code_omitted: usize,
    pub code_hidden: Option<String>,
    pub notes: Vec<PullNote>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPullRequest {
    pub branch: String,
    pub base: String,
    pub title: String,
    pub body: String,
    pub is_draft: bool,
}

pub struct Forge<'a> {
    top: PathBuf,
    host: String,
    owner: String,
    name: String,
    remote: String,
    environment: &'a [(&'a str, &'a str)],
}

impl<'a> Forge<'a> {
    pub fn open(worktree: &Path, environment: &'a [(&'a str, &'a str)]) -> Result<Self> {
        let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
        let top = PathBuf::from(top.trim_end_matches('\n'));
        let refuse = |reason: &str| Error::new(ErrorCode::InvalidArgument, reason);
        let target =
            push_target(&top)?.ok_or_else(|| refuse("the repository has no remote to push to"))?;
        Self::at(top, target, environment)
            .ok_or_else(|| refuse("the remote is not a GitHub repository address"))
    }

    pub fn watched(worktree: &Path, environment: &'a [(&'a str, &'a str)]) -> Result<Option<Self>> {
        let top = read(worktree, &["rev-parse", "--show-toplevel"])?;
        let top = PathBuf::from(top.trim_end_matches('\n'));
        let target = push_target(&top)?;
        Ok(target
            .and_then(|target| Self::at(top, target, environment))
            .filter(|forge| forge.host.eq_ignore_ascii_case("github.com")))
    }

    fn at(top: PathBuf, target: PushTarget, environment: &'a [(&'a str, &'a str)]) -> Option<Self> {
        let [host, owner, name] = target
            .addresses
            .iter()
            .find_map(|place| address_parts(place))?;
        Some(Self {
            top,
            host,
            owner,
            name,
            remote: target.remote,
            environment,
        })
    }

    pub fn read(&self) -> Result<PullRequests> {
        let branch = self.branch()?;
        let variables = json!({ "owner": self.owner, "name": self.name, "branch": branch });
        let answer = self.call(
            &["graphql", "--input", "-"],
            &json!({ "query": LISTED, "variables": variables }),
        )?;
        let repository = &answer["data"]["repository"];
        require(
            repository.is_object(),
            ErrorCode::WorkspaceUnreadable,
            || "GitHub did not return this repository".to_owned(),
        )?;
        let methods = [
            ("squashMergeAllowed", MergeMethod::Squash),
            ("mergeCommitAllowed", MergeMethod::Merge),
            ("rebaseMergeAllowed", MergeMethod::Rebase),
        ];
        let own = nodes(&repository["pullRequests"])
            .filter(|pull| pull["isCrossRepository"] == false)
            .collect::<Vec<_>>();
        let latest = own.iter().find(|pull| pull["state"] == "OPEN");
        let latest = latest.or(own.first()).map(|pull| pull_request(pull));
        let default_base = text(&repository["defaultBranchRef"]["name"]);
        Ok(PullRequests {
            place: self.place(),
            branch,
            subjects: self.subjects(default_base.as_deref()),
            default_base,
            methods: methods
                .into_iter()
                .filter(|(key, _)| repository[*key] == true)
                .map(|(_, method)| method)
                .collect(),
            latest: latest.transpose()?,
        })
    }

    pub fn poll(&self) -> Result<Option<PullRequests>> {
        let tracked = format!("refs/remotes/{}/{}", self.remote, self.branch()?);
        let is_pushed = read(&self.top, &["rev-parse", "--verify", "--quiet", &tracked]).is_ok();
        is_pushed.then(|| self.read()).transpose()
    }

    pub fn commit_checks(&self, commits: &[String]) -> Result<Vec<CommitCheck>> {
        let is_id = |id: &String| {
            matches!(id.len(), 40 | 64) && id.bytes().all(|byte| byte.is_ascii_hexdigit())
        };
        require(
            commits.len() <= MAX_COMMITS && commits.iter().all(is_id),
            ErrorCode::InvalidArgument,
            || format!("send at most {MAX_COMMITS} full commit ids"),
        )?;
        let remotes = format!("--remotes={}", self.remote);
        let ids = commits.iter().map(String::as_str);
        let args = ["rev-list"].into_iter().chain(ids);
        let args = args.chain(["--not", &remotes, "--"]).collect::<Vec<_>>();
        let local = if commits.is_empty() {
            String::new()
        } else {
            read(&self.top, &args)?
        };
        let local = local.lines().collect::<HashSet<_>>();
        let pushed = commits.iter().filter(|id| !local.contains(id.as_str()));
        let wanted = pushed
            .enumerate()
            .map(|(at, id)| {
                format!(
                    "c{at}: object(oid: \"{id}\") {{ ... on Commit {{ oid statusCheckRollup {{ state }} }} }}"
                )
            })
            .collect::<Vec<_>>();
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let query = format!(
            "query ($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ {} }} }}",
            wanted.join("\n")
        );
        let variables = json!({ "owner": self.owner, "name": self.name });
        let answer = self.call(
            &["graphql", "--input", "-"],
            &json!({ "query": query, "variables": variables }),
        )?;
        let found = answer["data"]["repository"].as_object();
        let found = found.into_iter().flat_map(|found| found.values());
        Ok(found
            .filter_map(|commit| {
                let state = commit["statusCheckRollup"]["state"].as_str()?;
                Some(CommitCheck {
                    commit: text(&commit["oid"])?,
                    state: rolled_up(state),
                })
            })
            .collect())
    }

    pub fn create(&self, wanted: &NewPullRequest) -> Result<u64> {
        let refuse = |reason: &str| Error::new(ErrorCode::InvalidArgument, reason);
        require(
            self.branch()? == wanted.branch,
            ErrorCode::InvalidArgument,
            || "the worktree switched branches; read the pull request again".to_owned(),
        )?;
        require(
            !wanted.title.trim().is_empty(),
            ErrorCode::InvalidArgument,
            || "write a title for the pull request".to_owned(),
        )?;
        require(
            wanted.base != wanted.branch,
            ErrorCode::InvalidArgument,
            || "choose a base other than the branch itself".to_owned(),
        )?;
        let pushed = format!("refs/remotes/{}/{}", self.remote, wanted.branch);
        let pushed = read(&self.top, &["rev-parse", "--verify", "--quiet", &pushed]);
        require(
            pushed.is_ok_and(|tip| {
                read(&self.top, &["rev-parse", "HEAD"]).is_ok_and(|head| head == tip)
            }),
            ErrorCode::InvalidArgument,
            || "push the branch before creating the pull request".to_owned(),
        )?;
        let made = self.call(
            &["--method", "POST", &self.path("pulls"), "--input", "-"],
            &json!({
                "title": wanted.title.trim(),
                "head": wanted.branch,
                "base": wanted.base,
                "body": wanted.body,
                "draft": wanted.is_draft,
            }),
        )?;
        made["number"]
            .as_u64()
            .ok_or_else(|| refuse("GitHub did not return the new pull request"))
    }

    pub fn merge(&self, number: u64, head: &str, method: MergeMethod) -> Result<()> {
        let done = self.call(
            &[
                "--method",
                "PUT",
                &self.path(&format!("pulls/{number}/merge")),
                "--input",
                "-",
            ],
            &json!({ "sha": head, "merge_method": method }),
        )?;
        require(
            done["merged"] == true,
            ErrorCode::WorkspaceUnreadable,
            || "GitHub did not merge the pull request".to_owned(),
        )
    }

    pub fn page(&self, number: u64) -> String {
        format!("https://{}/pull/{number}", self.place())
    }

    pub fn check_page(&self, number: u64, check: Option<&str>) -> String {
        check
            .filter(|page| self.job_of(page).is_some())
            .map_or_else(|| format!("{}/checks", self.page(number)), str::to_owned)
    }

    pub fn job_log(&self, page: &str) -> Result<CheckLog> {
        let job = self.job_of(page).ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "the check is not a GitHub Actions job of this repository",
            )
        })?;
        let place = self.path(&format!("actions/jobs/{job}/logs"));
        let unknown_flag = format!("unknown flag: {ESCAPE_FLAG}");
        let mut done = self.run(&[&place, ESCAPE_FLAG], b"")?;
        if !done.success && done.stderr.lines().any(|line| line == unknown_flag) {
            done = self.run(&[&place], b"")?;
        }
        let has_no_log = !done.success
            && ["HTTP 404", "HTTP 410"]
                .iter()
                .any(|status| done.stderr.contains(status));
        match answered(done) {
            Ok(log) => Ok(CheckLog::read(&log)),
            Err(error) if has_no_log => Err(failed(format!(
                "GitHub has no log for this job, or it has expired: {error}"
            ))),
            Err(error) => Err(error),
        }
    }

    fn job_of<'p>(&self, page: &'p str) -> Option<&'p str> {
        let runs = format!("https://{}/actions/runs/", self.place());
        let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let (run, job) = page.strip_prefix(&runs)?.split_once("/job/")?;
        (is_number(run) && is_number(job)).then_some(job)
    }

    fn subjects(&self, base: Option<&str>) -> Vec<String> {
        let range = base.map(|base| format!("refs/remotes/{}/{base}..HEAD", self.remote));
        let count = format!("--max-count={MAX_SUBJECTS}");
        let args = ["log", "--no-merges", "--reverse", "--format=%s", &count];
        let listed =
            range.and_then(|range| read(&self.top, &[&args[..], &[&range, "--"]].concat()).ok());
        let listed = listed.unwrap_or_default();
        listed.lines().map(str::to_owned).collect()
    }

    fn place(&self) -> String {
        [&*self.host, &self.owner, &self.name].join("/")
    }

    fn path(&self, rest: &str) -> String {
        format!("repos/{}/{}/{rest}", self.owner, self.name)
    }

    fn branch(&self) -> Result<String> {
        checked_out_branch(&self.top).ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "check out a branch to work with its pull request",
            )
        })
    }

    fn call(&self, args: &[&str], input: &Value) -> Result<Value> {
        let answer = answered(self.run(args, input.to_string().as_bytes())?)?;
        serde_json::from_slice(&answer).map_err(|_| failed("cannot read the answer of gh"))
    }

    fn run(&self, args: &[&str], input: &[u8]) -> Result<Written> {
        let args = [&["api", "--hostname", &self.host], args].concat();
        run_gh(&args, &self.top, LIMIT, input, self.environment)
            .map_err(|error| failed(error.to_string()))
    }
}

fn failed(reason: impl Into<String>) -> Error {
    Error::new(ErrorCode::WorkspaceUnreadable, reason)
}

fn answered(done: Written) -> Result<Vec<u8>> {
    if done.success {
        return Ok(done.stdout);
    }
    let answer = serde_json::from_slice::<Value>(&done.stdout).ok();
    let details = answer.and_then(|answer| refusal(&answer));
    let said = [details.unwrap_or_default(), done.stderr.trim().to_owned()];
    let said = said.into_iter().filter(|text| !text.is_empty());
    let said = said.collect::<Vec<_>>().join("\n");
    Err(failed(if said.is_empty() {
        "gh failed without a reason".to_owned()
    } else {
        tail(&said, done.stderr_skipped)
    }))
}

fn refusal(answer: &Value) -> Option<String> {
    let errors = answer["errors"].as_array()?;
    let said = errors.iter().filter_map(|error| text(&error["message"]));
    Some(said.collect::<Vec<_>>().join("\n"))
}

fn address_parts(address: &str) -> Option<[String; 3]> {
    let (host, path) = if let Some((_, rest)) = address.split_once("://") {
        rest.split_once('/')?
    } else {
        address.split_once(':')?
    };
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = host.split_once(':').map_or(host, |(host, _)| host);
    let host = if host == "ssh.github.com" {
        "github.com"
    } else {
        host
    };
    let path = path.trim_matches('/');
    let (owner, name) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
    let is_plain = |part: &str| {
        part.starts_with(|letter: char| letter.is_ascii_alphanumeric() || letter == '_')
            && part
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || "._-".contains(letter))
    };
    let parts = [host, owner, name];
    parts
        .iter()
        .all(|part| is_plain(part))
        .then(|| parts.map(str::to_owned))
}

fn nodes(list: &Value) -> impl Iterator<Item = &Value> {
    list["nodes"].as_array().into_iter().flatten()
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn lowercase(value: &Value) -> Option<String> {
    value.as_str().map(str::to_lowercase)
}

fn pull_request(pull: &Value) -> Result<PullRequest> {
    let unreadable = || {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot read the pull request GitHub returned",
        )
    };
    let count = |key: &str| pull[key].as_u64().unwrap_or(0);
    let commit = nodes(&pull["commits"]).next();
    let contexts = commit.map(|node| &node["commit"]["statusCheckRollup"]["contexts"]);
    let checks = contexts.into_iter().flat_map(nodes).map(check).collect();
    let mut omitted = contexts.map_or(0, left_out);
    for list in ["comments", "reviews", "reviewThreads"] {
        omitted += left_out(&pull[list]);
    }
    for thread in nodes(&pull["reviewThreads"]) {
        omitted += left_out(&thread["comments"]);
    }
    Ok(PullRequest {
        number: pull["number"].as_u64().ok_or_else(unreadable)?,
        title: text(&pull["title"]).unwrap_or_default(),
        description: note(pull, "createdAt"),
        state: match pull["state"].as_str() {
            Some("OPEN") => PullState::Open,
            Some("MERGED") => PullState::Merged,
            Some("CLOSED") => PullState::Closed,
            _ => return Err(unreadable()),
        },
        is_draft: pull["isDraft"] == true,
        base: text(&pull["baseRefName"]).ok_or_else(unreadable)?,
        head: text(&pull["headRefOid"]).ok_or_else(unreadable)?,
        merge_state: lowercase(&pull["mergeStateStatus"]).unwrap_or_else(|| "unknown".to_owned()),
        review: lowercase(&pull["reviewDecision"]),
        added: count("additions"),
        removed: count("deletions"),
        changed_files: count("changedFiles"),
        checks,
        talk: talk(pull),
        omitted,
    })
}

fn left_out(list: &Value) -> u64 {
    let total = list["totalCount"].as_u64().unwrap_or(0);
    total.saturating_sub(nodes(list).map(|_| 1).sum())
}

fn talk(pull: &Value) -> Vec<PullEntry> {
    let mut entries: Vec<PullEntry> = nodes(&pull["comments"])
        .map(|comment| PullEntry {
            note: note(comment, "createdAt"),
            verdict: None,
            threads: Vec::new(),
        })
        .collect();
    let mut threads: Vec<(Option<String>, CodeThread)> = nodes(&pull["reviewThreads"])
        .map(|thread| (review_of(thread), code_thread(thread)))
        .collect();
    for review in nodes(&pull["reviews"]) {
        let id = text(&review["id"]);
        let (own, others) = threads
            .into_iter()
            .partition(|(review, _)| review.is_some() && *review == id);
        threads = others;
        let entry = PullEntry {
            note: note(review, "submittedAt"),
            verdict: lowercase(&review["state"]),
            threads: only_threads(own),
        };
        let only_replies = entry.verdict.as_deref() == Some("commented")
            && entry.note.text.is_empty()
            && entry.threads.is_empty();
        if !only_replies {
            entries.push(entry);
        }
    }
    for thread in only_threads(threads) {
        let Some(root) = thread.notes.first() else {
            continue;
        };
        entries.push(PullEntry {
            note: PullNote {
                text: String::new(),
                ..root.clone()
            },
            verdict: Some("commented".to_owned()),
            threads: vec![thread],
        });
    }
    entries.sort_by_key(|entry| {
        let written_at = entry.note.written_at.clone();
        (written_at.is_none(), written_at)
    });
    entries
}

fn only_threads(found: Vec<(Option<String>, CodeThread)>) -> Vec<CodeThread> {
    found.into_iter().map(|(_, thread)| thread).collect()
}

fn review_of(thread: &Value) -> Option<String> {
    text(&nodes(&thread["comments"]).next()?["pullRequestReview"]["id"])
}

fn code_thread(thread: &Value) -> CodeThread {
    let path = text(&thread["path"]).unwrap_or_default();
    let hunk = nodes(&thread["comments"])
        .next()
        .and_then(|root| root["diffHunk"].as_str())
        .unwrap_or_default();
    let (mut code, code_hidden) = hunk_lines(&path, hunk);
    let code_omitted = code.len().saturating_sub(CODE_LINES);
    code.drain(..code_omitted);
    CodeThread {
        line: thread["line"]
            .as_u64()
            .or_else(|| thread["originalLine"].as_u64()),
        is_resolved: thread["isResolved"] == true,
        is_outdated: thread["isOutdated"] == true,
        notes: nodes(&thread["comments"])
            .map(|comment| note(comment, "createdAt"))
            .collect(),
        path,
        code,
        code_omitted,
        code_hidden,
    }
}

fn note(written: &Value, time: &str) -> PullNote {
    PullNote {
        author: text(&written["author"]["login"]),
        is_bot: written["author"]["__typename"] == "Bot",
        written_at: text(&written[time]),
        text: text(&written["body"]).unwrap_or_default(),
    }
}

fn check(context: &Value) -> Check {
    if context["__typename"] == "StatusContext" {
        return Check {
            name: text(&context["context"]).unwrap_or_default(),
            workflow: None,
            state: rolled_up(context["state"].as_str().unwrap_or_default()),
            started_at: text(&context["createdAt"]),
            completed_at: None,
            page: None,
            steps: Vec::new(),
            steps_omitted: 0,
        };
    }
    Check {
        name: text(&context["name"]).unwrap_or_default(),
        workflow: text(&context["checkSuite"]["workflowRun"]["workflow"]["name"]),
        state: run_state(context),
        started_at: text(&context["startedAt"]),
        completed_at: text(&context["completedAt"]),
        page: text(&context["detailsUrl"]),
        steps: nodes(&context["steps"]).map(step).collect(),
        steps_omitted: left_out(&context["steps"]),
    }
}

fn rolled_up(state: &str) -> CheckState {
    match state {
        "SUCCESS" => CheckState::Passed,
        "ERROR" | "FAILURE" => CheckState::Failed,
        _ => CheckState::Running,
    }
}

fn step(step: &Value) -> CheckStep {
    CheckStep {
        name: text(&step["name"]).unwrap_or_default(),
        state: run_state(step),
        started_at: text(&step["startedAt"]),
        completed_at: text(&step["completedAt"]),
    }
}

fn run_state(run: &Value) -> CheckState {
    match (run["status"].as_str(), run["conclusion"].as_str()) {
        (Some("COMPLETED"), Some("SUCCESS")) => CheckState::Passed,
        (Some("COMPLETED"), Some("NEUTRAL" | "SKIPPED" | "STALE")) => CheckState::Skipped,
        (Some("COMPLETED"), Some("CANCELLED")) => CheckState::Cancelled,
        (Some("COMPLETED"), _) => CheckState::Failed,
        (Some("QUEUED" | "PENDING" | "REQUESTED" | "WAITING"), _) => CheckState::Queued,
        _ => CheckState::Running,
    }
}
