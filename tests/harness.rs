#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use flow_local::harness::Harness;
use tempfile::TempDir;

const BRIEF: &str = r#"{"size":{},"rules":[{"id":"a","severity":"critical","type":"rule","title":"t","gist":"g","file":"a.md","reasons":[]}],"memory":[],"gates":[],"contexts":[],"plans":[]}"#;

static SPAWNING: Mutex<()> = Mutex::new(());

fn spawning() -> MutexGuard<'static, ()> {
    SPAWNING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn program(root: &Path, version: &str, reply: &str) -> PathBuf {
    let path = root.join("fake-harness");
    fs::write(root.join("reply"), reply).unwrap();
    fs::write(
        &path,
        format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo '{version}'; else printf '%s\\n' \"$@\" > args; printf '%s' \"$DO_NOT_TRACK:$PATH\" > environment; cat '{}'; fi\n",
            root.join("reply").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn initialise(root: &Path) {
    let directory = root.join(".flow");
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("profile.json"), "{}").unwrap();
}

#[test]
fn chưa_cài_thì_vẫn_chạy_độc_lập() {
    let _spawning = spawning();
    let root = TempDir::new().unwrap();
    let state = Harness::read(Path::new("absent-harness-program"), root.path(), "t", &[]);
    assert_eq!(state, Harness::Missing);
}

#[test]
fn repo_chưa_khởi_tạo_không_bị_hiểu_là_sẵn_sàng() {
    let _spawning = spawning();
    let root = TempDir::new().unwrap();
    let program = program(root.path(), "1.7.1", "not json, exit code 0");
    let state = Harness::read(&program, root.path(), "t", &[]);
    assert!(matches!(state, Harness::NotInitialised { .. }), "{state:?}");
}

#[test]
fn đọc_luật_và_truyền_tệp_cùng_việc() {
    let _spawning = spawning();
    let root = TempDir::new().unwrap();
    initialise(root.path());
    let program = program(root.path(), "1.7.1", BRIEF);
    let state = Harness::read(&program, root.path(), "fix; rm x", &["src/a.rs".to_owned()]);
    let brief = state.brief().unwrap_or_else(|| panic!("{state:?}"));
    assert_eq!(brief.rules[0].id, "a");
    let args = fs::read_to_string(root.path().join("args")).unwrap();
    assert_eq!(args, "brief\n--json\n--task=fix; rm x\n--path\nsrc/a.rs\n");
}

#[test]
fn định_dạng_lạ_và_phiên_bản_lạ_không_bị_coi_là_rỗng() {
    let _spawning = spawning();
    let root = TempDir::new().unwrap();
    initialise(root.path());
    let strange = program(root.path(), "1.7.1", r#"{"rules":[]}"#);
    let state = Harness::read(&strange, root.path(), "t", &[]);
    assert!(matches!(state, Harness::Failed { .. }), "{state:?}");
    let newer = program(root.path(), "2.0.0", BRIEF);
    let state = Harness::read(&newer, root.path(), "t", &[]);
    assert!(matches!(state, Harness::Unsupported { .. }), "{state:?}");
}

#[test]
fn đếm_mỗi_dòng_nhạy_cảm_của_luật_kế_hoạch_và_ghi_nhớ_một_lần() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    initialise(root.path());
    let fake = "x".repeat(20);
    fs::write(
        root.path().join("sample.sh"),
        format!("export DB_PASSWORD={fake}\n"),
    )
    .unwrap();
    let brief = serde_json::json!({
        "rules":[{"id":"r","severity":"critical","title":"safe","gist":format!("first\nAPI_KEY={fake}"),"file":"r.md"}],
        "plans":[{"slug":"plan","next":format!("SECRET={fake}"),"file":"p.md","status":"active"}],
        "memory":[{"name":"memory","description":format!("export DB_PASSWORD={fake}"),"file":"m.md"}]
    });
    let program = program(tools.path(), "1.7.1", &brief.to_string());
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args(["context", "task", "--json", "--repo"])
        .arg(root.path())
        .arg("--harness")
        .arg(program)
        .output()
        .unwrap();
    let reply: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(result.status.success());
    assert_eq!(reply["meta"]["workspace"]["redacted_lines"], 4);
    assert!(!reply.to_string().contains(&fake));
    assert_eq!(
        reply["data"]["context"]["text"]
            .as_str()
            .unwrap()
            .matches("[redacted]")
            .count(),
        3
    );
    assert!(reply["warnings"].to_string().contains("lines_redacted"));
}

#[test]
fn chạy_harness_với_path_được_chọn_và_không_để_nó_gửi_thống_kê() {
    let _spawning = spawning();
    let root = TempDir::new().unwrap();
    initialise(root.path());
    let program = program(root.path(), "1.7.1", BRIEF);
    let state = Harness::read_with(
        &program,
        Some("/usr/bin:/bin:/chosen"),
        root.path(),
        "--help",
        &[],
    );
    assert!(matches!(state, Harness::Ready { .. }), "{state:?}");
    let environment = fs::read_to_string(root.path().join("environment")).unwrap();
    assert_eq!(environment, "1:/usr/bin:/bin:/chosen");
    let args = fs::read_to_string(root.path().join("args")).unwrap();
    assert_eq!(args, "brief\n--json\n--task=--help\n");
}
