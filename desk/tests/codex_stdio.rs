use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

fn exchange(messages: &str, input: &str) -> std::process::Output {
    let folder = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let root = folder
        .path()
        .canonicalize()
        .unwrap_or_else(|e| panic!("{e}"));
    let program = root.join("codex");
    let script = format!(
        r#"#!/bin/sh
set -eu
test "$1" = app-server
read -r init
echo '{{"id":1,"result":{{}}}}'
read -r ready
read -r start
echo '{{"id":2,"result":{{"thread":{{"id":"abc"}},"cwd":"{}"}}}}'
read -r prompt
echo '{{"id":3,"result":{{"turn":{{"id":"t"}}}}}}'
echo '{{"method":"turn/started","params":{{"threadId":"abc","turn":{{"id":"t"}}}}}}'
{}
"#,
        root.display(),
        messages
    );
    fs::write(&program, script).unwrap_or_else(|e| panic!("{e}"));
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_flow-desk"))
        .current_dir(root)
        .arg("--flow-codex-stdio")
        .arg(program)
        .arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    if let Some(mut writer) = child.stdin.take() {
        assert!(writer.write_all(input.as_bytes()).is_ok())
    }
    child.wait_with_output().unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn yêu_cầu_quyền_bị_từ_chối_và_tin_nhắn_không_điều_khiển_terminal() {
    let out = exchange(
        r#"echo '{"id":42,"method":"item/commandExecution/requestApproval","params":{}}'
read -r response
case "$response" in *error*) ;; *) exit 1;; esac
printf '%s\n' '{"method":"item/completed","params":{"threadId":"abc","turnId":"t","item":{"type":"agentMessage","text":"hello\u001b[2J"}}}'
echo '{"method":"turn/completed","params":{"threadId":"abc","turn":{"id":"t","status":"completed"}}}'
read -r end"#,
        "hello\n:quit\n",
    );
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("hello"));
    assert!(!text.contains('\u{1b}'));
}

#[test]
fn bỏ_lượt_sai_hội_thoại() {
    let out = exchange(
        r#"echo '{"method":"turn/completed","params":{"threadId":"other","turn":{"id":"t","status":"completed"}}}'"#,
        "hello\n",
    );
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unexpected Codex thread"));
}

#[test]
fn ngắt_giữa_lượt_không_báo_thành_công() {
    let out = exchange("exit 0", "hello\n");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("disconnected"));
}

#[test]
fn mốc_giữ_nguyên_byte_và_từ_chối_tệp_bị_che_hoặc_liên_kết() {
    use flow_local::workspace::read_snapshot;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("sample.txt"), "abc\r\ndef").unwrap();
    assert_eq!(read_snapshot(root, "sample.txt").unwrap(), "abc\r\ndef");
    std::os::unix::fs::symlink(root.join("sample.txt"), root.join("linked.txt")).unwrap();
    assert!(read_snapshot(root, "linked.txt").is_err());
    fs::write(root.join(".env"), "sample").unwrap();
    assert!(read_snapshot(root, ".env").is_err());
    assert!(read_snapshot(root, "../sample.txt").is_err());
}
