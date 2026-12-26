use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::json;
use tempfile::tempdir;

fn handoff(home: &Path, repo: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .env("HOME", home)
        .args(["handoff", "--repo"])
        .arg(repo)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn sample() -> String {
    json!({
        "version":1,"task":{"id":"loan","goal":"Gia hạn","status":"blocked"},
        "source":{"agent":"third","project":"library","worktree":"loan","branch":"feat/loan","commit":"unknown","state":"dirty"},
        "decisions":[],"constraints":[],"completed":[],"in_progress":["test"],
        "pending":[],"files":["loan.rs"],"attempts":[],"verification":[],
        "unknowns":[],"omissions":[],"next":"check the failed test"
    }).to_string()
}

#[test]
fn kiểm_và_liệt_kê_rỗng_không_tạo_kho_hoặc_nhận_xác_nhận_qua_ống_dẫn() {
    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    let run = |args: &[&str], input: &str| handoff(home.path(), repo.path(), args, input);
    assert!(run(&["check"], &sample()).status.success());
    let empty = run(&["list"], "");
    assert!(empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stdout).contains("No handoffs"));
    let refused = run(&["save"], &sample());
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("interactive terminal"));
    assert!(
        !run(&["save"], &format!("{}\nyes", sample()))
            .status
            .success()
    );
    assert!(!run(&["export", "loan"], "").status.success());
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
}

#[test]
fn lỗi_không_in_lại_nội_dung_đầu_vào() {
    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    let output = handoff(
        home.path(),
        repo.path(),
        &["check"],
        r#"{"private-message":true}"#,
    );
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("invalid handoff"));
    assert!(!error.contains("private-message"));
}

#[test]
fn không_đọc_nhầm_repo_khi_không_có_bản_ghi() {
    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    let result = handoff(home.path(), repo.path(), &["show", "loan"], "");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("no saved handoff"));
}

fn interactive(home: &Path, repo: &Path, args: &[&str], input: &str, answer: &str) -> bool {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};
    use std::time::{Duration, Instant};

    let mut data = tempfile::NamedTempFile::new().unwrap();
    data.write_all(input.as_bytes()).unwrap();
    let pair = native_pty_system().openpty(PtySize::default()).unwrap();
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", r#"exec "$@" < "$0""#]);
    command.arg(data.path());
    command.args([env!("CARGO_BIN_EXE_flow-local"), "handoff", "--repo"]);
    command.arg(repo);
    command.args(args);
    command.env("HOME", home);
    let mut child = pair.slave.spawn_command(command).unwrap();
    drop(pair.slave);
    let mut writer = pair.master.take_writer().unwrap();
    let mut reader = pair.master.try_clone_reader().unwrap();
    let answer = answer.to_owned();
    let responder = std::thread::spawn(move || {
        use std::io::Read;
        let mut output = Vec::new();
        let mut buffer = [0; 1024];
        let mut sent = false;
        while let Ok(n) = reader.read(&mut buffer) {
            if n == 0 {
                break;
            }
            output.extend_from_slice(&buffer[..n]);
            if !sent && output.ends_with(b"Type yes to confirm: ") {
                writeln!(writer, "{answer}").unwrap();
                sent = true;
            }
        }
        assert!(sent, "{}", String::from_utf8_lossy(&output));
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            responder.join().unwrap();
            return status.success();
        }
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("terminal confirmation timed out");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn tạo_thay_xem_xuất_và_xóa_phải_giữ_đúng_quyết_định_trên_terminal() {
    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    let confirm = |args: &[&str], input: &str, answer: &str| {
        interactive(home.path(), repo.path(), args, input, answer)
    };
    let run = |args: &[&str]| handoff(home.path(), repo.path(), args, "");
    let export = || {
        let result = run(&["export", "loan"]);
        assert!(result.status.success(), "{:?}", result.stderr);
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()
    };
    let first = sample();
    let next = first.replace("blocked", "done");
    assert!(!confirm(&["save"], &first, "no"));
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
    assert!(confirm(&["save"], &first, "yes"));
    assert!(String::from_utf8_lossy(&run(&["list"]).stdout).contains("blocked"));
    assert!(!confirm(&["save"], &next, "no"));
    assert_eq!(export().to_string(), first);
    assert!(confirm(&["save"], &next, "yes"));
    assert!(
        String::from_utf8_lossy(&run(&["show", "loan"]).stdout).contains("check the failed test")
    );
    assert!(!confirm(&["delete", "loan"], "", "no"));
    assert!(!run(&["delete", "loan"]).status.success());
    assert_eq!(export().to_string(), next);
    assert!(confirm(&["delete", "loan"], "", "yes"));
    assert!(!run(&["show", "loan"]).status.success());
}

#[test]
fn chặn_diff_thụt_dòng_và_diff_gộp() {
    for patch in [
        "  diff --git a/file b/file\n+code",
        "diff --cc loan\n@@@ -2,2 -2,3 +2,4 @@@",
        "  @@ -1 +1 @@",
        "--- a/loan\n+++ b/loan\n+code",
    ] {
        let data = sample().replace("check the failed test", &patch.replace('\n', "\\n"));
        assert!(
            flow_local::handoff::Handoff::read(data.as_bytes()).is_err(),
            "{patch}"
        );
    }
}

#[test]
fn chặn_token_trước_khi_lưu_và_không_in_giá_trị() {
    for prefix in ["glpat-", "ghu_", "npm_", "xoxs-", "AIza", "rk_live_"] {
        let token = format!("{prefix}{}", "X".repeat(40));
        let data = sample().replace("check the failed test", &token);
        let error = flow_local::handoff::Handoff::read(data.as_bytes())
            .err()
            .unwrap();
        assert!(!format!("{error:#}").contains(&token));
    }
}

#[test]
fn xuất_không_thành_công_khi_ống_dẫn_đã_đóng() {
    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    assert!(interactive(
        home.path(),
        repo.path(),
        &["save"],
        &sample(),
        "yes"
    ));
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let result = Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .env("HOME", home.path())
        .args(["handoff", "export", "loan", "--repo"])
        .arg(repo.path())
        .stdout(writer)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(!result.stderr.is_empty());
}

#[test]
fn dấu_bom_không_được_coi_là_nội_dung() {
    let input = sample().replace("check the failed test", "\u{feff}");
    assert!(flow_local::handoff::Handoff::read(input.as_bytes()).is_err());
}

#[test]
fn hai_repo_trùng_mã_task_giữ_riêng_bằng_chứng_khi_cây_đã_mất() {
    let home = tempdir().unwrap();
    let first = tempdir().unwrap();
    let second = tempdir().unwrap();
    let parent = tempdir().unwrap();
    let tree = parent.path().join("loan");
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(first.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["commit", "--allow-empty", "-qm", "base"]);
    let base = git(&["rev-parse", "HEAD"]);
    git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "feat/loan",
        tree.to_str().unwrap(),
    ]);
    fs::write(tree.join("loan.rs"), "uncommitted local contents").unwrap();
    let mut record: serde_json::Value = serde_json::from_str(&sample()).unwrap();
    record["source"]["commit"] = json!(base);
    record["verification"] = json!([{
        "check":"unit", "result":"passed", "reference":"worktree:loan"
    }]);
    let original = record.to_string();
    assert!(interactive(
        home.path(),
        first.path(),
        &["save"],
        &original,
        "yes"
    ));
    let export = |repo: &Path| handoff(home.path(), repo, &["export", "loan"], "");
    let absent = export(second.path());
    assert!(!absent.status.success());
    assert!(absent.stdout.is_empty());
    assert!(interactive(
        home.path(),
        second.path(),
        &["save"],
        &sample(),
        "yes"
    ));
    fs::remove_file(tree.join("loan.rs")).unwrap();
    git(&["worktree", "remove", tree.to_str().unwrap()]);
    assert!(!tree.exists());
    assert_eq!(git(&["rev-parse", "feat/loan"]), base);
    assert!(!git(&["ls-tree", "--name-only", &base]).contains("loan.rs"));
    for (repo, expected) in [(first.path(), original), (second.path(), sample())] {
        let result = export(repo);
        assert!(result.status.success());
        let saved: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(saved.to_string(), expected);
    }
}
