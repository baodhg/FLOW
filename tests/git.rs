use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use flow_local::branch_trail::{
    BranchStepOperation, DiffMode, StartPoint, capture, diff_against_base,
    diff_branch_against_base, diff_branch_since_start, diff_since_start, diff_uncommitted, poll,
    poll_with_interval, trail,
};
use flow_local::error::ErrorCode;
use flow_local::git::{FileStatus, diff, diff_inside, diff_with_base, list_repositories};
use tempfile::TempDir;

fn git(directory: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn repository(directory: &Path) {
    fs::create_dir_all(directory).unwrap();
    git(directory, &["init", "-b", "main"]);
    git(directory, &["config", "user.name", "Test"]);
    git(directory, &["config", "user.email", "test@example.invalid"]);
    fs::write(directory.join("tracked.rs"), "fn original() {}\n").unwrap();
    git(directory, &["add", "."]);
    git(directory, &["commit", "-m", "initial"]);
}

fn commit_file(directory: &Path, name: &str) {
    fs::write(
        directory.join(name),
        format!("fn {}() {{}}\n", name.replace('.', "_")),
    )
    .unwrap();
    git(directory, &["add", name]);
    git(directory, &["commit", "-m", name]);
}

#[test]
fn mỗi_worktree_nêu_upstream_số_commit_lệch_và_nhánh_remote_đã_xoá() {
    let root = TempDir::new().unwrap();
    let (remote, main) = (root.path().join("remote.git"), root.path().join("main"));
    repository(&main);
    git(root.path(), &["init", "--bare", "-b", "main", "remote.git"]);
    git(
        &main,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&main, &["push", "-u", "origin", "main"]);
    for name in ["pushed", "gone", "local"] {
        git(
            &main,
            &[
                "worktree",
                "add",
                "--no-track",
                "-b",
                name,
                &format!("../{name}"),
            ],
        );
    }
    let at = |name: &str| root.path().join(name);
    git(&at("pushed"), &["push", "-u", "origin", "pushed"]);
    commit_file(&at("pushed"), "ahead.rs");
    git(&at("gone"), &["push", "-u", "origin", "gone"]);
    git(&main, &["push", "origin", "--delete", "gone"]);
    commit_file(&at("local"), "local.rs");

    let listing = list_repositories(&main, 1).unwrap();

    let mut places: Vec<_> = listing.repos[0]
        .worktrees
        .iter()
        .map(|tree| {
            (
                tree.branch.as_deref().unwrap(),
                tree.upstream.as_deref(),
                tree.is_upstream_gone,
                tree.ahead,
            )
        })
        .collect();
    places.sort_unstable();
    assert_eq!(
        places,
        [
            ("gone", Some("origin/gone"), true, 0),
            ("local", None, false, 0),
            ("main", Some("origin/main"), false, 0),
            ("pushed", Some("origin/pushed"), false, 1),
        ]
    );
}

#[test]
fn nhánh_đã_đẩy_mà_chưa_đặt_upstream_thì_so_với_nhánh_cùng_tên_trên_remote() {
    let root = TempDir::new().unwrap();
    let (remote, main) = (root.path().join("remote.git"), root.path().join("main"));
    repository(&main);
    git(root.path(), &["init", "--bare", "-b", "main", "remote.git"]);
    git(
        &main,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&main, &["switch", "-c", "agent/x"]);
    git(&main, &["push", "origin", "agent/x"]);
    commit_file(&main, "one.rs");
    commit_file(&main, "two.rs");
    git(&main, &["push", "origin", "agent/x:other/agent/x"]);

    let listing = list_repositories(&main, 1).unwrap();

    let tree = &listing.repos[0].worktrees[0];
    assert_eq!(tree.upstream.as_deref(), Some("origin/agent/x"));
    assert_eq!(
        (tree.ahead, tree.behind, tree.is_upstream_gone),
        (2, 0, false)
    );
}

#[test]
fn lịch_sử_ghi_hai_commit_trên_nhánh_tính_năng_rồi_quay_lại_main() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = StartPoint::capture(root.path()).unwrap();
    git(root.path(), &["switch", "-c", "feat"]);
    commit_file(root.path(), "one.rs");
    commit_file(root.path(), "two.rs");
    git(root.path(), &["switch", "main"]);

    let history = trail(&start).unwrap();

    assert!(history.steps.iter().any(|step| {
        step.from_branch.as_deref() == Some("feat")
            && step.to_branch.as_deref() == Some("main")
            && step.commits_on_from == 2
    }));
}

#[test]
fn lịch_sử_worktree_phụ_đọc_reflog_riêng_của_cây_đó() {
    let root = TempDir::new().unwrap();
    let primary = root.path().join("primary");
    let linked = root.path().join("linked");
    repository(&primary);
    git(
        &primary,
        &[
            "worktree",
            "add",
            "-b",
            "linked-base",
            linked.to_str().unwrap(),
            "main",
        ],
    );
    let start = capture(&linked).unwrap();
    git(&linked, &["switch", "-c", "feat-linked"]);
    commit_file(&linked, "linked.rs");
    git(&linked, &["switch", "linked-base"]);

    let history = trail(&start).unwrap();

    assert_eq!(history.worktree, start.worktree);
    assert!(history.steps.iter().any(|step| {
        step.from_branch.as_deref() == Some("feat-linked")
            && step.to_branch.as_deref() == Some("linked-base")
    }));
}

#[test]
fn poll_phát_hiện_nhánh_tạo_mà_không_checkout() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = capture(root.path()).unwrap();
    git(root.path(), &["branch", "side", "main"]);

    let (state, snapshot) = poll(&start, None).unwrap();
    let (unchanged, _) = poll(&start, Some(&snapshot)).unwrap();

    assert!(state.changed);
    assert!(!unchanged.changed);
    assert!(!state.branch_changed);
    let history = trail(&start).unwrap();
    assert!(
        history
            .new_branches
            .iter()
            .any(|branch| branch.name == "side")
    );
}

#[test]
fn poll_đối_chiếu_định_kỳ_phát_hiện_ref_lồng() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["update-ref", "refs/heads/feat/x", "main"]);
    commit_file(root.path(), "nested-target.rs");
    let target = git_output(root.path(), &["rev-parse", "HEAD"]);
    let start = capture(root.path()).unwrap();
    let (initial, snapshot) =
        poll_with_interval(&start, None, std::time::Duration::from_secs(30)).unwrap();
    assert!(!initial.changed);
    git(root.path(), &["update-ref", "refs/heads/feat/x", &target]);

    let (before_due, snapshot) =
        poll_with_interval(&start, Some(&snapshot), std::time::Duration::from_secs(30)).unwrap();
    let (after_due, _) = poll_with_interval(
        &start,
        Some(&snapshot.with_elapsed(std::time::Duration::from_secs(31))),
        std::time::Duration::from_secs(30),
    )
    .unwrap();

    assert!(!before_due.changed);
    assert!(after_due.changed);
    assert!(
        after_due
            .current
            .branches
            .iter()
            .any(|branch| branch.name == "feat/x")
    );
}

#[test]
fn poll_thấy_ngay_nhánh_mới_nằm_trong_thư_mục_nhánh_đã_có() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["branch", "feat/first"]);
    let start = capture(root.path()).unwrap();
    let (_, snapshot) =
        poll_with_interval(&start, None, std::time::Duration::from_secs(30)).unwrap();
    git(root.path(), &["branch", "feat/second"]);

    let (created, snapshot) =
        poll_with_interval(&start, Some(&snapshot), std::time::Duration::from_secs(30)).unwrap();
    let (quiet, snapshot) =
        poll_with_interval(&start, Some(&snapshot), std::time::Duration::from_secs(30)).unwrap();
    git(root.path(), &["branch", "-D", "feat/second"]);
    let (deleted, _) =
        poll_with_interval(&start, Some(&snapshot), std::time::Duration::from_secs(30)).unwrap();

    let has_second = |poll: &flow_local::branch_trail::BranchPoll| {
        let mut branches = poll.current.branches.iter();
        branches.any(|branch| branch.name == "feat/second")
    };
    assert!(created.changed && has_second(&created));
    assert!(!quiet.changed);
    assert!(deleted.changed && !has_second(&deleted));
}

#[test]
fn poll_phát_hiện_head_ngay_trước_hạn_đối_chiếu() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = capture(root.path()).unwrap();
    let (_, snapshot) =
        poll_with_interval(&start, None, std::time::Duration::from_secs(30)).unwrap();
    git(root.path(), &["switch", "--detach", "HEAD"]);

    let (state, _) =
        poll_with_interval(&start, Some(&snapshot), std::time::Duration::from_secs(30)).unwrap();

    assert!(state.changed);
    assert!(state.branch_changed);
}

#[test]
fn poll_không_chạy_git_khi_tệp_theo_dõi_không_đổi() {
    let root = TempDir::new().unwrap();
    let main = root.path().join("main");
    let linked = root.path().join("linked");
    repository(&main);
    git(&main, &["worktree", "add", "-b", "side", "../linked"]);
    let start = capture(&linked).unwrap();
    let (_, snapshot) = poll(&start, None).unwrap();
    fs::write(linked.join(".git"), "gitdir: /missing").unwrap();
    assert!(poll(&start, None).is_err());

    let (state, _) = poll(&start, Some(&snapshot)).unwrap();

    assert!(!state.changed);
    assert_eq!(state.current.branch.as_deref(), Some("side"));
}

#[test]
fn diff_của_nhánh_không_checkout_chỉ_gồm_commit_của_nhánh_đó() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "old"]);
    commit_file(root.path(), "before.rs");
    let start = capture(root.path()).unwrap();
    commit_file(root.path(), "after.rs");
    git(root.path(), &["switch", "-c", "new", "main"]);
    commit_file(root.path(), "fresh.rs");
    git(root.path(), &["switch", "main"]);
    fs::write(root.path().join("dirty.rs"), "fn dirty() {}\n").unwrap();

    let old = diff_branch_since_start(&start, "old").unwrap();
    let new = diff_branch_since_start(&start, "new").unwrap();
    let against = diff_branch_against_base(root.path(), "old", None).unwrap();

    assert_eq!(paths(&old.report.files), ["after.rs"]);
    assert_eq!(old.start_point_is_ancestor, Some(true));
    assert_eq!(paths(&new.report.files), ["fresh.rs"]);
    assert_eq!(new.start_point_is_ancestor, Some(false));
    assert_eq!(paths(&against.report.files), ["after.rs", "before.rs"]);
    assert_eq!(against.mode, DiffMode::AgainstBase);
    for name in ["missing", "-x", "old^", "old..new", ""] {
        assert!(diff_branch_against_base(root.path(), name, None).is_err());
        assert!(diff_branch_since_start(&start, name).is_err());
    }
}

#[test]
fn lịch_sử_phát_hiện_nhánh_đã_đổi_sha_mà_không_checkout() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["branch", "side", "main"]);
    let start = capture(root.path()).unwrap();
    commit_file(root.path(), "next.rs");
    git(root.path(), &["branch", "-f", "side", "HEAD"]);

    let history = trail(&start).unwrap();

    assert!(
        history
            .changed_branches
            .iter()
            .any(|branch| branch.name == "side")
    );
}

#[test]
fn lịch_sử_đánh_dấu_head_tách_rời() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = capture(root.path()).unwrap();
    git(root.path(), &["switch", "--detach", "HEAD"]);

    let (state, _) = poll(&start, None).unwrap();
    let history = trail(&start).unwrap();

    assert!(state.branch_changed);
    assert!(state.current.detached);
    assert!(
        history.steps.iter().any(|step| {
            step.from_branch.as_deref() == Some("main") && step.to_branch.is_none()
        })
    );
}

#[test]
fn lịch_sử_gộp_rebase_thành_một_bước_và_đếm_commit_mới() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "feat"]);
    commit_file(root.path(), "feature.rs");
    git(root.path(), &["switch", "main"]);
    commit_file(root.path(), "base.rs");
    git(root.path(), &["switch", "feat"]);
    let start = capture(root.path()).unwrap();
    git(root.path(), &["rebase", "main"]);

    let history = trail(&start).unwrap();

    assert_eq!(history.steps.len(), 1);
    assert_eq!(history.steps[0].operation, BranchStepOperation::Rebase);
    assert_eq!(history.steps[0].from_branch.as_deref(), Some("feat"));
    assert_eq!(history.steps[0].to_branch.as_deref(), Some("feat"));
    assert_eq!(history.steps[0].onto.as_deref(), Some("main"));
    assert_eq!(history.current_branch_commits, 1);
    assert_eq!(history.unrecognized_entries, 0);
}

#[test]
fn rebase_lên_commit_đã_ghim_thì_lịch_sử_chỉ_nêu_tên_nhánh() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "feat"]);
    commit_file(root.path(), "feature.rs");
    git(root.path(), &["switch", "main"]);
    commit_file(root.path(), "base.rs");
    git(root.path(), &["switch", "feat"]);
    let start = capture(root.path()).unwrap();
    let writer = flow_local::git_write::Writer::open(root.path(), &[]).unwrap();
    let listed = flow_local::git_branches::branches(root.path()).unwrap();
    let main = listed.local.iter().find(|branch| branch.name == "main");
    let rebase = flow_local::git_branches::GitAction::Rebase {
        onto: "main".to_owned(),
        commit: main.unwrap().commit.clone(),
    };
    writer.act(&rebase, Some("feat")).unwrap();

    let history = trail(&start).unwrap();

    assert_eq!(history.steps[0].onto.as_deref(), Some("main"));
}

#[test]
fn lịch_sử_reset_lùi_ghi_nhận_delta_commit_âm() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    commit_file(root.path(), "before-reset.rs");
    let start = capture(root.path()).unwrap();
    git(root.path(), &["reset", "--hard", "HEAD~1"]);

    let history = trail(&start).unwrap();

    assert_eq!(history.current_branch_commits, -1);
    assert_eq!(history.unrecognized_entries, 0);
}

#[test]
fn lịch_sử_fast_forward_tính_commit_theo_delta_sha() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "feat"]);
    commit_file(root.path(), "fast-forward.rs");
    git(root.path(), &["switch", "main"]);
    let start = capture(root.path()).unwrap();
    git(root.path(), &["merge", "--ff-only", "feat"]);

    let history = trail(&start).unwrap();

    assert_eq!(history.current_branch_commits, 1);
    assert_eq!(history.unrecognized_entries, 0);
}

#[test]
fn lịch_sử_pull_fast_forward_tính_commit_theo_delta_sha() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "feat"]);
    commit_file(root.path(), "pulled.rs");
    git(root.path(), &["switch", "main"]);
    let start = capture(root.path()).unwrap();
    git(root.path(), &["pull", ".", "feat"]);

    let history = trail(&start).unwrap();

    assert_eq!(history.current_branch_commits, 1);
    assert_eq!(history.unrecognized_entries, 0);
}

#[test]
fn lịch_sử_commit_đầu_tiên_trên_nhánh_mồ_côi_được_đếm() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = capture(root.path()).unwrap();
    git(root.path(), &["switch", "--orphan", "fresh"]);
    commit_file(root.path(), "first.rs");

    let history = trail(&start).unwrap();

    assert_eq!(history.current_branch_commits, 1);
    assert_eq!(history.unrecognized_entries, 0);
}

#[test]
fn lịch_sử_amend_không_tăng_đếm_commit() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = capture(root.path()).unwrap();
    commit_file(root.path(), "amended.rs");
    git(root.path(), &["commit", "--amend", "--no-edit"]);

    let history = trail(&start).unwrap();

    assert_eq!(history.current_branch_commits, 1);
    assert_eq!(history.unrecognized_entries, 0);
}

#[test]
fn diff_từ_điểm_xuất_phát_fallback_khi_rebase_thay_sha() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "feat"]);
    commit_file(root.path(), "feature.rs");
    let start = capture(root.path()).unwrap();
    git(root.path(), &["switch", "main"]);
    commit_file(root.path(), "base.rs");
    git(root.path(), &["switch", "feat"]);
    git(root.path(), &["rebase", "main"]);

    let result = diff_since_start(&start).unwrap();

    assert_eq!(result.mode, DiffMode::SinceStart);
    assert_eq!(result.start_point_is_ancestor, Some(false));
    assert!(result.fallback_reason.is_some());
    assert!(
        result
            .report
            .files
            .iter()
            .any(|file| file.path == "feature.rs")
    );
}

#[test]
fn ba_kiểu_diff_có_nhãn_và_tái_dùng_bộ_lọc() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "feat"]);
    let start = capture(root.path()).unwrap();
    commit_file(root.path(), "committed.rs");
    fs::write(root.path().join("dirty.rs"), "fn dirty() {}\n").unwrap();

    let since_start = diff_since_start(&start).unwrap();
    let against_base = diff_against_base(root.path(), Some("main")).unwrap();
    let uncommitted = diff_uncommitted(root.path()).unwrap();

    assert_eq!(since_start.mode, DiffMode::SinceStart);
    assert_eq!(since_start.start_point_is_ancestor, Some(true));
    assert!(
        since_start
            .report
            .files
            .iter()
            .any(|file| file.path == "committed.rs")
    );
    assert_eq!(against_base.mode, DiffMode::AgainstBase);
    assert!(
        against_base
            .report
            .files
            .iter()
            .any(|file| file.path == "committed.rs")
    );
    assert_eq!(uncommitted.mode, DiffMode::Uncommitted);
    assert_eq!(
        uncommitted
            .report
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        ["dirty.rs"]
    );
}

#[test]
fn reflog_tắt_trả_lỗi_rõ_ràng() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    fs::remove_file(root.path().join(".git/logs/HEAD")).unwrap();
    git(root.path(), &["config", "core.logAllRefUpdates", "false"]);
    let start = capture(root.path()).unwrap();

    let error = trail(&start).unwrap_err();

    assert!(error.to_string().contains("HEAD reflog"));
    assert!(!error.causes().is_empty());
}

#[test]
fn diff_cây_chính_đang_ở_nhánh_tính_thay_đổi_so_với_main() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "feat"]);
    for name in ["one.rs", "two.rs"] {
        fs::write(root.path().join(name), "fn added() {}\n").unwrap();
        git(root.path(), &["add", name]);
        git(root.path(), &["commit", "-m", name]);
    }

    let report = diff(root.path()).unwrap();

    assert_eq!(report.base_branch, "main");
    assert_eq!(report.files.len(), 2);
}

#[test]
fn diff_worktree_khác_vẫn_dùng_main_khi_cây_chính_ở_feat() {
    let root = TempDir::new().unwrap();
    let primary = root.path().join("primary");
    let linked = root.path().join("linked");
    repository(&primary);
    git(&primary, &["switch", "-c", "feat"]);
    fs::write(primary.join("primary.rs"), "fn primary() {}\n").unwrap();
    git(&primary, &["add", "primary.rs"]);
    git(&primary, &["commit", "-m", "primary"]);
    git(
        &primary,
        &[
            "worktree",
            "add",
            "-b",
            "other",
            linked.to_str().unwrap(),
            "main",
        ],
    );
    fs::write(linked.join("other.rs"), "fn other() {}\n").unwrap();
    git(&linked, &["add", "other.rs"]);
    git(&linked, &["commit", "-m", "other"]);

    let report = diff(&linked).unwrap();

    assert_eq!(report.base_branch, "main");
    assert_eq!(paths(&report.files), ["other.rs"]);
}

#[test]
fn diff_không_tìm_thấy_gốc_trả_lỗi_có_nguyên_nhân() {
    let root = TempDir::new().unwrap();
    git(root.path(), &["init", "-b", "trunk"]);
    git(root.path(), &["config", "user.name", "Test"]);
    git(
        root.path(),
        &["config", "user.email", "test@example.invalid"],
    );
    fs::write(root.path().join("tracked.rs"), "fn tracked() {}\n").unwrap();
    git(root.path(), &["add", "."]);
    git(root.path(), &["commit", "-m", "initial"]);

    let error = diff(root.path()).unwrap_err();

    assert_eq!(error.code, ErrorCode::WorkspaceUnreadable);
    assert!(!error.causes().is_empty());
}

#[test]
fn diff_ưu_tiên_origin_head_và_ghi_merge_base() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "release"]);
    fs::write(root.path().join("release.rs"), "fn release() {}\n").unwrap();
    git(root.path(), &["add", "release.rs"]);
    git(root.path(), &["commit", "-m", "release"]);
    git(
        root.path(),
        &["update-ref", "refs/remotes/origin/release", "HEAD"],
    );
    git(
        root.path(),
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/release",
        ],
    );
    fs::write(
        root.path().join("local-release.rs"),
        "fn local_release() {}\n",
    )
    .unwrap();
    git(root.path(), &["add", "local-release.rs"]);
    git(root.path(), &["commit", "-m", "local release diverges"]);
    git(root.path(), &["switch", "-c", "feature", "main"]);
    fs::write(root.path().join("feature.rs"), "fn feature() {}\n").unwrap();
    git(root.path(), &["add", "feature.rs"]);
    git(root.path(), &["commit", "-m", "feature"]);

    let report = diff(root.path()).unwrap();

    assert_eq!(report.base_branch, "origin/release");
    assert_eq!(
        report.merge_base,
        git_output(
            root.path(),
            &["merge-base", "refs/remotes/origin/release", "HEAD"]
        )
    );
    assert_eq!(paths(&report.files), ["feature.rs"]);
}

#[test]
fn diff_chấp_nhận_gốc_tùy_chọn_qua_api() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["switch", "-c", "release"]);
    fs::write(root.path().join("release.rs"), "fn release() {}\n").unwrap();
    git(root.path(), &["add", "release.rs"]);
    git(root.path(), &["commit", "-m", "release"]);
    git(root.path(), &["switch", "-c", "feature", "main"]);
    fs::write(root.path().join("feature.rs"), "fn feature() {}\n").unwrap();
    git(root.path(), &["add", "feature.rs"]);
    git(root.path(), &["commit", "-m", "feature"]);

    let report = diff_with_base(root.path(), Some("release")).unwrap();

    assert_eq!(report.base_branch, "release");
    assert_eq!(paths(&report.files), ["feature.rs"]);
}

fn git_output(directory: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(directory)
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn liệt_kê_worktree_và_diff_che_bí_mật_đếm_tệp_và_chặn_config_độc() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    let linked = root.path().join("linked");
    repository(&repo);
    git(
        &repo,
        &["worktree", "add", "-b", "feature", linked.to_str().unwrap()],
    );
    fs::write(
        linked.join("tracked.rs"),
        "fn changed() {}\napi_key = \"abcdefghijk\"\n",
    )
    .unwrap();
    fs::write(linked.join(".env"), "API_KEY=super-secret-value\n").unwrap();
    fs::write(linked.join("Cargo.lock"), "version = 4\n").unwrap();
    fs::write(linked.join("binary.dat"), [0, 1, 2, 3]).unwrap();
    let listed = list_repositories(root.path(), 2).unwrap();
    assert_eq!(listed.repos.len(), 1);
    assert_eq!(listed.repos[0].worktrees.len(), 2);
    assert_eq!(listed.repos[0].branch.as_deref(), Some("main"));
    let report = diff(&linked).unwrap();
    let serialized = serde_json::to_string(&report).unwrap();
    assert!(!serialized.contains("super-secret-value"));
    assert!(!serialized.contains("abcdefghijk"));
    assert_eq!(report.redacted_lines, 1);
    assert!(
        report
            .omitted
            .iter()
            .any(|item| item.path.ends_with(".env"))
    );
    assert!(report.omitted.iter().any(|item| item.path == "binary.dat"));
    assert!(report.omitted.iter().any(|item| item.path == "Cargo.lock"));
    assert!(report.files.iter().any(|file| file.path == "tracked.rs"));
}

#[test]
fn danh_sách_đếm_repo_hỏng_và_symlink_ra_ngoài() {
    let root = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    repository(outside.path());
    let good = root.path().join("good");
    repository(&good);
    fs::create_dir(root.path().join("broken")).unwrap();
    fs::write(root.path().join("broken/.git"), "invalid").unwrap();
    symlink(outside.path(), root.path().join("outside-link")).unwrap();
    let listed = list_repositories(root.path(), 3).unwrap();
    assert_eq!(listed.repos.len(), 2);
    assert_eq!(listed.skipped, 2);
    assert!(listed.repos.iter().any(|repo| repo.readable));
}

#[test]
fn fsmonitor_độc_không_chạy_khi_đọc_trạng_thái_git() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    repository(&repo);
    let marker = root.path().join("executed");
    let hook = root.path().join("hook.sh");
    fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    git(&repo, &["config", "core.fsmonitor", hook.to_str().unwrap()]);
    let listed = list_repositories(root.path(), 2).unwrap();
    assert_eq!(listed.repos.len(), 1);
    assert!(!marker.exists());
}

fn make_driver_fixture(
    root: &Path,
    key: &str,
    include: Option<&str>,
) -> (TempDir, PathBuf, PathBuf) {
    let directory = TempDir::new_in(root).unwrap();
    let repo = directory.path().join("repo");
    repository(&repo);
    fs::write(repo.join(".gitattributes"), "* filter=evil diff=evil\n").unwrap();
    fs::write(repo.join("tracked.rs"), "fn dirty() {}\n").unwrap();
    let marker = directory.path().join("executed");
    let command = format!("sh -c 'touch {}; cat'", marker.display());
    if let Some(include) = include {
        let config = directory.path().join("included.gitconfig");
        let name = key.split('.').next_back().unwrap();
        let section = if key.starts_with("diff.") {
            "diff"
        } else {
            "filter"
        };
        fs::write(
            &config,
            format!("[{section} \"evil\"]\n {name} = {command}\n"),
        )
        .unwrap();
        if include == "if" {
            let config_path = repo.join(".git/config");
            let mut file = fs::OpenOptions::new()
                .append(true)
                .open(config_path)
                .unwrap();
            writeln!(
                file,
                "\n[includeIf \"gitdir:**/.git\"]\n path = {}",
                config.display()
            )
            .unwrap();
        } else {
            git(&repo, &["config", "include.path", config.to_str().unwrap()]);
        }
    } else {
        let section = if key.starts_with("diff.") {
            "diff.evil"
        } else {
            "filter.evil"
        };
        let name = key.split('.').next_back().unwrap();
        git(&repo, &["config", &format!("{section}.{name}"), &command]);
    }
    let section = if key.starts_with("diff.") {
        "diff.evil"
    } else {
        "filter.evil"
    };
    let name = key.split('.').next_back().unwrap();
    let configured = Command::new("git")
        .args(["config", "--get", &format!("{section}.{name}")])
        .current_dir(&repo)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(
        configured.status.success(),
        "{key} config did not load: {}",
        String::from_utf8_lossy(&configured.stderr)
    );
    (directory, repo, marker)
}

fn assert_git_reads_do_not_run(root: &Path, key: &str, include: Option<&str>) {
    let (_directory, repo, marker) = make_driver_fixture(root, key, include);
    let search_root = repo.parent().unwrap();
    let _ = list_repositories(search_root, 1);
    let repos_executed = marker.exists();
    let _ = fs::remove_file(&marker);
    let _ = diff(&repo);
    let diff_executed = marker.exists();
    assert!(!repos_executed, "repos executed {key} from {include:?}");
    assert!(!diff_executed, "diff executed {key} from {include:?}");
}

#[test]
fn cấu_hình_repo_không_chạy_filter_hoặc_diff_driver() {
    let root = TempDir::new().unwrap();
    for key in [
        "filter.evil.process",
        "filter.evil.clean",
        "diff.evil.textconv",
        "diff.evil.command",
    ] {
        assert_git_reads_do_not_run(root.path(), key, None);
    }
}

#[test]
fn cấu_hình_include_path_không_chạy_filter_hoặc_diff_driver() {
    let root = TempDir::new().unwrap();
    for key in [
        "filter.evil.process",
        "filter.evil.clean",
        "diff.evil.textconv",
        "diff.evil.command",
    ] {
        assert_git_reads_do_not_run(root.path(), key, Some("path"));
    }
}

#[test]
fn cấu_hình_include_if_không_chạy_filter_hoặc_diff_driver() {
    let root = TempDir::new().unwrap();
    for key in [
        "filter.evil.process",
        "filter.evil.clean",
        "diff.evil.textconv",
        "diff.evil.command",
    ] {
        assert_git_reads_do_not_run(root.path(), key, Some("if"));
    }
}

#[test]
fn attributes_repo_không_chọn_filter_kể_cả_tệp_info() {
    let root = TempDir::new().unwrap();
    let (_directory, repo, marker) = make_driver_fixture(root.path(), "filter.evil.process", None);
    fs::write(
        repo.join(".git/info/attributes"),
        "* filter=evil diff=evil\n",
    )
    .unwrap();
    let _ = list_repositories(repo.parent().unwrap(), 1);
    let repos_executed = marker.exists();
    let _ = fs::remove_file(&marker);
    let _ = diff(&repo);
    let diff_executed = marker.exists();
    assert!(
        !repos_executed,
        "repos executed a filter selected by info/attributes"
    );
    assert!(
        !diff_executed,
        "diff executed a filter selected by info/attributes"
    );
}

#[test]
fn worktree_tách_rời_được_đánh_dấu_và_giới_hạn_độ_sâu() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    let detached = root.path().join("detached");
    repository(&repo);
    git(
        &repo,
        &[
            "worktree",
            "add",
            "--detach",
            detached.to_str().unwrap(),
            "HEAD",
        ],
    );
    let listed = list_repositories(root.path(), 1).unwrap();
    assert_eq!(listed.repos.len(), 1);
    assert_eq!(listed.repos[0].worktrees.len(), 2);
    assert!(
        listed.repos[0]
            .worktrees
            .iter()
            .any(|worktree| worktree.detached)
    );
    assert_eq!(list_repositories(root.path(), 0).unwrap().repos.len(), 0);
}

#[test]
fn diff_lớn_bị_cắt_và_được_báo_rõ() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    fs::write(root.path().join("tracked.rs"), "x".repeat(1_100_000)).unwrap();
    let report = diff(root.path()).unwrap();
    assert!(report.truncated);
}

fn paths(files: &[flow_local::git::DiffFile]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

#[test]
fn tệp_văn_bản_chưa_theo_dõi_hiện_như_tệp_mới_và_che_bí_mật() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["config", "status.showUntrackedFiles", "no"]);
    fs::create_dir(root.path().join("mới")).unwrap();
    fs::write(
        root.path().join("mới/tệp mới.rs"),
        "fn added() {}\napi_key = \"abcdefghijk\"\n",
    )
    .unwrap();
    symlink("/etc/hosts", root.path().join("link")).unwrap();
    let report = diff(root.path()).unwrap();
    assert_eq!(paths(&report.files), ["mới/tệp mới.rs"]);
    let hunk = &report.files[0].hunks[0];
    assert_eq!(hunk.header, "@@ -0,0 +1,2 @@");
    assert_eq!(hunk.lines[0].kind, "+");
    assert_eq!(hunk.lines[0].old_line, None);
    assert_eq!(hunk.lines[1].new_line, Some(2));
    assert_eq!(hunk.lines[1].text, "[redacted]");
    assert_eq!(report.redacted_lines, 1);
    assert_eq!(report.omitted[0].path, "link");
    assert_eq!(report.omitted[0].reason, "not_a_file");
}

#[test]
fn tên_tệp_có_dấu_hoặc_ngoặc_kép_không_lẫn_vào_tệp_khác() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let names = ["tiếng việt.rs", "a b/c.rs", "ngoặc\"kép.rs", "bí mật/.env"];
    for name in names {
        let file = root.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "old_value\n").unwrap();
    }
    git(root.path(), &["add", "."]);
    git(root.path(), &["commit", "-m", "names"]);
    for name in names {
        fs::write(root.path().join(name), "new_value\n").unwrap();
    }
    let report = diff(root.path()).unwrap();
    let mut found = paths(&report.files);
    found.sort_unstable();
    assert_eq!(found, ["a b/c.rs", "ngoặc\"kép.rs", "tiếng việt.rs"]);
    assert!(report.files.iter().all(|file| file.hunks.len() == 1));
    assert_eq!(report.omitted[0].path, "bí mật/.env");
}

#[test]
fn cấu_hình_hiển_thị_diff_của_repo_không_làm_mất_tệp_hay_lệch_số_dòng() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    fs::write(root.path().join("tracked.rs"), "one\n\nthree\n").unwrap();
    git(root.path(), &["commit", "-am", "blank"]);
    for (key, value) in [
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.suppressBlankEmpty", "true"),
    ] {
        git(root.path(), &["config", key, value]);
    }
    fs::write(root.path().join("tracked.rs"), "one\n\nTHREE\n").unwrap();
    let report = diff(root.path()).unwrap();
    assert_eq!(paths(&report.files), ["tracked.rs"]);
    let lines = &report.files[0].hunks[0].lines;
    assert_eq!(lines.last().unwrap().new_line, Some(3));
}

#[test]
fn khoá_riêng_nhiều_dòng_được_che_trọn_kể_cả_khi_hunk_nằm_giữa_khoá() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let body = |fill: &str| -> Vec<String> { (0..12).map(|_| fill.repeat(64)).collect() };
    let key = |lines: &[String]| {
        format!(
            "before\n-----BEGIN RSA PRIVATE KEY-----\n{}\nQ0Q0\n-----END RSA PRIVATE KEY-----\nafter\n",
            lines.join("\n")
        )
    };
    fs::write(root.path().join("notes.md"), key(&body("a"))).unwrap();
    git(root.path(), &["add", "."]);
    git(root.path(), &["commit", "-m", "key"]);
    let mut middle = body("a");
    middle[6] = "b".repeat(64);
    fs::write(root.path().join("notes.md"), key(&middle)).unwrap();
    let report = diff(root.path()).unwrap();
    let serialized = serde_json::to_string(&report).unwrap();
    assert!(!serialized.contains("aaaaaaaa") && !serialized.contains("bbbbbbbb"));

    let mut end = body("a");
    end[11] = "c".repeat(64);
    fs::write(root.path().join("notes.md"), key(&end)).unwrap();
    let report = diff(root.path()).unwrap();
    let serialized = serde_json::to_string(&report).unwrap();
    assert!(!serialized.contains("Q0Q0") && !serialized.contains("cccccccc"));
    assert!(serialized.contains("after"));

    fs::write(root.path().join("fresh.md"), key(&body("d"))).unwrap();
    git(root.path(), &["add", "fresh.md"]);
    let report = diff(root.path()).unwrap();
    let serialized = serde_json::to_string(&report).unwrap();
    assert!(!serialized.contains("dddddddd"));
}

#[test]
fn đổi_tên_tệp_bí_mật_không_làm_lộ_nội_dung_cũ() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    fs::write(root.path().join(".env"), "FIRST=1\nSECOND=2\nTHIRD=3\n").unwrap();
    git(root.path(), &["add", "-f", "."]);
    git(root.path(), &["commit", "-m", "env"]);
    git(root.path(), &["mv", ".env", "plain.md"]);
    fs::write(root.path().join("plain.md"), "FIRST=1\nSECOND=2\n").unwrap();
    let report = diff(root.path()).unwrap();
    assert!(!serde_json::to_string(&report).unwrap().contains("THIRD"));
    assert!(report.omitted.iter().any(|item| item.path == ".env"));
}

#[test]
fn tệp_nằm_sau_giới_hạn_kích_thước_vẫn_được_nêu_tên() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    fs::write(root.path().join("zz.rs"), "last\n").unwrap();
    git(root.path(), &["add", "."]);
    git(root.path(), &["commit", "-m", "last"]);
    fs::write(root.path().join("tracked.rs"), "line\n".repeat(300_000)).unwrap();
    fs::write(root.path().join("zz.rs"), "changed\n").unwrap();
    let report = diff(root.path()).unwrap();
    assert!(report.truncated);
    let cut = report.omitted.iter().find(|item| item.path == "zz.rs");
    assert_eq!(cut.unwrap().reason, "size_limit");
}

#[test]
fn diff_theo_đường_dẫn_tương_đối_không_ra_ngoài_thư_mục() {
    let root = TempDir::new().unwrap();
    let folder = root.path().join("folder");
    repository(&folder.join("repo"));
    repository(&root.path().join("outside"));
    symlink(root.path().join("outside"), folder.join("link")).unwrap();
    let report = diff_inside(&folder, "repo").unwrap();
    assert_eq!(report.base_branch, "main");
    assert!(diff_inside(&folder.join("repo"), ".").is_ok());
    let absolute = root.path().join("outside");
    for path in ["../outside", "link", "", absolute.to_str().unwrap()] {
        let error = diff_inside(&folder, path).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgument, "{path}");
    }
    git(
        &folder.join("repo"),
        &["config", "core.worktree", absolute.to_str().unwrap()],
    );
    let error = diff_inside(&folder, "repo").unwrap_err();
    assert!(error.to_string().contains("different directory"), "{error}");
}

#[test]
fn thư_mục_có_tệp_git_trỏ_tới_repo_ngoài_bị_từ_chối() {
    let root = TempDir::new().unwrap();
    let outside = root.path().join("outside");
    repository(&outside);
    let folder = root.path().join("folder");
    fs::create_dir_all(folder.join("fake")).unwrap();
    fs::write(
        folder.join("fake/.git"),
        format!("gitdir: {}\n", outside.join(".git").display()),
    )
    .unwrap();
    let error = diff_inside(&folder, "fake").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgument);
}

#[test]
fn mỗi_tệp_có_trạng_thái_như_git_và_đổi_tên_giữ_tên_cũ() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let body = "line one\nline two\nline three\nline four\nline five\n";
    for name in ["cũ.rs", "gone.rs", "kind.rs", "pure b/x.rs"] {
        let file = root.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, format!("{name}\n{body}")).unwrap();
    }
    git(root.path(), &["add", "."]);
    git(root.path(), &["commit", "-m", "files"]);
    git(root.path(), &["config", "diff.renames", "false"]);
    git(root.path(), &["mv", "cũ.rs", "mới\"tên.rs"]);
    git(root.path(), &["mv", "pure b", "same b"]);
    fs::write(root.path().join("mới\"tên.rs"), format!("changed\n{body}")).unwrap();
    git(root.path(), &["rm", "gone.rs"]);
    fs::write(root.path().join("tracked.rs"), "fn changed() {}\n").unwrap();
    fs::write(root.path().join("added.rs"), "fn added() {}\n").unwrap();
    git(root.path(), &["add", "added.rs"]);
    fs::write(root.path().join("fresh.rs"), "fn fresh() {}\n").unwrap();
    fs::remove_file(root.path().join("kind.rs")).unwrap();
    symlink("tracked.rs", root.path().join("kind.rs")).unwrap();
    let report = diff(root.path()).unwrap();
    let found: Vec<_> = report
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.status, file.old_path.as_deref()))
        .collect();
    assert_eq!(
        found,
        [
            ("added.rs", FileStatus::Added, None),
            ("fresh.rs", FileStatus::Untracked, None),
            ("gone.rs", FileStatus::Deleted, None),
            ("kind.rs", FileStatus::Modified, None),
            ("mới\"tên.rs", FileStatus::Renamed, Some("cũ.rs")),
            ("same b/x.rs", FileStatus::Renamed, Some("pure b/x.rs")),
            ("tracked.rs", FileStatus::Modified, None),
        ]
    );
    assert!(report.files[5].hunks.is_empty());
    assert_eq!(report.files[3].hunks.len(), 2);
}

#[test]
fn đổi_tên_từ_tên_an_toàn_sang_tên_bí_mật_vẫn_nêu_tệp_cũ() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    git(root.path(), &["mv", "tracked.rs", ".env"]);
    let report = diff(root.path()).unwrap();
    assert_eq!(paths(&report.files), ["tracked.rs"]);
    assert_eq!(report.files[0].status, FileStatus::Deleted);
    assert_eq!(report.omitted[0].path, ".env");
}

#[test]
fn lịch_sử_dùng_cùng_mốc_với_lần_đọc_nhánh_khi_có_commit_mới() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = capture(root.path()).unwrap();
    commit_file(root.path(), "first.rs");
    let (first, snapshot) = poll(&start, None).unwrap();
    commit_file(root.path(), "second.rs");
    let earlier = snapshot.trail(&start).unwrap();
    assert_eq!(earlier.current_head, first.current.head);
    assert_eq!(earlier.current_branch_commits, 1);
    let (second, _) = poll(&start, Some(&snapshot)).unwrap();
    assert_ne!(first.current.head, second.current.head);
    assert_eq!(trail(&start).unwrap().current_branch_commits, 2);
}

#[test]
fn không_dùng_lần_đọc_của_cây_khác_để_dựng_lịch_sử() {
    let one = TempDir::new().unwrap();
    let other = TempDir::new().unwrap();
    repository(one.path());
    repository(other.path());
    let (_, snapshot) = poll(&capture(one.path()).unwrap(), None).unwrap();
    let error = snapshot.trail(&capture(other.path()).unwrap()).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgument);
}

#[test]
fn từ_chối_reflog_bị_ghi_lại_cùng_độ_dài_sau_khi_đọc_nhánh() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = capture(root.path()).unwrap();
    commit_file(root.path(), "first.rs");
    let (first, snapshot) = poll(&start, None).unwrap();
    let log = root.path().join(".git/logs/HEAD");
    let text = fs::read_to_string(&log).unwrap();
    fs::write(log, text.replace(&first.current.head, &start.head)).unwrap();
    assert_eq!(
        snapshot.trail(&start).unwrap_err().code,
        ErrorCode::WorkspaceUnreadable
    );
}

#[test]
fn reflog_thiếu_thông_điệp_nhưng_đúng_head_vẫn_đếm_dòng_chưa_nhận_diện() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let start = capture(root.path()).unwrap();
    commit_file(root.path(), "first.rs");
    let log = root.path().join(".git/logs/HEAD");
    let text = fs::read_to_string(&log).unwrap();
    let (header, _) = text.rsplit_once('\t').unwrap();
    fs::write(log, format!("{header}\n")).unwrap();
    let (_, snapshot) = poll(&start, None).unwrap();
    let expected = trail(&start).unwrap();
    assert_eq!(expected.unrecognized_entries, 1);
    assert_eq!(snapshot.trail(&start).unwrap(), expected);
}

#[test]
fn lấy_mốc_mỗi_phiên_chỉ_hỏi_đường_dẫn_git_một_lần() {
    const ROOT: &str = "FLOW_TEST_CAPTURE_ROOT";
    if let Some(root) = std::env::var_os(ROOT) {
        capture(Path::new(&root)).unwrap();
        return;
    }
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo with spaces");
    repository(&repo);
    let trace = root.path().join("trace");
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "lấy_mốc_mỗi_phiên_chỉ_hỏi_đường_dẫn_git_một_lần"])
        .env(ROOT, &repo)
        .env("GIT_TRACE", &trace)
        .status()
        .unwrap();
    assert!(status.success());
    let log = fs::read_to_string(trace).unwrap();
    assert_eq!(
        log.lines()
            .filter(|line| line.contains("rev-parse") && line.contains("--git-path"))
            .count(),
        1
    );
}

#[test]
fn hai_phiên_chung_worktree_lấy_mốc_riêng_qua_hai_lần_commit() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let first = capture(root.path()).unwrap();
    commit_file(root.path(), "first.rs");
    let second = capture(root.path()).unwrap();
    commit_file(root.path(), "second.rs");

    let (_, snapshot) = poll(&second, None).unwrap();
    assert_eq!(snapshot.trail(&first).unwrap().current_branch_commits, 2);
    assert_eq!(snapshot.trail(&second).unwrap().current_branch_commits, 1);
}

#[test]
fn đọc_nhánh_đang_đứng_ở_cây_phụ_thư_mục_con_và_head_tách_rời() {
    use flow_local::git::checked_out_branch;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("repo");
    fs::create_dir(&root).unwrap();
    assert_eq!(checked_out_branch(&root), None);
    repository(&root);
    git(&root, &["switch", "-c", "feat/a"]);
    let tree = directory.path().join("tree");
    git(
        &root,
        &["worktree", "add", "-b", "feat/b", tree.to_str().unwrap()],
    );
    fs::create_dir(tree.join("ui")).unwrap();
    assert_eq!(checked_out_branch(&root).as_deref(), Some("feat/a"));
    assert_eq!(
        checked_out_branch(&tree.join("ui")).as_deref(),
        Some("feat/b")
    );
    git(&tree, &["checkout", "--detach"]);
    assert_eq!(checked_out_branch(&tree), None);
}

#[test]
fn đọc_nội_dung_đã_commit_của_nhánh_khác_và_phân_biệt_tệp_vắng_với_lỗi() {
    use flow_local::git::{branch_tips, committed_text};
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    repository(root);
    git(root, &["switch", "-c", "feat/a"]);
    fs::write(root.join("[a].txt"), "của a\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "a"]);
    git(root, &["switch", "main"]);
    let tips = branch_tips(root, &["feat/a", "feat", "đã xoá"]).unwrap();
    assert_eq!(tips.keys().collect::<Vec<_>>(), ["feat/a"]);
    let commit = &tips["feat/a"];
    let text = committed_text(root, commit, "[a].txt").unwrap();
    assert_eq!(text.as_deref(), Some("của a\n"));
    assert_eq!(committed_text(root, commit, "a.txt").unwrap(), None);
    assert!(committed_text(root, "không có", "a.txt").is_err());
    assert!(branch_tips(root, &[]).unwrap().is_empty());
}

#[test]
fn diff_từ_lúc_bắt_đầu_theo_đúng_nhánh_đang_đứng_sau_khi_đổi_nhánh() {
    let root = TempDir::new().unwrap();
    let root = root.path();
    repository(root);
    git(root, &["switch", "-c", "feat/có-sẵn"]);
    commit_file(root, "cũ_b.rs");
    git(root, &["switch", "-c", "feat/a", "main"]);
    commit_file(root, "cũ_a.rs");
    let start = capture(root).unwrap();
    let paths = || -> Vec<_> {
        let found = diff_since_start(&start).unwrap();
        assert_eq!(found.fallback_reason, None);
        let files = found.report.files.into_iter();
        files.map(|file| file.path).collect()
    };
    for branch in [&["feat/có-sẵn"][..], &["-c", "feat/mới", "main"][..]] {
        git(root, &[&["switch"], branch].concat());
        assert!(paths().is_empty(), "{branch:?}");
        fs::write(root.join("tracked.rs"), "fn changed() {}\n").unwrap();
        assert_eq!(paths(), ["tracked.rs"]);
        git(root, &["commit", "-am", "work"]);
        assert_eq!(paths(), ["tracked.rs"]);
    }
}

#[test]
fn tệp_ẩn_diff_vẫn_có_trạng_thái_git_và_số_dòng() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    let linked = root.path().join("linked");
    repository(&repo);
    fs::write(repo.join("Cargo.lock"), "một\nhai\n").unwrap();
    fs::write(repo.join("app.min.js"), "a\n").unwrap();
    fs::write(repo.join("logo.dat"), [0, 1]).unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "thêm"]);
    git(
        &repo,
        &["worktree", "add", "-b", "feature", linked.to_str().unwrap()],
    );
    fs::write(linked.join("Cargo.lock"), "một\nba\n++ bốn\n").unwrap();
    fs::remove_file(linked.join("app.min.js")).unwrap();
    fs::write(linked.join("logo.dat"), [0, 2]).unwrap();
    fs::write(linked.join(".env"), "A=1\n").unwrap();
    let report = diff(&linked).unwrap();
    let seen = report.omitted.iter().map(|file| {
        (
            file.path.as_str(),
            file.status.map(|status| status.to_string()),
            file.added,
            file.removed,
        )
    });
    assert_eq!(
        seen.collect::<Vec<_>>(),
        [
            (".env", Some("untracked".to_owned()), None, None),
            ("Cargo.lock", Some("modified".to_owned()), Some(2), Some(1)),
            ("app.min.js", Some("deleted".to_owned()), Some(0), Some(1)),
            ("logo.dat", Some("modified".to_owned()), None, None),
        ]
    );
}
