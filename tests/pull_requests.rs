#[path = "support/program.rs"]
mod program;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Command;

use flow_local::check_log::LogKind;
use flow_local::pull_requests::{CheckState, Forge, MergeMethod, NewPullRequest, PullState};
use program::install_program;
use serde_json::{Value, json};
use tempfile::TempDir;

struct Repo {
    root: PathBuf,
    home: PathBuf,
    path: String,
    _dir: TempDir,
}

impl Repo {
    fn new(address: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let root = home.join("repo");
        fs::create_dir_all(home.join("bin")).unwrap();
        fs::create_dir(&root).unwrap();
        let path = format!("{}:/usr/bin:/bin", home.join("bin").display());
        let repo = Self {
            root,
            home,
            path,
            _dir: dir,
        };
        repo.git(&["init", "-qb", "main"]);
        repo.git(&["remote", "add", "origin", address]);
        repo.commit("đầu");
        repo.git(&["switch", "-qc", "feat/x"]);
        repo.commit("sửa");
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let done = Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(done.status.success(), "{args:?} {done:?}");
        String::from_utf8(done.stdout)
            .unwrap()
            .trim_end()
            .to_owned()
    }

    fn commit(&self, message: &str) {
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    fn gh(&self, answer: &str, exit: i32, said: &str) {
        fs::write(self.home.join("answer"), answer).unwrap();
        let home = self.home.display();
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{home}/args'\ncat > '{home}/input'\ncat '{home}/answer'\necho '{said}' >&2\nexit {exit}\n"
        );
        install_program(&self.home.join("bin/gh"), &script);
    }

    fn gh_script(&self, script: &str) {
        let home = self.home.display();
        let script = format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{home}/args'\n{script}\n");
        install_program(&self.home.join("bin/gh"), &script);
    }

    fn with<T>(
        &self,
        run: impl FnOnce(&Forge<'_>) -> flow_local::error::Result<T>,
    ) -> Result<T, String> {
        self.with_path(&self.path, run)
    }

    fn with_path<T>(
        &self,
        path: &str,
        run: impl FnOnce(&Forge<'_>) -> flow_local::error::Result<T>,
    ) -> Result<T, String> {
        let environment = [("PATH", path)];
        Forge::open(&self.root, &environment)
            .and_then(|forge| run(&forge))
            .map_err(|error| error.to_string())
    }

    fn sent(&self) -> (Vec<String>, Value) {
        let args = fs::read_to_string(self.home.join("args")).unwrap();
        let input = fs::read(self.home.join("input")).unwrap();
        let args = args.lines().map(str::to_owned).collect();
        (args, serde_json::from_slice(&input).unwrap())
    }
}

const ADDRESS: &str = "git@github.com:chu/kho.git";

fn wanted(title: &str) -> NewPullRequest {
    NewPullRequest {
        branch: "feat/x".to_owned(),
        base: "main".to_owned(),
        title: title.to_owned(),
        body: "Thân bài".to_owned(),
        is_draft: true,
    }
}

fn listed(pulls: &Value) -> String {
    json!({ "data": { "repository": {
        "defaultBranchRef": { "name": "main" },
        "squashMergeAllowed": true,
        "mergeCommitAllowed": false,
        "rebaseMergeAllowed": true,
        "pullRequests": { "nodes": pulls },
    } } })
    .to_string()
}

fn pull(number: u64, state: &str) -> Value {
    let hunk = "@@ -1,6 +1,8 @@ fn a\n một\n hai\n ba\n-bốn\n+password = \"hunter2hunter2\"\n+năm\n sáu\n+bảy";
    let steps = json!({ "totalCount": 3, "nodes": [{ "name": "Run a", "status": "COMPLETED", "conclusion": "SUCCESS", "startedAt": "2026-12-28T10:00:00Z", "completedAt": "2026-12-28T10:00:09Z" }, { "name": "Run b", "status": "IN_PROGRESS", "conclusion": null }] });
    let commits = json!({ "nodes": [{ "commit": { "statusCheckRollup": { "contexts": { "totalCount": 7, "nodes": [
            { "__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "SUCCESS", "startedAt": "2026-12-28T10:00:00Z", "completedAt": "2026-12-28T10:01:00Z", "detailsUrl": "https://github.com/chu/kho/actions/runs/5/job/6", "steps": steps, "checkSuite": { "workflowRun": { "workflow": { "name": "ci" } } } },
            { "__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "TIMED_OUT", "checkSuite": { "workflowRun": null } },
            { "__typename": "CheckRun", "name": "desk", "status": "QUEUED", "conclusion": null, "checkSuite": null },
            { "__typename": "CheckRun", "name": "bỏ", "status": "COMPLETED", "conclusion": "SKIPPED", "checkSuite": null },
            { "__typename": "CheckRun", "name": "huỷ", "status": "COMPLETED", "conclusion": "CANCELLED", "checkSuite": null },
            { "__typename": "StatusContext", "context": "cũ", "state": "ERROR" },
        ] } } } }] });
    let reviews = json!({ "totalCount": 4, "nodes": [
            { "id": "R1", "author": null, "submittedAt": "2026-12-28T11:00:00Z", "body": "", "state": "CHANGES_REQUESTED" },
            { "id": "R2", "author": { "__typename": "User", "login": "an" }, "submittedAt": "2026-12-28T11:30:00Z", "body": "", "state": "COMMENTED" },
            { "id": "R3", "author": { "__typename": "User", "login": "an" }, "submittedAt": "2026-12-28T10:40:00Z", "body": "", "state": "COMMENTED" },
        ] });
    let threads = json!({ "totalCount": 5, "nodes": [
            { "isResolved": true, "isOutdated": false, "path": "a.ts", "line": 7, "originalLine": 7, "comments": { "totalCount": 3, "nodes": [
                { "author": { "__typename": "User", "login": "an" }, "createdAt": "2026-12-28T10:30:00Z", "body": "sửa dòng này", "diffHunk": hunk, "pullRequestReview": { "id": "R3" } },
                { "author": { "__typename": "User", "login": "chủ" }, "createdAt": "2026-12-28T11:30:00Z", "body": "đã sửa", "diffHunk": hunk, "pullRequestReview": { "id": "R2" } },
            ] } },
            { "isResolved": false, "isOutdated": true, "path": ".env", "line": null, "originalLine": 3, "comments": { "totalCount": 1, "nodes": [
                { "author": { "__typename": "User", "login": "bình" }, "createdAt": "2026-12-28T10:00:00Z", "body": "cũ", "diffHunk": "@@ -1 +1 @@\n+A=1", "pullRequestReview": { "id": "R0" } },
            ] } },
        ] });
    json!({
        "number": number, "title": "Tiêu đề", "body": "Mô tả", "author": { "__typename": "User", "login": "chủ" }, "createdAt": "2026-12-28T09:00:00Z", "state": state, "isDraft": false,
        "isCrossRepository": false, "baseRefName": "main", "headRefOid": "a".repeat(40),
        "mergeStateStatus": "BLOCKED", "reviewDecision": "CHANGES_REQUESTED",
        "additions": 3, "deletions": 1, "changedFiles": 2,
        "commits": commits,
        "comments": { "totalCount": 1, "nodes": [{ "author": { "__typename": "Bot", "login": "máy" }, "createdAt": "2026-12-28T12:00:00Z", "body": "sau cùng" }] },
        "reviews": reviews,
        "reviewThreads": threads,
    })
}

#[test]
fn đọc_pr_của_nhánh_kèm_ci_nhận_xét_và_nêu_phần_chưa_lấy() {
    let repo = Repo::new(ADDRESS);
    repo.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    let mut fork = pull(9, "OPEN");
    fork["isCrossRepository"] = json!(true);
    repo.gh(
        &listed(&json!([fork, pull(8, "CLOSED"), pull(7, "OPEN")])),
        0,
        "",
    );
    let found = repo.with(|forge| forge.read()).unwrap();
    assert_eq!(found.place, "github.com/chu/kho");
    assert_eq!(found.subjects, ["sửa"]);
    assert_eq!(found.default_base.as_deref(), Some("main"));
    assert_eq!(found.methods, [MergeMethod::Squash, MergeMethod::Rebase]);
    let latest = found.latest.unwrap();
    assert_eq!((latest.number, latest.state), (7, PullState::Open));
    let states = latest.checks.iter().map(|check| check.state);
    assert_eq!(
        states.collect::<Vec<_>>(),
        [
            CheckState::Passed,
            CheckState::Failed,
            CheckState::Queued,
            CheckState::Skipped,
            CheckState::Cancelled,
            CheckState::Failed
        ]
    );
    let steps = latest.checks[0].steps.iter();
    assert_eq!(
        steps
            .map(|step| (&*step.name, step.state))
            .collect::<Vec<_>>(),
        [
            ("Run a", CheckState::Passed),
            ("Run b", CheckState::Running)
        ]
    );
    assert_eq!(latest.checks[0].steps_omitted, 1);
    assert_eq!(
        latest.checks[0].page.as_deref(),
        Some("https://github.com/chu/kho/actions/runs/5/job/6")
    );
    assert_eq!(latest.description.author.as_deref(), Some("chủ"));
    assert_eq!(latest.description.text, "Mô tả");
    let talk = latest.talk.iter().map(|entry| {
        (
            entry.note.author.as_deref(),
            entry.note.is_bot,
            entry.verdict.as_deref(),
            entry.threads.len(),
        )
    });
    assert_eq!(
        talk.collect::<Vec<_>>(),
        [
            (Some("bình"), false, Some("commented"), 1),
            (Some("an"), false, Some("commented"), 1),
            (None, false, Some("changes_requested"), 0),
            (Some("máy"), true, None, 0),
        ]
    );
    assert_eq!(latest.omitted, 6);
    let hidden = &latest.talk[0].threads[0];
    assert!(hidden.is_outdated && hidden.code.is_empty());
    assert_eq!(
        (hidden.line, hidden.code_hidden.as_deref()),
        (Some(3), Some("sensitive_path"))
    );
    let thread = &latest.talk[1].threads[0];
    assert!(thread.is_resolved && !thread.is_outdated);
    assert_eq!((thread.path.as_str(), thread.line), ("a.ts", Some(7)));
    let texts = thread.notes.iter().map(|note| note.text.as_str());
    assert_eq!(texts.collect::<Vec<_>>(), ["sửa dòng này", "đã sửa"]);
    let code = thread
        .code
        .iter()
        .map(|line| (line.kind.as_str(), line.new_line));
    assert_eq!(
        code.collect::<Vec<_>>(),
        [
            ("-", None),
            ("+", Some(4)),
            ("+", Some(5)),
            (" ", Some(6)),
            ("+", Some(7))
        ]
    );
    assert!(!thread.code[1].text.contains("hunter2"));
    assert_eq!(thread.code_omitted, 3);
    let (args, input) = repo.sent();
    assert_eq!(
        args,
        ["api", "--hostname", "github.com", "graphql", "--input", "-"]
    );
    assert_eq!(
        input["variables"],
        json!({ "owner": "chu", "name": "kho", "branch": "feat/x" })
    );

    repo.gh(&listed(&json!([])), 0, "");
    assert!(repo.with(|forge| forge.read()).unwrap().latest.is_none());
}

#[test]
fn chỉ_tạo_pr_khi_nhánh_đã_push_đúng_commit_và_gửi_đúng_nội_dung() {
    let repo = Repo::new(ADDRESS);
    repo.gh(r#"{"number": 12}"#, 0, "");
    let refused = repo.with(|forge| forge.create(&wanted("Tên"))).unwrap_err();
    assert!(refused.contains("push the branch"), "{refused}");
    repo.git(&["update-ref", "refs/remotes/origin/feat/x", "main"]);
    assert!(repo.with(|forge| forge.create(&wanted("Tên"))).is_err());
    repo.git(&["update-ref", "refs/remotes/origin/feat/x", "HEAD"]);
    assert!(repo.with(|forge| forge.create(&wanted("  "))).is_err());
    let mut wrong = wanted("Tên");
    wrong.base = "feat/x".to_owned();
    assert!(repo.with(|forge| forge.create(&wrong)).is_err());
    wrong = wanted("Tên");
    wrong.branch = "main".to_owned();
    assert!(repo.with(|forge| forge.create(&wrong)).is_err());
    assert!(!repo.home.join("args").exists());

    assert_eq!(
        repo.with(|forge| forge.create(&wanted("--web `x`"))),
        Ok(12)
    );
    let (args, input) = repo.sent();
    assert_eq!(
        args[3..],
        ["--method", "POST", "repos/chu/kho/pulls", "--input", "-"]
    );
    assert_eq!(
        input,
        json!({ "title": "--web `x`", "head": "feat/x", "base": "main", "body": "Thân bài", "draft": true })
    );
}

#[test]
fn merge_khoá_theo_commit_đã_xem_và_giữ_nguyên_lý_do_github_từ_chối() {
    let repo = Repo::new("https://github.com/chu/kho");
    let head = "a".repeat(40);
    repo.gh(r#"{"merged": true}"#, 0, "");
    let merge = |forge: &Forge<'_>| forge.merge(7, &head, MergeMethod::Squash);
    assert_eq!(repo.with(merge), Ok(()));
    let (args, input) = repo.sent();
    assert_eq!(
        args[3..6],
        ["--method", "PUT", "repos/chu/kho/pulls/7/merge"]
    );
    assert_eq!(input, json!({ "sha": head, "merge_method": "squash" }));

    repo.gh(
        r#"{"message": "Head branch was modified"}"#,
        1,
        "gh: Head branch was modified (HTTP 409)",
    );
    let refused = repo.with(merge).unwrap_err();
    assert!(refused.contains("Head branch was modified"), "{refused}");
    repo.gh(
        "",
        4,
        "To get started with GitHub CLI, please run:  gh auth login",
    );
    assert!(repo.with(merge).unwrap_err().contains("gh auth login"));

    let only_git = repo.home.join("only-git");
    fs::create_dir(&only_git).unwrap();
    symlink("/usr/bin/git", only_git.join("git")).unwrap();
    let missing = repo.with_path(only_git.to_str().unwrap(), merge);
    assert!(missing.unwrap_err().contains("cannot start gh"));
}

#[test]
fn chỉ_tự_đọc_pr_khi_nhánh_đã_có_trên_remote() {
    let repo = Repo::new(ADDRESS);
    repo.gh(&listed(&json!([pull(7, "OPEN")])), 0, "");
    assert!(repo.with(|forge| forge.poll()).unwrap().is_none());
    assert!(!repo.home.join("args").exists());
    repo.git(&["update-ref", "refs/remotes/origin/feat/x", "HEAD"]);
    let found = repo.with(|forge| forge.poll()).unwrap().unwrap();
    assert_eq!(found.latest.unwrap().number, 7);
}

#[test]
fn chỉ_tự_đọc_remote_trên_github_com() {
    let watched = |repo: &Repo| Forge::watched(&repo.root, &[]).unwrap().is_some();
    assert!(watched(&Repo::new(ADDRESS)));
    assert!(watched(&Repo::new("https://GitHub.com/chu/kho")));
    for address in ["git@gitlab.com:chu/kho.git", "/tmp/kho.git"] {
        assert!(!watched(&Repo::new(address)), "{address}");
    }
    let repo = Repo::new(ADDRESS);
    repo.git(&["remote", "remove", "origin"]);
    assert!(!watched(&repo));
}

#[test]
fn chỉ_hỏi_ci_của_commit_đã_push() {
    let repo = Repo::new(ADDRESS);
    let at = |name: &str| repo.git(&["rev-parse", name]).trim().to_owned();
    let (pushed, local) = (at("main"), at("HEAD"));
    let both = [pushed.clone(), local.clone()];
    let ask = |commits: &[String]| repo.with(|forge| forge.commit_checks(commits));
    assert_eq!(ask(&both), Ok(vec![]));
    assert!(!repo.home.join("args").exists());

    repo.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    let answer = json!({ "data": { "repository": {
        "c0": { "oid": pushed, "statusCheckRollup": { "state": "PENDING" } },
        "c1": null,
        "c2": { "oid": local, "statusCheckRollup": null },
    } } });
    repo.gh(&answer.to_string(), 0, "");
    let found = ask(&both).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (&found[0].commit, found[0].state),
        (&pushed, CheckState::Running)
    );
    let (_, input) = repo.sent();
    let query = input["query"].as_str().unwrap();
    assert!(
        query.contains(&pushed) && !query.contains(&local),
        "{query}"
    );
    for wrong in ["main", "--all", "\"}{x", ""] {
        assert!(ask(&[wrong.to_owned()]).is_err(), "{wrong}");
    }
    assert!(ask(&vec![pushed; 101]).is_err());
}

#[test]
fn chỉ_mở_trang_job_của_đúng_repo_còn_lại_mở_danh_sách_check() {
    let repo = Repo::new(ADDRESS);
    let page = |check: Option<&str>| repo.with(|forge| Ok(forge.check_page(3, check))).unwrap();
    let job = "https://github.com/chu/kho/actions/runs/52/job/16";
    assert_eq!(page(Some(job)), job);
    for other in [
        "https://github.com/chu/kho-khac/actions/runs/52/job/16",
        "https://github.com/chu/kho/actions/runs/52/job/16?x=1",
        "https://github.com/chu/kho/actions/runs/../../settings",
        "https://github.com/chu/kho/actions/runs/",
        "https://dashboard.example.com",
        "file:///etc/passwd",
    ] {
        assert_eq!(
            page(Some(other)),
            "https://github.com/chu/kho/pull/3/checks",
            "{other}"
        );
    }
    assert_eq!(page(None), "https://github.com/chu/kho/pull/3/checks");
}

#[test]
fn nhận_ra_địa_chỉ_github_và_từ_chối_địa_chỉ_khác() {
    for address in [
        "https://github.com/chu/kho.git",
        "https://ai:khoa@github.com/chu/kho",
        "ssh://git@ssh.github.com:443/chu/kho.git",
        "git@github.com:chu/kho.git",
    ] {
        let repo = Repo::new(address);
        let page = repo.with(|forge| Ok(forge.page(3)));
        assert_eq!(page.as_deref(), Ok("https://github.com/chu/kho/pull/3"));
    }
    for address in [
        "/tmp/kho.git",
        "https://github.com/a/b/c",
        "git@github.com:../kho",
        "https://-x/a/b",
    ] {
        assert!(Repo::new(address).with(|_| Ok(())).is_err(), "{address}");
    }
}

const JOB: &str = "https://github.com/chu/kho/actions/runs/52/job/16";

fn stamped(lines: &[&str]) -> String {
    let stamped = lines
        .iter()
        .map(|line| format!("2026-12-29T11:01:46.8859644Z {line}\r\n"));
    format!("\u{feff}{}", stamped.collect::<String>())
}

#[test]
fn log_của_job_bỏ_dấu_giờ_mã_màu_và_che_dòng_giống_bí_mật() {
    let repo = Repo::new(ADDRESS);
    let key = format!("ghp_{}", "a".repeat(20));
    let log = stamped(&[
        "##[group]Run cargo test",
        "\u{1b}[36;1mcargo test\u{1b}[0m",
        "##[endgroup]",
        "",
        &key,
        "a\u{202e}b\tc",
        "10%\r100%",
        "##[warning]sắp hết chỗ",
        "##[error]Process completed with exit code 101.",
        "Post job cleanup.",
    ]);
    repo.gh(&log, 0, "");
    let log = repo.with(|forge| forge.job_log(JOB)).unwrap();
    let shown: Vec<_> = log
        .lines
        .iter()
        .map(|line| (line.kind, &*line.text))
        .collect();
    assert_eq!(
        shown,
        [
            (LogKind::Group, "Run cargo test"),
            (LogKind::Text, "cargo test"),
            (LogKind::Text, ""),
            (LogKind::Redacted, ""),
            (LogKind::Text, "ab\tc"),
            (LogKind::Text, "10%"),
            (LogKind::Text, "100%"),
            (LogKind::Warning, "sắp hết chỗ"),
            (LogKind::Error, "Process completed with exit code 101."),
            (LogKind::Text, "Post job cleanup."),
        ]
    );
    assert_eq!((log.omitted_before, log.omitted_after), (0, 0));
    let args = fs::read_to_string(repo.home.join("args")).unwrap();
    assert!(
        args.contains("--hostname\ngithub.com\nrepos/chu/kho/actions/jobs/16/logs\n"),
        "{args}"
    );
}

#[test]
fn log_dài_giữ_phần_quanh_lỗi_cuối_và_đếm_phần_bỏ() {
    let repo = Repo::new(ADDRESS);
    let mut lines = vec!["trước"; 5000];
    lines.push("##[error]hỏng");
    lines.extend(vec!["sau"; 5000]);
    let long = "x ".repeat(5_000);
    lines[4999] = &long;
    repo.gh(&stamped(&lines), 0, "");
    let log = repo.with(|forge| forge.job_log(JOB)).unwrap();
    assert!(log.lines.len() <= 2000);
    let failed = log
        .lines
        .iter()
        .position(|line| line.kind == LogKind::Error)
        .unwrap();
    assert!(failed >= 1500);
    assert_eq!(log.omitted_before + failed, 5000);
    assert_eq!(
        log.omitted_before + log.lines.len() + log.omitted_after,
        10_001
    );
    let cut = &log.lines[failed - 1];
    assert_eq!(cut.text.len() + cut.omitted, 10_000);
    assert!(cut.omitted > 0);
}

#[test]
fn gh_cũ_không_biết_cờ_mã_màu_thì_đọc_lại_không_có_cờ() {
    let repo = Repo::new(ADDRESS);
    repo.gh_script(
        "for flag; do [ \"$flag\" = --allow-escape-sequences ] && { echo 'unknown flag: --allow-escape-sequences' >&2; exit 1; }; done\necho xong",
    );
    let log = repo.with(|forge| forge.job_log(JOB)).unwrap();
    assert_eq!(log.lines[0].text, "xong");
    repo.gh_script("echo 'gh: Not Found (HTTP 404)' >&2; exit 1");
    let refused = repo.with(|forge| forge.job_log(JOB)).unwrap_err();
    assert!(refused.contains("Not Found (HTTP 404)"), "{refused}");
    assert!(refused.contains("has no log for this job"), "{refused}");
}

#[test]
fn chỉ_đọc_log_job_của_đúng_repo() {
    let repo = Repo::new(ADDRESS);
    repo.gh_script("echo lộ");
    for other in [
        "https://github.com/chu/kho-khac/actions/runs/52/job/16",
        "https://github.com/chu/kho/actions/runs/52/job/16/../../x",
        "https://github.com/chu/kho/actions/runs/52/job/",
        "",
    ] {
        assert!(repo.with(|forge| forge.job_log(other)).is_err(), "{other}");
    }
    assert!(!repo.home.join("args").exists());
}
