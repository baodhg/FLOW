#![cfg(unix)]

#[path = "support/program.rs"]
mod program;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use flow_local::process::{Written, run, run_git_as_user};
use program::install_program;

struct FakeGit {
    home: tempfile::TempDir,
    path: String,
}

impl FakeGit {
    fn new(script: &str) -> Self {
        let home = tempfile::tempdir().unwrap();
        install_program(&home.path().join("git"), &format!("#!/bin/sh\n{script}\n"));
        let path = format!("{}:/usr/bin:/bin", home.path().display());
        Self { home, path }
    }

    fn run(&self, limit: Duration) -> (anyhow::Result<Written>, Duration) {
        let started = Instant::now();
        let environment = [("PATH", self.path.as_str())];
        let done = run_git_as_user(&["status"], self.home.path(), limit, &[], &environment);
        (done, started.elapsed())
    }

    fn file(&self, name: &str) -> PathBuf {
        self.home.path().join(name)
    }
}

fn is_running(pid: &Path) -> bool {
    let pid = fs::read_to_string(pid).unwrap();
    run(
        Path::new("/bin/kill"),
        &["-0", pid.trim()],
        Path::new("/"),
        Duration::from_secs(5),
    )
    .unwrap()
    .success
}

fn disappears(pid: &Path) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    while is_running(pid) {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(20));
    }
    true
}

#[test]
fn dừng_chương_trình_treo_đúng_hạn() {
    let started = Instant::now();
    let limit = Duration::from_millis(200);
    let error = run(Path::new("/bin/sleep"), &["5"], Path::new("/"), limit).unwrap_err();
    assert!(error.to_string().contains("did not finish"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn hook_để_lại_tiến_trình_nền_thì_vẫn_trả_kết_quả_và_không_giết_nó() {
    for held in ["sleep 8 &", "sleep 8 >/dev/null &"] {
        let git = FakeGit::new(&format!("{held}\necho $! > background\necho saved\nexit 0"));
        let (done, took) = git.run(Duration::from_secs(30));
        let done = done.unwrap();
        assert!(done.success);
        assert_eq!(done.stdout, b"saved\n");
        assert!(took < Duration::from_secs(4), "{held} took {took:?}");
        assert!(is_running(&git.file("background")), "{held}");
    }
}

#[test]
fn tiến_trình_nền_ghi_mãi_ra_đầu_ra_thì_dừng_ở_hạn_và_nói_rõ() {
    let git = FakeGit::new("for n in $(seq 200); do echo more; sleep 0.05; done &\nexit 0");
    let (done, took) = git.run(Duration::from_secs(2));
    let error = done.map(|done| done.success).unwrap_err().to_string();
    assert!(error.contains("kept writing"), "{error}");
    assert!(took < Duration::from_secs(5), "{took:?}");
}

#[test]
fn ghi_quá_trần_thì_dừng_và_báo_lỗi_thay_vì_cắt_lặng_lẽ() {
    let git = FakeGit::new("echo $$ > main\nexec head -c 90000000 /dev/zero");
    let (done, took) = git.run(Duration::from_secs(30));
    let error = done.map(|done| done.success).unwrap_err().to_string();
    assert!(error.contains("more than 64 MiB"), "{error}");
    assert!(took < Duration::from_secs(20), "{took:?}");
    assert!(!is_running(&git.file("main")));

    let flooded = run(
        Path::new("/usr/bin/head"),
        &["-c", "90000000", "/dev/zero"],
        Path::new("/"),
        Duration::from_secs(30),
    );
    let error = flooded.map(|done| done.success).unwrap_err().to_string();
    assert!(error.contains("more than 64 MiB"), "{error}");
}

#[test]
fn quá_hạn_thì_chương_trình_kịp_dọn_khoá_rồi_cả_nhóm_bị_dừng() {
    let git = FakeGit::new(
        "touch index.lock\ntrap 'sleep 0.3; rm index.lock; exit 1' TERM\n\
         (trap '' TERM; sleep 8; sleep 8) >/dev/null 2>&1 &\n\
         echo $! > background\nfor n in $(seq 200); do sleep 0.05; done",
    );
    let (done, took) = git.run(Duration::from_millis(1500));
    let error = done.map(|done| done.success).unwrap_err().to_string();
    assert!(error.contains("did not finish"), "{error}");
    assert!(!git.file("index.lock").exists());
    assert!(disappears(&git.file("background")));
    assert!(took < Duration::from_secs(4), "{took:?}");
}

#[test]
fn chương_trình_lờ_tín_hiệu_dừng_thì_bị_ép_dừng() {
    let git =
        FakeGit::new("echo $$ > main\ntrap '' TERM\nfor n in $(seq 200); do sleep 0.05; done");
    let (done, took) = git.run(Duration::from_millis(1500));
    let error = done.map(|done| done.success).unwrap_err().to_string();
    assert!(error.contains("did not finish"), "{error}");
    assert!(!is_running(&git.file("main")));
    assert!(took < Duration::from_secs(5), "{took:?}");
}

#[test]
fn lỗi_dài_giữ_phần_cuối_và_đếm_phần_bỏ() {
    let git = FakeGit::new("head -c 3000000 /dev/zero >&2\nprintf 'the reason' >&2\nexit 1");
    let (done, _) = git.run(Duration::from_secs(30));
    let done = done.unwrap();
    assert!(!done.success);
    assert!(done.stderr.ends_with("the reason"));
    assert_eq!(done.stderr.len() + done.stderr_skipped, 3_000_010);
    assert_eq!(done.stderr.len(), 1024 * 1024);
}

#[test]
fn đầu_vào_lớn_không_ai_đọc_thì_không_treo() {
    let started = Instant::now();
    let git = FakeGit::new("exit 0");
    let environment = [("PATH", git.path.as_str())];
    let input = vec![b'x'; 4 * 1024 * 1024];
    let limit = Duration::from_secs(10);
    let done = run_git_as_user(&["apply"], git.home.path(), limit, &input, &environment);
    assert!(done.unwrap().success);
    assert!(started.elapsed() < Duration::from_secs(3));
}
