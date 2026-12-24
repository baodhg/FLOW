use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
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
