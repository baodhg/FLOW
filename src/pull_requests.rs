use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::{Error, ErrorCode, Result, require};
use crate::git::{checked_out_branch, read};
use crate::git_branches::{PushTarget, push_target};
use crate::git_write::tail;
use crate::process::run_gh;

const LIMIT: Duration = Duration::from_secs(60);
const MAX_SUBJECTS: usize = 50;
const MAX_COMMITS: usize = 100;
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
        comments(last: 50) { totalCount nodes { author { login } createdAt body } }
        reviews(last: 50) { totalCount nodes { author { login } submittedAt body state } }
        reviewThreads(last: 50) {
          totalCount
          nodes {
            isResolved
            path
            line
            comments(first: 50) { totalCount nodes { author { login } createdAt body } }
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
    pub body: String,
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
    pub notes: Vec<PullNote>,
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
    pub written_at: Option<String>,
    pub text: String,
    pub verdict: Option<String>,
    pub path: Option<String>,
    pub line: Option<u64>,
    pub is_resolved: bool,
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
        let [host, owner, name] = address_parts(&target.address)?;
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
        let runs = format!("https://{}/actions/runs/", self.place());
        let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let is_job = |url: &&str| {
            url.strip_prefix(&runs)
                .and_then(|rest| rest.split_once("/job/"))
                .is_some_and(|(run, job)| is_number(run) && is_number(job))
        };
        check
            .filter(is_job)
            .map_or_else(|| format!("{}/checks", self.page(number)), str::to_owned)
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
        let failed = |reason: String| Error::new(ErrorCode::WorkspaceUnreadable, reason);
        let args = [&["api", "--hostname", &self.host], args].concat();
        let input = input.to_string();
        let done = run_gh(&args, &self.top, LIMIT, input.as_bytes(), self.environment);
        let done = done.map_err(|error| failed(error.to_string()))?;
        let answer = serde_json::from_slice::<Value>(&done.stdout);
        if !done.success {
            let details = answer.ok().and_then(|answer| refusal(&answer));
            let said = [details.unwrap_or_default(), done.stderr.trim().to_owned()];
            let said = said.into_iter().filter(|text| !text.is_empty());
            let said = said.collect::<Vec<_>>().join("\n");
            return Err(failed(if said.is_empty() {
                "gh failed without a reason".to_owned()
            } else {
                tail(&said)
            }));
        }
        answer.map_err(|_| failed("cannot read the answer of gh".to_owned()))
    }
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
    let mut notes = Vec::new();
    let mut omitted = contexts.map_or(0, left_out);
    for comment in nodes(&pull["comments"]) {
        notes.push(note(comment, "createdAt"));
    }
    for review in nodes(&pull["reviews"]) {
        let verdict = lowercase(&review["state"]).filter(|state| state != "commented");
        let is_empty = review["body"].as_str().unwrap_or_default().is_empty();
        if verdict.is_some() || !is_empty {
            notes.push(PullNote {
                verdict,
                ..note(review, "submittedAt")
            });
        }
    }
    for thread in nodes(&pull["reviewThreads"]) {
        omitted += left_out(&thread["comments"]);
        for comment in nodes(&thread["comments"]) {
            notes.push(PullNote {
                path: text(&thread["path"]),
                line: thread["line"].as_u64(),
                is_resolved: thread["isResolved"] == true,
                ..note(comment, "createdAt")
            });
        }
    }
    for list in ["comments", "reviews", "reviewThreads"] {
        omitted += left_out(&pull[list]);
    }
    notes.sort_by(|a, b| a.written_at.cmp(&b.written_at));
    Ok(PullRequest {
        number: pull["number"].as_u64().ok_or_else(unreadable)?,
        title: text(&pull["title"]).unwrap_or_default(),
        body: text(&pull["body"]).unwrap_or_default(),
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
        notes,
        omitted,
    })
}

fn left_out(list: &Value) -> u64 {
    let total = list["totalCount"].as_u64().unwrap_or(0);
    total.saturating_sub(nodes(list).map(|_| 1).sum())
}

fn note(comment: &Value, time: &str) -> PullNote {
    PullNote {
        author: text(&comment["author"]["login"]),
        written_at: text(&comment[time]),
        text: text(&comment["body"]).unwrap_or_default(),
        verdict: None,
        path: None,
        line: None,
        is_resolved: false,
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
