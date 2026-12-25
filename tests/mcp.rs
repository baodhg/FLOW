use std::fs;
use std::process::{Command, Stdio};

use tempfile::TempDir;

fn executable(home: &TempDir) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_flow-local"));
    command.env("HOME", home.path());
    command
}

#[test]
fn từ_chối_cấp_quyền_từ_ống_dẫn_và_không_tạo_tệp() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let output = executable(&home)
        .args(["mcp-access", "standard", "--repo"])
        .arg(repo.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("interactive terminal"));
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
}
