use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;

use serde_json::Value;
use tempfile::TempDir;

fn run(repo: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args(args)
        .arg("--repo")
        .arg(repo)
        .output()
        .unwrap()
}

fn json(output: &Output) -> Value {
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text:?}"))
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn repository() -> TempDir {
    let repo = TempDir::new().unwrap();
    for number in 0..7 {
        let text = format!("fn renew_loan_{number}() {{}}\n");
        fs::write(repo.path().join(format!("loan{number}.rs")), text).unwrap();
    }
    fs::write(repo.path().join(".env"), "TOKEN=abcdefghijkl\n").unwrap();
    repo
}

fn respond(status: &'static str, body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    address
}

#[test]
fn lỗi_khi_dùng_json_vẫn_là_json_trên_stdout() {
    let output = run(Path::new("/no/such/repo"), &["search", "loan", "--json"]);
    let reply = json(&output);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(reply["error"]["code"], "workspace_unreadable");
    assert_eq!(reply["meta"]["command"], "search");
    assert_eq!(reply["meta"]["schema_version"], 1);
    assert!(!reply["error"]["causes"].as_array().unwrap().is_empty());
    assert!(reply.get("data").is_none());
}

#[test]
fn find_trả_vị_trí_ký_tự_và_lớp_bọc_chuẩn() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("a.rs"), "let x = needle; needle\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args(["find", "needle", "--root"])
        .arg(root.path())
        .args(["--case", "--json"])
        .output()
        .unwrap();
    let reply = json(&output);
    assert!(output.status.success());
    assert_eq!(reply["meta"]["command"], "find");
    assert_eq!(reply["data"][0]["start_column"], 9);
    assert_eq!(reply["data"][1]["start_column"], 17);
}

#[test]
fn find_báo_số_dòng_bí_mật_là_cận_dưới_khi_matcher_dừng_sớm() {
    let root = TempDir::new().unwrap();
    fs::write(
        root.path().join("a.rs"),
        "needle apiKey = \"abcdefghijklmnopqrst\"\n",
    )
    .unwrap();
    fs::write(root.path().join("b.rs"), "needle needle\n").unwrap();
    fs::write(
        root.path().join("c.rs"),
        "needle apiKey = \"abcdefghijklmnopqrst\"\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args(["find", "needle", "--root"])
        .arg(root.path())
        .args(["--limit", "1", "--json"])
        .output()
        .unwrap();
    let reply = json(&output);
    assert!(output.status.success());
    assert_eq!(reply["meta"]["page"]["total_exact"], false);
    assert_eq!(reply["meta"]["workspace"]["redacted_lines"], 1);
    assert_eq!(reply["meta"]["workspace"]["redacted_lines_exact"], false);
    assert!(reply["warnings"].as_array().unwrap().iter().any(|warning| {
        warning["message"].as_str().is_some_and(|message| {
            message.contains("at least 1 line that looks like a secret was hidden")
        })
    }));
}

#[test]
fn find_hiển_thị_dòng_kết_thúc_của_chỗ_khớp_nhiều_dòng() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("a.rs"), "a\nb\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args(["find", "a\\nb", "--root"])
        .arg(root.path())
        .arg("--regex")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("a.rs:1:1-2:2"));
}

#[test]
fn repos_và_diff_dùng_lớp_bọc_json_và_phân_trang() {
    let parent = TempDir::new().unwrap();
    let repo = parent.path().join("repo");
    fs::create_dir(&repo).unwrap();
    let init = Command::new("git")
        .args(["init", "-b", "main"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(init.status.success());
    for args in [
        ["config", "user.name", "Test"],
        ["config", "user.email", "test@example.invalid"],
    ] {
        let configured = Command::new("git")
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(configured.status.success());
    }
    fs::write(repo.join("source.rs"), "fn source() {}\n").unwrap();
    let committed = Command::new("git")
        .args(["add", "."])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(committed.status.success());
    let committed = Command::new("git")
        .args(["commit", "-m", "initial"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(committed.status.success());
    let first = json(
        &Command::new(env!("CARGO_BIN_EXE_flow-local"))
            .args([
                "repos",
                parent.path().to_str().unwrap(),
                "--json",
                "--limit",
                "1",
            ])
            .output()
            .unwrap(),
    );
    assert_eq!(first["meta"]["command"], "repos");
    assert_eq!(first["meta"]["page"]["returned"], 1);
    let diff = Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args(["diff", repo.to_str().unwrap(), "--json", "--base", "main"])
        .output()
        .unwrap();
    assert_eq!(diff.status.code(), Some(0));
    assert_eq!(json(&diff)["meta"]["command"], "diff");
    assert_eq!(json(&diff)["data"]["base_branch"], "main");
    assert!(json(&diff)["data"]["merge_base"].as_str().is_some());
}

#[test]
fn lỗi_ở_chế_độ_chữ_ra_stderr_kèm_mã_lỗi() {
    let output = run(Path::new("/no/such/repo"), &["search", "loan"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("workspace_unreadable"));
}

#[test]
fn tham_số_sai_cũng_theo_chuẩn_lỗi() {
    let repo = repository();
    for args in [
        vec!["bench", "--json", "--server", "10.0.0.1:80"],
        vec!["search", "", "--json"],
        vec!["search", "loan", "--json", "--limit", "0"],
        vec!["search", "loan", "--json", "--limit", "101"],
        vec!["search", "loan", "--json", "--no-such-flag"],
    ] {
        let output = run(repo.path(), &args);
        let reply = json(&output);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(reply["error"]["code"], "invalid_argument", "{args:?}");
        assert_eq!(reply["meta"]["command"], args[0]);
    }
}

#[test]
fn kết_quả_tìm_kiếm_nói_rõ_phần_bị_bỏ_qua_và_không_lộ_đường_dẫn_máy() {
    let repo = repository();
    let reply = json(&run(repo.path(), &["search", "loan", "--json"]));
    assert_eq!(reply["meta"]["workspace"]["files"], 7);
    assert_eq!(reply["meta"]["workspace"]["skipped"]["secret_path"], 1);
    assert_eq!(reply["warnings"][0]["code"], "files_skipped");
    let meta = reply["meta"].to_string();
    assert!(!meta.contains(repo.path().file_name().unwrap().to_str().unwrap()));
    assert!(!meta.contains("loan"), "{meta}");
}

#[test]
fn lật_hết_các_trang_không_trùng_không_thiếu() {
    let repo = repository();
    let whole = json(&run(
        repo.path(),
        &["search", "loan", "--json", "--limit", "100"],
    ));
    let mut collected = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut args = vec!["search", "loan", "--json", "--limit", "3"];
        if let Some(cursor) = &cursor {
            args.extend(["--cursor", cursor]);
        }
        let reply = json(&run(repo.path(), &args));
        let page = &reply["meta"]["page"];
        let items = reply["data"].as_array().unwrap();
        assert_eq!(page["total"], 7);
        assert_eq!(page["returned"], items.len());
        collected.extend(items.clone());
        assert_eq!(page["has_more"], page["next_cursor"].is_string());
        match page["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => break,
        }
    }
    assert_eq!(collected.len(), 7);
    assert_eq!(&collected, whole["data"].as_array().unwrap());
}

#[test]
fn con_trỏ_cũ_hoặc_sai_bị_từ_chối() {
    let repo = repository();
    let first = json(&run(
        repo.path(),
        &["search", "loan", "--json", "--limit", "3"],
    ));
    let cursor = first["meta"]["page"]["next_cursor"].as_str().unwrap();
    let code = |query: &str, cursor: &str| {
        let output = run(
            repo.path(),
            &["search", query, "--json", "--cursor", cursor],
        );
        assert_eq!(output.status.code(), Some(2));
        json(&output)["error"]["code"].as_str().unwrap().to_owned()
    };
    assert_eq!(code("loan", "nonsense"), "cursor_invalid");
    assert_eq!(code("renew", cursor), "cursor_invalid");
    fs::write(repo.path().join("loan9.rs"), "fn loan() {}\n").unwrap();
    assert_eq!(code("loan", cursor), "cursor_stale");
}

#[test]
fn kết_quả_bị_giới_hạn_theo_tệp_được_cảnh_báo() {
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("loan.rs"), "fn loan() {}\n".repeat(400)).unwrap();
    let reply = json(&run(repo.path(), &["search", "loan", "--json"]));
    assert_eq!(reply["meta"]["page"]["total"], 2);
    assert_eq!(reply["warnings"][0]["code"], "results_capped");
}

#[test]
fn máy_chủ_đang_tải_model_không_bị_báo_là_chưa_chạy() {
    let repo = repository();
    let address = respond("503 Service Unavailable", "{}".to_owned());
    let doctor = json(&run(
        repo.path(),
        &["doctor", "--json", "--server", &address],
    ));
    assert_eq!(doctor["data"]["model_server"]["state"], "loading");
    let bench = run(repo.path(), &["bench", "--json", "--server", &address]);
    assert_eq!(bench.status.code(), Some(4));
    assert_eq!(json(&bench)["error"]["code"], "model_loading");
}

#[test]
fn thân_lỗi_của_máy_chủ_model_không_lọt_ra_ngoài() {
    let repo = repository();
    let address = respond("500 Internal Server Error", "PROMPT-ECHO ".repeat(3000));
    let args = ["bench", "--json", "-vv", "--server", &address];
    let output = run(repo.path(), &args);
    assert_eq!(json(&output)["error"]["code"], "model_failed");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("PROMPT-ECHO"));
    assert!(!stderr(&output).contains("PROMPT-ECHO"));
}

#[test]
fn lý_do_ngắn_của_máy_chủ_model_được_giữ_và_che_bí_mật() {
    let repo = repository();
    let body = r#"{"error":{"type":"x","message":"bad grammar"}}"#;
    let address = respond("400 Bad Request", body.to_owned());
    let reply = json(&run(
        repo.path(),
        &["bench", "--json", "--server", &address],
    ));
    assert_eq!(reply["error"]["causes"][0], "bad grammar");
    let body = r#"{"error":{"type":"x","message":"token ghp_abcdefghijklmnopqrstuvwx"}}"#;
    let address = respond("400 Bad Request", body.to_owned());
    let output = run(repo.path(), &["bench", "--json", "--server", &address]);
    assert!(!String::from_utf8_lossy(&output.stdout).contains("ghp_"));
}

#[test]
fn log_nối_được_với_kết_quả_và_không_chứa_câu_tìm_hay_mã() {
    let repo = repository();
    let quiet = run(repo.path(), &["search", "renew", "--json"]);
    assert_eq!(stderr(&quiet), "");
    let output = run(repo.path(), &["search", "renew", "--json", "-vv"]);
    let log = stderr(&output);
    let reply = json(&output);
    assert!(log.contains(reply["meta"]["request_id"].as_str().unwrap()));
    assert!(!log.contains("renew"), "{log}");
}

#[test]
fn harness_được_chỉ_định_mà_không_có_thì_cảnh_báo() {
    let repo = repository();
    let args = ["context", "loan", "--json", "--harness", "/no/such/flow"];
    let reply = json(&run(repo.path(), &args));
    let codes: Vec<&str> = reply["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"harness_failed"), "{codes:?}");
}

#[test]
fn bên_đọc_đóng_ống_sớm_thì_không_hoảng_loạn() {
    let repo = repository();
    let mut child = Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args(["search", "loan", "--json", "--repo"])
        .arg(repo.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn ngân_sách_mặc_định_theo_số_đo_của_model_đã_chọn() {
    let repo = repository();
    let reply = json(&run(repo.path(), &["context", "loan", "--json"]));
    assert_eq!(reply["data"]["context"]["budget_tokens"], 8000);
}
