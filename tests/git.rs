use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use flow_local::git::{diff, list_repositories};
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
fn danh_sach_dem_repo_hong_va_bo_qua_symlink_ra_ngoai() {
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
    assert_eq!(listed.skipped, 1);
    assert!(listed.repos.iter().any(|repo| repo.readable));
}

#[test]
fn fsmonitor_doc_khong_chay_khi_doc_trang_thai_git() {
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

#[test]
fn worktree_tach_rieng_duoc_danh_dau_va_gioi_han_do_sau() {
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
fn diff_lon_bi_cat_va_duoc_bao_ro() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    fs::write(root.path().join("tracked.rs"), "x".repeat(1_100_000)).unwrap();
    let report = diff(root.path()).unwrap();
    assert!(report.truncated);
}
