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
    fs::write(root.join("sample.txt"), "one\n").unwrap_or_else(|e| panic!("{e}"));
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

#[test]
fn theo_dõi_từ_trước_lượt_và_xem_lại_patch_đúng_tệp() {
    let out = exchange(
        r#"case "$prompt" in *turn/start*) ;; *) exit 2;; esac
notify() {
printf '{"method":"item/%s","params":{"threadId":"abc","turnId":"t","item":{"id":"op","type":"fileChange","status":"%s","changes":[{"kind":{"type":"update"},"path":"%s/sample.txt","diff":"@@ -1 +1 @@\\n-one\\n+two\\n"}]}}}\n' "$1" "$2" "$PWD"
}
notify started inProgress
echo two >sample.txt
notify completed completed
echo '{"method":"turn/completed","params":{"threadId":"abc","turn":{"id":"t","status":"completed"}}}'
read -r end"#,
        ":track sample.txt\nedit\n:diff sample.txt\n:quit\n",
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.status.success()
            && text.contains("Verified current lines: [1]")
            && text.contains("- one\n+ two"),
        "{text}"
    );
}

#[test]
fn một_khối_giao_việc_nhiều_dòng_chỉ_gửi_một_lượt_không_thực_thi_lệnh_cục_bộ() {
    let out = exchange(
        r#"case "$prompt" in *':quit\n:track sample.txt\nhello'*) ;; *) exit 3;; esac
echo '{"method":"turn/completed","params":{"threadId":"abc","turn":{"id":"t","status":"completed"}}}'
read -r end"#,
        "\x1b[200~:quit\n:track sample.txt\nhello\x1b[201~\n:quit\n",
    );
    assert!(out.status.success(), "{out:?}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("Tracking file"));
}

#[test]
fn lỗi_khởi_động_có_mã_thoát_và_không_lộ_dòng_bí_mật() {
    let out = exchange(
        "echo 'API_KEY=bad-secret-sample' >&2; echo 'unknown option' >&2; exit 23",
        "hello\n",
    );
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(!error.contains("bad-secret-sample"));
    assert!(
        error.contains("23") && error.contains("unknown option"),
        "{error}"
    );
}

#[test]
fn đuôi_lỗi_bị_cắt_giữa_dòng_không_lộ_phần_giá_trị() {
    let out = exchange(
        "printf 'API_KEY=%04100dPRIVATE_VALUE\\n' 1 >&2; exit 2",
        "hi\n",
    );
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(!error.contains("PRIVATE_VALUE"));
    assert!(error.contains("truncated"));
}

#[test]
fn pty_thật_nhận_nguyên_khối_dán_dài_và_sửa_dòng() -> Result<(), Box<dyn std::error::Error>> {
    use flow_terminal::{Supervisor, TerminalConfig};
    use std::time::Duration;
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let program = root.join("codex");
    fs::write(
        &program,
        r#"#!/bin/sh
set -eu
read -r init
echo '{"id":1,"result":{}}'
read -r ready
read -r start
printf '{"id":2,"result":{"thread":{"id":"abc"},"cwd":"%s"}}\n' "$PWD"
read -r prompt
case "$prompt" in *BEGIN*END*) ;; *) exit 3;; esac
test "${#prompt}" -gt 2048
echo '{"id":3,"result":{"turn":{"id":"t"}}}'
echo '{"method":"turn/started","params":{"threadId":"abc","turn":{"id":"t"}}}'
echo '{"method":"item/completed","params":{"threadId":"abc","turnId":"t","item":{"type":"agentMessage","text":"received-full-paste"}}}'
echo '{"method":"turn/completed","params":{"threadId":"abc","turn":{"id":"t","status":"completed"}}}'
read -r end"#,
    )?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700))?;
    let supervisor = Supervisor::new(32768);
    let terminal = supervisor.open(TerminalConfig::new(&root).program(
        env!("CARGO_BIN_EXE_flow-desk"),
        &[
            "--flow-codex-stdio".into(),
            program.to_string_lossy().into_owned(),
            "app-server".into(),
        ],
    ))?;
    let wait = Duration::from_secs(5);
    terminal.read_until(b"\x1b[?2004h", wait)?;
    terminal.write_all(b"\x1b[200~fix\x1b[201~")?;
    let ready = b"\x1b]9001;FLOW-PasteReady\x1b\\";
    terminal.read_until(ready, wait)?;
    terminal.write_all(b"\x15")?;
    terminal.write_all(b"\x1b[A\x1b[B\x1b[C\x1b[D\x1b[H\x1b[F\x1b[5~\x1b[6~\r\x1b\r")?;
    terminal.write_all(
        format!(
            "BEGI\x1b[1;5D\x1bOFX\x7fN\x1b[200~{}END\x1b[201~\r",
            "z".repeat(2048)
        )
        .as_bytes(),
    )?;
    let output = terminal.read_until(b"received-full-paste", wait)?;
    assert!(String::from_utf8_lossy(&output).contains("received-full-paste"));
    assert!(!String::from_utf8_lossy(&output).contains("[200~"));
    assert!(!output.windows(ready.len()).any(|window| window == ready));
    terminal.write_all(b":quit\r")?;
    supervisor.close_all()?;
    Ok(())
}

#[test]
fn xác_minh_tạo_xóa_và_chuyển_tệp_cùng_một_lượt() {
    let out = exchange(
        r#"notify() {
printf '{"method":"item/%s","params":{"threadId":"abc","turnId":"t","item":{"id":"op","type":"fileChange","status":"%s","changes":[{"kind":{"type":"update","move_path":"%s/next.txt"},"path":"%s/sample.txt","diff":"@@ -1 +1 @@\\n-one\\n+two\\n\\n\\nMoved to: %s/next.txt"},{"kind":{"type":"add"},"path":"%s/added.txt","diff":"hello\\n"}]}}}\n' "$1" "$2" "$PWD" "$PWD" "$PWD" "$PWD"
}
notify started inProgress
rm sample.txt
echo two >next.txt
echo hello >added.txt
notify completed completed
echo '{"method":"turn/completed","params":{"threadId":"abc","turn":{"id":"t","status":"completed"}}}'
read -r end"#,
        ":track sample.txt\n:track next.txt\n:track added.txt\nedit\n:diff sample.txt\n:diff next.txt\n:diff added.txt\n:quit\n",
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.status.success()
            && text.contains("- one")
            && text.contains("+ two")
            && text.contains("+ hello"),
        "{text}"
    );
}

#[test]
fn tự_lấy_mốc_kể_cả_khi_codex_đã_ghi_xong_và_từ_chối_khi_bản_vá_không_khớp() {
    for (before, refused) in [
        (":", false),
        ("echo two >sample.txt", false),
        ("echo other >sample.txt", true),
    ] {
        let script = r#"notify() {
printf '{"method":"item/%s","params":{"threadId":"abc","turnId":"t","item":{"id":"op","type":"fileChange","status":"%s","changes":[{"kind":{"type":"update"},"path":"%s/sample.txt","diff":"@@ -1 +1 @@\\n-one\\n+two\\n"}]}}}\n' "$1" "$2" "$PWD"
}
BEFORE
notify started inProgress
echo '{"id":42,"method":"item/commandExecution/requestApproval","params":{}}'
read -r denied
case "$denied" in *error*) ;; *) exit 3;; esac
echo two >sample.txt
notify completed completed
echo '{"method":"turn/completed","params":{"threadId":"abc","turn":{"id":"t","status":"completed"}}}'
read -r end"#.replace("BEFORE", before);
        let out = exchange(&script, "edit\n:diff sample.txt\n:quit\n");
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(out.status.success(), "{text}");
        assert_eq!(
            text.contains("Verified current lines: [1]"),
            !refused,
            "{text}"
        );
        assert_eq!(text.contains("- one\n+ two"), !refused, "{text}");
        assert_eq!(text.contains("Tracking stopped"), refused, "{text}");
    }
}

#[test]
fn cầu_nối_chỉ_nhận_nơi_ghi_dòng_sửa_thuộc_đúng_tiến_trình_desk_đã_khai()
-> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::net::UnixListener;
    let folder = tempfile::tempdir()?;
    let root = folder.path().canonicalize()?;
    let program = root.join("codex");
    fs::write(&program, "#!/bin/sh\necho started > started\n")?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700))?;
    let listener = UnixListener::bind(root.join("impact"))?;
    let expected = serde_json::to_vec(&root)?;
    std::thread::spawn(move || {
        let mut open = Vec::new();
        for stream in listener.incoming() {
            let mut stream = stream?;
            let _ = stream.write_all(&(expected.len() as u32).to_be_bytes());
            let _ = stream.write_all(&expected);
            open.push(stream);
        }
        std::io::Result::Ok(())
    });
    for (server, is_accepted) in [
        (Some(std::process::id()), true),
        (Some(1), false),
        (None, false),
    ] {
        let mut bridge = Command::new(env!("CARGO_BIN_EXE_flow-desk"));
        bridge
            .current_dir(&root)
            .env("TMPDIR", &root)
            .env_remove("FLOW_IMPACT_SERVER")
            .args(["--flow-codex-shared".as_ref(), program.as_os_str()])
            .arg("app-server")
            .stdin(Stdio::null());
        if let Some(server) = server {
            bridge.env("FLOW_IMPACT_SERVER", server.to_string());
        }
        let error = String::from_utf8(bridge.output()?.stderr)?;
        assert_eq!(
            !error.contains("unexpected impact peer"),
            is_accepted,
            "{error}"
        );
        assert_eq!(root.join("started").exists(), is_accepted, "{error}");
        let _ = fs::remove_file(root.join("started"));
    }
    Ok(())
}
