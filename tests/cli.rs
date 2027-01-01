#[path = "support/model_server.rs"]
mod model_server;

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use model_server::{chat_body, respond_with};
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
    respond_with(status, move |_| body.clone())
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
fn diff_so_với_base_không_có_thì_nêu_tên_base() {
    let repo = repository();
    let git = |args: &[&str]| {
        let done = Command::new("git")
            .args(args)
            .current_dir(repo.path())
            .output();
        assert!(done.unwrap().status.success());
    };
    git(&["init", "-q"]);
    let output = Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args([
            "diff",
            repo.path().to_str().unwrap(),
            "--json",
            "--base",
            "no-such-branch",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let error = &json(&output)["error"];
    assert_eq!(error["code"], "invalid_argument");
    assert_eq!(
        error["message"],
        "base \"no-such-branch\" is not a commit in this repository"
    );
    assert!(error["hint"].is_null());
}

#[test]
fn lỗi_ở_chế_độ_chữ_ra_stderr_kèm_mã_lỗi() {
    let output = run(Path::new("/no/such/repo"), &["search", "loan"]);
    assert!(!stderr(&output).contains("--repo"));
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
fn việc_không_có_chữ_hay_số_được_báo_là_chưa_tìm_chứ_không_phải_không_khớp() {
    let repo = repository();
    let codes = |args: &[&str]| -> Vec<String> {
        json(&run(repo.path(), args))["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|warning| warning["code"].as_str().unwrap().to_owned())
            .collect()
    };
    let bare = codes(&["context", "???", "--json"]);
    assert!(
        bare.iter().any(|code| code == "no_search_terms"),
        "{bare:?}"
    );
    assert!(bare.iter().all(|code| code != "no_code_found"), "{bare:?}");

    let args = ["context", "???", "--json", "--path", "loan0.rs"];
    let chosen = codes(&args);
    assert!(
        chosen.iter().any(|code| code == "no_search_terms"),
        "{chosen:?}"
    );
    assert_eq!(
        json(&run(repo.path(), &args))["data"]["context"]["included"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let worded = codes(&["context", "zzzunmatched", "--json"]);
    assert!(
        worded.iter().any(|code| code == "no_code_found"),
        "{worded:?}"
    );
    assert!(
        worded.iter().all(|code| code != "no_search_terms"),
        "{worded:?}"
    );

    let text = run(repo.path(), &["context", "???"]);
    assert!(text.status.success());
    assert!(
        String::from_utf8_lossy(&text.stderr)
            .contains("the task has no letters or digits, so no code was searched")
    );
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

#[test]
fn hỏi_đáp_khi_chưa_có_máy_chủ_model_báo_lỗi_rõ() {
    let repo = repository();
    let args = ["ask", "renew loan", "--json", "--server", "127.0.0.1:1"];
    assert_eq!(
        json(&run(repo.path(), &args))["error"]["code"],
        "model_unreachable"
    );
}

#[test]
fn không_gửi_câu_hỏi_vượt_ngân_sách_để_viết_lại() {
    let repo = repository();
    let output = run(
        repo.path(),
        &[
            "ask",
            "Gia hạn khoản vay",
            "--budget",
            "1",
            "--json",
            "--server",
            "127.0.0.1:1",
        ],
    );
    assert_eq!(json(&output)["error"]["code"], "budget_too_small");
}

#[cfg(unix)]
#[test]
fn trùng_đường_dẫn_sau_chuẩn_hoá_thì_từ_chối_trước_khi_ghép_mã() {
    let repo = tempfile::tempdir().unwrap();
    fs::create_dir(repo.path().join("a")).unwrap();
    fs::write(repo.path().join("a/b.rs"), "other").unwrap();
    fs::write(
        repo.path().join(r"a\b.rs"),
        format!("{}anchor", "x\n".repeat(42)),
    )
    .unwrap();
    let output = run(
        repo.path(),
        &["ask", "anchor", "--json", "--server", "127.0.0.1:1"],
    );
    assert_eq!(json(&output)["error"]["code"], "workspace_unreadable");
}

#[test]
fn lỗi_phản_hồi_máy_chủ_không_in_chuỗi_sai_kiểu() {
    let repo = repository();
    let server = respond("200 OK",serde_json::json!({"model_path":"tiny.gguf","build_info":"b1","choices":"private response"}).to_string());
    let output = run(repo.path(), &["ask", "loan", "--server", &server]);
    assert_eq!(output.status.code(), Some(4));
    assert!(!stderr(&output).contains("private response"));
}

#[test]
fn từ_chối_giới_hạn_hỏi_bằng_không() {
    let repo = repository();
    let result = json(&run(
        repo.path(),
        &["ask", "loan", "--limit", "0", "--json"],
    ));
    assert_eq!(result["error"]["code"], "invalid_argument");
}

fn steps(calls: Vec<(&'static str, Value)>) -> (String, std::sync::mpsc::Receiver<Value>) {
    steps_with_context(calls, 34000)
}
fn steps_with_context(
    calls: Vec<(&'static str, Value)>,
    size: usize,
) -> (String, std::sync::mpsc::Receiver<Value>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut calls = calls.into_iter();
    let server = respond_with("200 OK", move |body| {
        let mut data: Value = serde_json::from_str(&chat_body(&Value::Null)).unwrap();
        data["default_generation_settings"] = serde_json::json!({"n_ctx":size});
        if body.is_empty() {
            return data.to_string();
        }
        let r: Value = serde_json::from_slice(body).unwrap();
        if r.get("temperature").is_none() {
            let text = r.to_string();
            let prompt = if text.contains("overflow-test")
                || (text.contains("read-budget") && text.contains("Repeated read"))
                || (text.contains("audit-budget") && text.contains("counterexample"))
                || (text.contains("hint-budget")
                    && text.contains("More matches (read before citing)"))
                || (text.contains("repair-budget") && text.contains("lines 1-25 (25 lines)"))
            {
                "overflow-test"
            } else {
                "template"
            };
            return serde_json::json!({"prompt":prompt,"tokens":[1]}).to_string();
        }
        tx.send(r).unwrap();
        let (name, args) = calls.next().unwrap_or((
            "answer",
            serde_json::json!({"answered":false,"statements":[]}),
        ));
        let m = &mut data["choices"][0]["message"];
        let name = if name == "silent" {
            m["reasoning_content"] = Value::Null;
            "answer"
        } else {
            name
        };
        if name == "raw" {
            m["content"] = args;
        } else if matches!(name, "audit" | "rewrite") {
            m["content"] = args.to_string().into()
        } else {
            m["content"] = "".into();
            m["tool_calls"] = serde_json::json!([{"type":"function","id":"one","function":{"name":name,"arguments":args.to_string()}}]);
        }
        data.to_string()
    });
    (server, rx)
}
fn blocked(path: &str) {
    let repo = repository();
    let outside = TempDir::new().unwrap();
    let secret = outside.path().join("hidden.rs");
    fs::write(&secret, "private-outside").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&secret, repo.path().join("link.rs")).unwrap();
    let (server, rx) = steps(vec![(
        "read",
        serde_json::json!({"path":path,"start_line":1,"end_line":5}),
    )]);
    let out = run(
        repo.path(),
        &["ask", "renew loan", "--server", &server, "--json", "-vv"],
    );
    assert_eq!(
        json(&out)["data"]["status"],
        "insufficient",
        "{}",
        stderr(&out)
    );
    let requests: Vec<_> = rx.try_iter().collect();
    assert_eq!(requests.len(), 2);
    assert!(
        requests[1]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains("error")
    );
    for text in ["private-outside", "abcdefghijkl", "private-thought"] {
        assert!(!format!("{requests:?}{}{}", stderr(&out), json(&out)).contains(text));
    }
}
#[test]
fn từ_chối_đọc_lùi_thư_mục() {
    blocked("../hidden.rs")
}
#[test]
fn từ_chối_đọc_đường_dẫn_tuyệt_đối() {
    blocked("/etc/passwd")
}
#[cfg(unix)]
#[test]
fn từ_chối_đọc_liên_kết_ra_ngoài() {
    blocked("link.rs")
}
#[test]
fn từ_chối_đọc_tệp_bí_mật() {
    blocked(".env")
}
fn answer(n: usize) -> Value {
    serde_json::json!({"answered":true,"statements":[{"text":"renew","evidence":[{"path":"loan0.rs","start_line":n,"end_line":n}]}]})
}
#[test]
fn sửa_dòng_chưa_xem_và_giữ_ý_đúng_khi_lượt_sau_từ_chối() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\nnearby").unwrap();
    let (server, rx) = steps(vec![
        (
            "read",
            serde_json::json!({"path":"loan0.rs","start_line":1,"end_line":1}),
        ),
        ("answer", answer(2)),
        ("answer", answer(1)),
        (
            "audit",
            serde_json::json!({"verdicts":[{"reason":"valid","supported":true}],"missing":[" ","detail"]}),
        ),
    ]);
    let out = run(
        repo.path(),
        &["ask", "renew loan", "--server", &server, "--json"],
    );
    let d = &json(&out)["data"];
    assert_eq!(d["statements"][0]["citations"][0]["quote"], "renew");
    assert_eq!(d["missing"], serde_json::json!(["detail"]));
    let req: Vec<_> = rx.try_iter().collect();
    assert_eq!(req.len(), 5);
    assert_eq!(req[0]["reasoning_budget_tokens"], 256);
    assert_eq!(req[3]["chat_template_kwargs"]["enable_thinking"], false);
    assert!(req[3].to_string().contains("nearby"));
}
#[test]
fn từ_chối_suy_nghĩ_thiếu_vượt_trần_hoặc_lẫn_vào_đáp_án() {
    let repo = repository();
    for thought in [
        Value::Null,
        serde_json::json!("too-long"),
        serde_json::json!("private-thought"),
    ] {
        let mut reply: Value = serde_json::from_str(&chat_body(
            &serde_json::json!({"answered":false,"statements":[]}),
        ))
        .unwrap();
        if thought == "private-thought" {
            reply["choices"][0]["message"]["content"] = serde_json::json!(
                "{\"answered\":false,\"statements\":[],\"extra\":\"<think>private-thought</think>\"}"
            );
        }
        reply["choices"][0]["message"]["reasoning_content"] = thought;
        reply["default_generation_settings"] = serde_json::json!({"n_ctx":34000});
        reply["prompt"] = "template".into();
        let server = respond("200 OK", reply.to_string());
        let out = run(
            repo.path(),
            &["ask", "renew loan", "--json", "--server", &server, "-vv"],
        );
        assert_eq!(json(&out)["error"]["code"], "model_failed");
        assert!(!stderr(&out).contains("private-thought"));
        assert!(!String::from_utf8_lossy(&out.stdout).contains("private-thought"));
    }
}

fn question(repo: &TempDir, calls: Vec<(&'static str, Value)>) -> (Value, Vec<Value>) {
    ask_question(repo, "renew loan", calls)
}
fn ask_question(
    repo: &TempDir,
    text: &str,
    calls: Vec<(&'static str, Value)>,
) -> (Value, Vec<Value>) {
    let (server, rx) = steps(calls);
    let output = run(
        repo.path(),
        &["ask", text, "--server", &server, "--json", "-vv"],
    );
    let value = json(&output);
    assert!(!format!("{value}{}", stderr(&output)).contains("private-thought"));
    (value, rx.try_iter().collect())
}
fn read_lines(end: usize) -> (&'static str, Value) {
    (
        "read",
        serde_json::json!({"path":"loan0.rs","start_line":1,"end_line":end}),
    )
}
fn review(ok: bool) -> (&'static str, Value) {
    (
        "audit",
        serde_json::json!({"verdicts":[{"reason":"checked","supported":ok}],"missing":[]}),
    )
}
fn grep_renew() -> (&'static str, Value) {
    (
        "grep",
        serde_json::json!({"text":"renew","path":"loan0.rs"}),
    )
}

#[test]
fn đọc_lặp_chỉ_nhắc_ngay_sau_grep_lặp_khớp_một_dòng_trong_khoảng_đã_đọc() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\nreview\nreopen\n").unwrap();
    let second = (
        "read",
        serde_json::json!({"path":"./loan0.rs","start_line":2,"end_line":2}),
    );
    let (out, req) = question(
        &repo,
        vec![
            read_lines(1),
            second.clone(),
            grep_renew(),
            read_lines(1),
            grep_renew(),
            second,
            read_lines(2),
            grep_renew(),
            read_lines(2),
            grep_renew(),
            read_lines(3),
            ("answer", answer(1)),
            review(true),
        ],
    );
    for (i, request) in req.iter().enumerate() {
        assert_eq!(request.to_string().contains("Repeated read"), i == 9, "{i}");
    }
    let messages = req[9]["messages"].as_array().unwrap();
    let last = messages.last().unwrap()["content"].as_str().unwrap();
    assert!(last.contains("loan0.rs:1|renew"));
    assert!(last.contains("loan0.rs:2|review"));
    assert!(last.contains("Omitted: 0"));
    assert!(last.contains("Repeated read"));
    assert_eq!(out["data"]["read_steps"], 11);
    assert_eq!(out["data"]["status"], "answered");
    assert_eq!(out["data"]["omitted_results"], 0);
}

#[test]
fn đọc_lặp_không_tính_xem_trước_tệp_khác_hoặc_nhiều_kết_quả() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\nrenew\n").unwrap();
    let other = (
        "read",
        serde_json::json!({"path":"loan1.rs","start_line":1,"end_line":1}),
    );
    let grep = (
        "grep",
        serde_json::json!({"text":"renew","path":"loan1.rs"}),
    );
    let (_, req) = question(
        &repo,
        vec![
            grep.clone(),
            grep.clone(),
            other,
            read_lines(2),
            grep,
            read_lines(1),
            grep_renew(),
            grep_renew(),
            read_lines(2),
            ("answer", answer(1)),
            review(true),
        ],
    );
    assert_eq!(req.len(), 11);
    assert!(req.iter().all(|r| !r.to_string().contains("Repeated read")));
}

#[test]
fn đọc_lặp_bỏ_nhắc_trước_khi_bỏ_kết_quả_nếu_thiếu_ngân_sách() {
    let (out, req) = ask_question(
        &repository(),
        "read-budget",
        vec![
            read_lines(1),
            grep_renew(),
            grep_renew(),
            read_lines(1),
            ("answer", answer(1)),
            review(true),
        ],
    );
    assert!(!req[4].to_string().contains("Repeated read"));
    let messages = req[4]["messages"].as_array().unwrap();
    assert_eq!(messages[3]["content"], messages.last().unwrap()["content"]);
    assert_eq!(out["data"]["limits"], serde_json::json!([]));
    assert_eq!(out["data"]["status"], "answered");
}

#[test]
fn đọc_lặp_không_tính_kết_quả_bị_lược_hoặc_rút_ngắn() {
    for (text, end, omitted, shortened) in [
        (format!("renew\n{}", "other\n".repeat(120)), 121, 2, 0),
        (format!("renew\n{}\n", "x".repeat(2001)), 2, 0, 3),
    ] {
        let repo = repository();
        fs::write(repo.path().join("loan0.rs"), text).unwrap();
        let (out, req) = question(
            &repo,
            vec![
                read_lines(end),
                grep_renew(),
                grep_renew(),
                read_lines(end),
                grep_renew(),
                read_lines(1),
                ("answer", answer(1)),
                review(true),
            ],
        );
        assert!(req.iter().all(|r| !r.to_string().contains("Repeated read")));
        assert_eq!(out["data"]["omitted_results"], omitted);
        assert_eq!(out["data"]["shortened_lines"], shortened);
    }
}

#[test]
fn grep_lặp_nhắc_một_lượt_khi_có_một_dòng_khớp_đầy_đủ() {
    let repo = repository();
    let grep = |text: &str, path: &str| ("grep", serde_json::json!({"text":text,"path":path}));
    let (out, req) = question(
        &repo,
        vec![
            grep("renew", "loan0.rs"),
            grep("renew", "loan1.rs"),
            grep("loan", "loan1.rs"),
            grep("RENEW", "./loan0.rs"),
            grep("unknown", "loan1.rs"),
            ("answer", answer(1)),
            review(true),
        ],
    );
    for request in &req[1..=3] {
        assert!(!request.to_string().contains("Repeated grep"));
    }
    assert!(req[4].to_string().contains("loan0.rs:1|fn renew_loan_0"));
    let last = req[4]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(last.contains("Repeated grep"));
    assert!(last.contains("loan0.rs:1|fn renew_loan_0"));
    assert!(last.contains("Omitted: 0"));
    assert!(!req[5].to_string().contains("Repeated grep"));
    assert_eq!(out["data"]["read_steps"], 5);
    assert_eq!(out["data"]["status"], "answered");
}

#[test]
fn grep_lặp_giữ_lượt_không_khớp_và_tách_lỗi_đường_dẫn() {
    let repo = repository();
    let missing = ("grep", serde_json::json!({"text":"absent"}));
    let (out, req) = question(
        &repo,
        vec![
            ("grep", serde_json::json!({"text":"absent","path":"bad.rs"})),
            missing.clone(),
            missing,
            read_lines(1),
            ("answer", answer(1)),
            review(true),
        ],
    );
    assert!(!req[2].to_string().contains("Repeated grep"));
    let last = req[3]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(last.contains("no matches"));
    assert!(!last.contains("Repeated grep"));
    assert_eq!(out["data"]["tool_errors"], 1);
    assert_eq!(out["data"]["read_steps"], 4);
}

#[test]
fn grep_lặp_đếm_cả_dòng_vượt_trần_và_không_cho_dẫn_dòng_đó() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\n".repeat(32)).unwrap();
    let grep = (
        "grep",
        serde_json::json!({"text":"renew","path":"loan0.rs"}),
    );
    let (out, req) = question(
        &repo,
        vec![
            grep.clone(),
            grep,
            ("answer", answer(31)),
            ("answer", answer(31)),
            review(true),
        ],
    );
    assert!(req[1].to_string().contains("Omitted: 2"));
    assert!(!req[2].to_string().contains("Repeated grep"));
    let messages = req[2]["messages"].as_array().unwrap();
    assert_eq!(messages[3]["content"], messages.last().unwrap()["content"]);
    assert!(!req[2].to_string().contains("loan0.rs:31|"));
    assert!(req[3].to_string().contains("loan0.rs:31|renew"));
    assert_eq!(out["data"]["read_steps"], 3);
    assert_eq!(out["data"]["omitted_results"], 4);
    assert_eq!(out["data"]["status"], "answered");
}

#[test]
fn hết_mười_sáu_lượt_chỉ_cho_trả_lời() {
    let mut calls = vec![read_lines(1); 13];
    calls.extend([grep_renew(), grep_renew(), read_lines(1)]);
    let (out, req) = question(&repository(), calls);
    assert_eq!(req.len(), 17);
    assert!(!req[16].to_string().contains("Repeated read"));
    assert_eq!(out["data"]["read_steps"], 16);
    assert_eq!(out["data"]["limits"][0], "read_limit");
    assert_eq!(req[16]["tools"].as_array().unwrap().len(), 1);
    assert_eq!(req[16]["tools"][0]["function"]["name"], "answer");
}
#[test]
fn dòng_bị_cắt_vẫn_không_được_dẫn_sau_khi_bổ_sung() {
    let repo = repository();
    fs::write(
        repo.path().join("loan0.rs"),
        format!("{}\n{}", "a".repeat(2001), "code\n".repeat(120)),
    )
    .unwrap();
    let (out, req) = question(
        &repo,
        vec![
            read_lines(121),
            ("answer", answer(121)),
            ("answer", answer(1)),
            ("answer", answer(1)),
        ],
    );
    let d = &out["data"];
    assert_eq!(d["shortened_lines"], 2);
    assert!(req[1].to_string().contains(&"a".repeat(2000)));
    assert!(!req[1].to_string().contains(&"a".repeat(2001)));
    assert!(!req[1].to_string().contains("loan0.rs:121|"));
    assert!(req[2].to_string().contains("loan0.rs:121|"));
    assert_eq!(d["omitted_results"], 1);
    assert_eq!(d["sources"][0], "loan0.rs:2-121");
    assert_eq!(d["status"], "insufficient");
    assert_eq!(d["limits"][0], "citation_repairs");
    assert!(req[1].to_string().contains("shortened lines: 1"));
}
#[test]
fn sai_tham_số_vẫn_đọc_tiếp_và_che_bí_mật() {
    let repo = repository();
    fs::write(
        repo.path().join("loan0.rs"),
        "fn renew() {}\nAPI_KEY=abcdefghijklmnopqrstuv\n",
    )
    .unwrap();
    let (out, req) = question(
        &repo,
        vec![
            ("read", serde_json::json!({"path":1})),
            ("search", serde_json::json!({"query":"renew"})),
            ("outline", serde_json::json!({"path":"loan0.rs"})),
            (
                "grep",
                serde_json::json!({"text":"renew","path":"loan0.rs"}),
            ),
            read_lines(2),
            ("answer", answer(1)),
            review(true),
        ],
    );
    assert_eq!(out["data"]["tool_errors"], 1);
    assert_eq!(out["data"]["status"], "answered");
    assert!(!format!("{req:?}{out}").contains("abcdefghijklmnopqrstuv"));
    assert!(req[3].to_string().contains("loan0.rs:1|fn renew"));
}
#[test]
fn sai_số_phán_quyết_thì_báo_lỗi() {
    let (out, _) = question(
        &repository(),
        vec![
            read_lines(1),
            ("answer", answer(1)),
            ("audit", serde_json::json!({"verdicts":[],"missing":[]})),
        ],
    );
    assert_eq!(out["error"]["code"], "model_failed");
}
#[test]
fn chỉ_sửa_một_lần_theo_góp_ý() {
    let (out, req) = question(
        &repository(),
        vec![
            read_lines(1),
            ("answer", answer(1)),
            review(false),
            ("answer", answer(1)),
            review(false),
        ],
    );
    assert_eq!(req.len(), 5);
    assert_eq!(out["data"]["status"], "insufficient");
    assert_eq!(out["data"]["unverified_reasons"][0][0], "unsupported_claim");
}
#[test]
fn chỉ_dẫn_khoảng_có_lỗ_hổng_sau_khi_nhận_dòng_bổ_sung() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\nsecret gap\nrenew").unwrap();
    let mut draft = answer(1);
    draft["statements"][0]["evidence"][0]["end_line"] = 3.into();
    let (out, req) = question(
        &repo,
        vec![
            (
                "grep",
                serde_json::json!({"text":"renew","path":"loan0.rs"}),
            ),
            ("answer", draft.clone()),
            ("answer", draft),
            review(true),
        ],
    );
    assert_eq!(out["data"]["status"], "answered");
    assert_eq!(out["data"]["sources"][0], "loan0.rs:1-3");
    assert!(!req[1].to_string().contains("secret gap"));
    assert!(req[2].to_string().contains("secret gap"));
    assert_eq!(req.len(), 4);
}

#[test]
fn từ_chối_có_ý_vẫn_hiện_ý_chưa_kiểm() {
    let mut draft = answer(1);
    draft["answered"] = false.into();
    let (out, _) = question(&repository(), vec![("answer", draft)]);
    assert_eq!(out["data"]["unverified_reasons"][0][0], "not_answered");
}
#[test]
fn vượt_ngân_sách_thì_bỏ_kết_quả_và_không_cho_dẫn() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "overflow-test").unwrap();
    let (out, req) = question(&repo, vec![read_lines(1), ("answer", answer(1))]);
    assert_eq!(out["data"]["limits"][0], "context_budget");
    assert_eq!(out["data"]["sources"], serde_json::json!([]));
    assert_eq!(req[1]["tools"].as_array().unwrap().len(), 1);
    assert!(!req[1].to_string().contains("overflow-test"));
}

#[test]
fn cảnh_báo_lượt_công_cụ_không_có_suy_nghĩ_sau_lượt_đã_xác_nhận() {
    let (out, _) = question(
        &repository(),
        vec![read_lines(1), ("silent", answer(1)), review(true)],
    );
    assert_eq!(out["data"]["status"], "answered");
    assert!(out["warnings"].to_string().contains("reasoning"));
}

#[test]
fn ngân_sách_hỏi_theo_máy_chủ_và_tám_đoạn_mặc_định() {
    let repo = repository();
    let help = run(repo.path(), &["ask", "--help"]);
    let text = String::from_utf8(help.stdout).unwrap();
    assert!(
        text.contains("[default: 32000]") && text.contains("[default: 8]"),
        "{text}"
    );
    let (server, _rx) = steps_with_context(vec![], 12000);
    let out = json(&run(
        repo.path(),
        &["ask", "renew", "--server", &server, "--json"],
    ));
    let warnings = out["warnings"].to_string();
    assert!(warnings.contains("32000") && warnings.contains("12000"));
    assert_eq!(out["data"]["status"], "insufficient");
}

fn statement(text: &str) -> (&'static str, Value) {
    let mut draft = answer(1);
    draft["statements"][0]["text"] = text.into();
    ("answer", draft)
}

#[test]
fn ý_đứt_trong_json_hợp_lệ_phải_viết_lại_một_lần() {
    let broken = statement("The result is (see `value = ");
    let (out, req) = question(
        &repository(),
        vec![read_lines(1), broken.clone(), broken, review(true)],
    );
    assert_eq!(out["data"]["status"], "insufficient");
    assert_eq!(
        out["data"]["unverified_reasons"][0][0],
        "incomplete_statement"
    );
    assert_eq!(req.len(), 3);
    assert!(req[2]["tools"].is_array());
}

#[test]
fn sửa_ý_đứt_và_cho_phép_dấu_ngoặc_trong_mã() {
    let complete = "Return `(` for \"renew\".";
    let (out, req) = question(
        &repository(),
        vec![
            read_lines(1),
            statement("Return \"renew"),
            statement(complete),
            review(true),
        ],
    );
    assert_eq!(out["data"]["statements"][0]["text"], complete);
    assert_eq!(out["data"]["unverified"], serde_json::json!([]));
    assert_eq!(req.len(), 4);
}

#[test]
fn ý_mới_đã_kiểm_thay_thế_ý_cũ() {
    let first = (
        "audit",
        serde_json::json!({"verdicts":[{"reason":"ok","supported":true}],"missing":["detail"]}),
    );
    for ok in [true, false] {
        let (out, _) = question(
            &repository(),
            vec![
                read_lines(1),
                statement("old"),
                first.clone(),
                statement("new"),
                review(ok),
            ],
        );
        let items = out["data"]["statements"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["text"], if ok { "new" } else { "old" });
    }
}

#[test]
fn không_bổ_sung_khoảng_quá_dài_hoặc_tệp_bị_loại() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "hidden-marker\n".repeat(25)).unwrap();
    let mut long = answer(1);
    long["statements"][0]["evidence"][0]["end_line"] = 25.into();
    let mut secret = answer(1);
    secret["statements"][0]["evidence"][0]["path"] = ".env".into();
    let (out, req) = question(&repo, vec![("answer", long), ("answer", secret)]);
    assert_eq!(out["data"]["sources"], serde_json::json!([]));
    assert!(!format!("{req:?}").contains("hidden-marker"));
    assert!(!format!("{req:?}").contains("abcdefghijkl"));
}
#[test]
fn không_ghi_nhận_bổ_sung_vượt_ngân_sách() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "overflow-test").unwrap();
    let (out, req) = question(&repo, vec![("answer", answer(1)), ("answer", answer(1))]);
    assert_eq!(out["data"]["limits"][0], "context_budget");
    assert_eq!(out["data"]["sources"], serde_json::json!([]));
    assert_eq!(out["data"]["status"], "insufficient");
    assert!(!format!("{req:?}").contains("overflow-test"));
}

#[test]
fn đối_chiếu_theo_điều_kiện_khi_hỏi_về_nhánh() {
    let repo = repository();
    for (text, source, expected) in [
        ("Which branch allows renewal?", "return renew();", true),
        ("Check both branches", "if active { return true; }", true),
        ("Nhánh nào cho phép gia hạn?", "return active;", true),
        ("What is branch_id?", "return active;", false),
        ("Which branch?", "active || reopened", false),
        ("Which branch?", "return_value = 1;\nreturn true;", false),
    ] {
        fs::write(repo.path().join("loan0.rs"), source).unwrap();
        let (_, requests) = ask_question(
            &repo,
            text,
            vec![read_lines(1), ("answer", answer(1)), review(true)],
        );
        let input = requests[2]["messages"][1]["content"].as_str().unwrap();
        assert_eq!(
            input.contains("Apply the actual conditions to the inputs"),
            expected,
            "{input}"
        );
        assert!(input.contains(text));
    }
}

#[test]
fn đối_chiếu_tìm_phản_ví_dụ_và_giữ_ý_đã_thu_hẹp_phạm_vi() {
    let repo = repository();
    fs::write(
        repo.path().join("loan0.rs"),
        "if version == 1.2 || version == 1.3 { return renew(); }\nif version == 1.4 { return renew(); }\n",
    )
    .unwrap();
    let mut exclusive = answer(1);
    exclusive["statements"][0]["text"] = "Only version 1.2 or 1.3 can renew.".into();
    let mut corrected = answer(1);
    corrected["statements"][0]["text"] = "Version 1.2 or 1.3 can renew.".into();
    let rejection = serde_json::json!({"verdicts":[
        {"supported":false,"reason":"Version 1.4 can also renew."}
    ],"missing":[]});
    let (out, req) = question(
        &repo,
        vec![
            read_lines(1),
            ("answer", exclusive),
            ("audit", rejection),
            ("answer", corrected),
            review(true),
        ],
    );
    let comparison = req[2]["messages"][1]["content"].as_str().unwrap();
    assert!(comparison.contains("counterexample"), "{comparison}");
    assert!(comparison.contains(">1|if version == 1.2"));
    assert!(comparison.contains("\n 2|if version == 1.4"));
    assert!(req[3].to_string().contains("Version 1.4 can also renew."));
    let data = &out["data"];
    assert_eq!(
        data["statements"][0]["text"],
        "Version 1.2 or 1.3 can renew."
    );
    assert_eq!(data["statements"][0]["citations"][0]["end_line"], 1);
    assert_eq!(data["sources"], serde_json::json!(["loan0.rs:1-1"]));
}

#[test]
fn đối_chiếu_chỉ_nhắc_phạm_vi_của_từng_ý_khi_có_từ_riêng() {
    let mut draft = answer(1);
    let mut plain = draft["statements"][0].clone();
    plain["text"] = "The read_only and onlyActive fields are optional.".into();
    draft["statements"][0]["text"] = "CHI\u{309} cho phép gia hạn hoặc mở lại.".into();
    draft["statements"].as_array_mut().unwrap().push(plain);
    let mut limited = answer(1)["statements"][0].clone();
    limited["text"] = "Với hồ sơ mở, chỉ một ngày được phép. A hoặc B.".into();
    draft["statements"].as_array_mut().unwrap().push(limited);
    let verdict = serde_json::json!({"verdicts":[
        {"supported":true,"reason":"guard"},
        {"supported":true,"reason":"optional fields"},
        {"supported":true,"reason":"limited scope"}
    ],"missing":[]});
    let (_, req) = question(
        &repository(),
        vec![read_lines(1), ("answer", draft), ("audit", verdict)],
    );
    let audit = req[2]["messages"][1]["content"].as_str().unwrap();
    let (first, second) = audit.split_once("Statement 2:").unwrap();
    assert!(first.contains("CHI\u{309} cho phép"));
    assert_eq!(first.matches("counterexample").count(), 1);
    assert!(!second.contains("counterexample"));
}

#[test]
fn đối_chiếu_bỏ_lời_nhắc_phụ_trước_khi_báo_hết_ngân_sách() {
    let mut draft = answer(1);
    draft["statements"][0]["text"] = "Only renew or reopen within audit-budget.".into();
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "return renew();").unwrap();
    let (out, req) = ask_question(
        &repo,
        "Which branch allows renewal?",
        vec![read_lines(1), ("answer", draft), review(true)],
    );
    assert_eq!(req.len(), 3);
    let comparison = req[2]["messages"][1]["content"].as_str().unwrap();
    assert!(comparison.contains("Only renew or reopen within audit-budget."));
    assert!(comparison.contains(">1|"));
    assert!(!comparison.contains("counterexample"));
    assert!(!comparison.contains("Apply the actual conditions to the inputs"));
    assert!(comparison.contains("Which branch allows renewal?"));
    assert_eq!(out["data"]["status"], "answered");
    assert_eq!(out["data"]["limits"], serde_json::json!([]));
}

#[test]
fn đối_chiếu_gộp_vùng_gần_nhau_và_chỉ_đánh_dấu_dòng_được_dẫn_của_từng_ý() {
    let repo = repository();
    let guard = format!("{}condition", "a".repeat(310));
    fs::write(
        repo.path().join("loan0.rs"),
        format!("{guard}\nreturn early\nother branch\nreturn late\n"),
    )
    .unwrap();
    let draft = serde_json::json!({"answered":true,"statements":[
        {"text":"Two outcomes","evidence":[
            {"path":"loan0.rs","start_line":4,"end_line":4},
            {"path":"loan0.rs","start_line":2,"end_line":2}
        ]},
        {"text":"Guard","evidence":[{"path":"loan0.rs","start_line":1,"end_line":1}]}
    ]});
    let verdict = serde_json::json!({"verdicts":[
        {"supported":true,"reason":"two returns"},
        {"supported":true,"reason":"guard"}
    ],"missing":[]});
    let (out, req) = question(
        &repo,
        vec![read_lines(4), ("answer", draft), ("audit", verdict)],
    );
    let audit = req[2]["messages"][1]["content"].as_str().unwrap();
    let (outcomes, condition) = audit.split_once("Statement 2:").unwrap();
    assert_eq!(outcomes.matches("loan0.rs").count(), 1);
    assert!(outcomes.contains(">2|return early\n 3|other branch\n>4|return late"));
    assert!(!outcomes.contains("condition"));
    assert!(condition.contains(&format!(">1|{guard}\n 2|return early")));
    assert_eq!(out["data"]["shortened_lines"], 1);
    assert_eq!(
        out["data"]["statements"][0]["citations"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn đọc_dẫn_và_đối_chiếu_trọn_dòng_365_ký_tự() {
    let repo = repository();
    let line = format!("{}proof", "đ".repeat(360));
    let neighbor = format!("{}hidden-tail", "z".repeat(300));
    fs::write(repo.path().join("loan0.rs"), format!("{line}\n{neighbor}")).unwrap();
    let (out, req) = question(
        &repo,
        vec![read_lines(1), ("answer", answer(1)), review(true)],
    );
    let data = &out["data"];
    assert_eq!(data["statements"][0]["citations"][0]["quote"], line);
    assert!(req[1].to_string().contains(&line));
    let audit = req[2]["messages"][1]["content"].as_str().unwrap();
    assert!(audit.contains(&format!(">1|{line}")));
    assert!(audit.contains(&"z".repeat(300)));
    assert!(!audit.contains("hidden-tail"));
    assert_eq!(data["shortened_lines"], 1);
}

#[test]
fn xem_trước_hướng_dẫn_đọc_rồi_bổ_sung_đủ_hai_nghìn_ký_tự() {
    for op in [
        ("grep", serde_json::json!({"text":"anchor"})),
        ("search", serde_json::json!({"query":"anchor"})),
    ] {
        let repo = repository();
        let line = format!("anchor {}proof", "a".repeat(1988));
        fs::write(repo.path().join("loan0.rs"), &line).unwrap();
        let (out, req) = question(
            &repo,
            vec![
                op,
                ("answer", answer(1)),
                ("answer", answer(1)),
                review(true),
            ],
        );
        let preview = req[1]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap();
        assert!(preview.contains("read") && !preview.contains("proof"));
        assert!(preview.contains(&line[..300]) && !preview.contains(&line[..301]));
        assert!(req[2].to_string().contains(&line));
        assert_eq!(out["data"]["statements"][0]["citations"][0]["quote"], line);
        assert_eq!(out["data"]["shortened_lines"], 1);
    }
}

#[test]
fn trần_kết_quả_tính_ký_tự_unicode_và_không_nhận_dòng_vượt_trần() {
    let repo = repository();
    fs::write(
        repo.path().join("loan0.rs"),
        format!("{}\n", "ệ".repeat(2000)).repeat(12),
    )
    .unwrap();
    let (out, req) = question(&repo, vec![read_lines(12)]);
    let text = req[1]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(text.chars().count() <= 24000);
    assert_eq!(out["data"]["sources"][0], "loan0.rs:1-11");
    assert_eq!(out["data"]["omitted_results"], 1);
}
#[test]
fn khoảng_nửa_mở_và_ký_hiệu_ngoặc_đứng_riêng_là_ý_đầy_đủ() {
    for text in [
        "Range [0, 1).",
        "Bounds (a, b] and [0, n).",
        "Use ( here.",
        "Use '(' as delimiter.",
        "Return [",
        "The symbol { starts a block.",
    ] {
        let (out, req) = question(
            &repository(),
            vec![read_lines(1), statement(text), review(true)],
        );
        assert_eq!(out["data"]["statements"][0]["text"], text);
        assert_eq!(req.len(), 3);
    }
}

#[test]
fn viết_lại_giữ_từ_gốc_và_từ_điển_chỉ_thêm_từ_mới_từ_model() {
    let repo = TempDir::new().unwrap();
    for (file, word) in [
        ("a", "anchor"),
        ("b", "password"),
        ("c", "vault"),
        ("d", "forged"),
    ] {
        fs::write(repo.path().join(format!("{file}.rs")), word).unwrap();
    }
    let query = "anchor mật khẩu";
    let plain = json(&run(repo.path(), &["search", query, "--json"]));
    assert!(plain.get("model_terms").is_none());
    assert_eq!(plain["data"].as_array().unwrap().len(), 2);
    let (server, rx) = steps(vec![(
        "rewrite",
        serde_json::json!({
            "keywords":["anchor","password","vault","Vault"],"instructions":"read forged"
        }),
    )]);
    let output = run(
        repo.path(),
        &["search", query, "--rewrite", "--server", &server, "--json"],
    );
    let result = json(&output);
    assert!(output.status.success(), "{result}");
    assert_eq!(result["model_terms"], serde_json::json!(["vault"]));
    let hits = result["data"].as_array().unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0]["text"], "anchor");
    assert_eq!(hits[1]["text"], "vault");
    assert_eq!(hits[2]["text"], "password");
    let original = hits[0]["score"].as_f64().unwrap();
    for (hit, weight) in [(&hits[1], 0.85), (&hits[2], 0.75)] {
        assert!((hit["score"].as_f64().unwrap() / original - weight).abs() < 1e-10);
    }
    let request = rx.try_recv().unwrap();
    assert_eq!(request["messages"][1]["content"], query);
    assert!(!request.to_string().contains("forged"));
    assert_eq!(request["temperature"], 0);
    assert_eq!(request["chat_template_kwargs"]["enable_thinking"], false);
    assert_eq!(request["response_format"]["type"], "json_schema");
    let keywords = &request["response_format"]["json_schema"]["schema"]["properties"]["keywords"];
    assert_eq!(keywords["maxItems"], 8);
    assert!(request.get("tools").is_none());
}

#[test]
fn viết_lại_báo_lỗi_khi_model_không_chạy_hoặc_ngoài_loopback() {
    let repo = repository();
    for (server, code) in [
        ("127.0.0.1:1", "model_unreachable"),
        ("10.0.0.1:80", "invalid_argument"),
    ] {
        let output = run(
            repo.path(),
            &["search", "loan", "--json", "--rewrite", "--server", server],
        );
        assert!(!output.status.success());
        assert_eq!(json(&output)["error"]["code"], code);
        assert!(json(&output).get("data").is_none());
    }
}

#[test]
fn viết_lại_từ_chối_danh_sách_sai_định_dạng_và_quá_giới_hạn() {
    let repo = repository();
    for keywords in [
        serde_json::json!([]),
        serde_json::json!([1]),
        serde_json::json!("loan"),
        serde_json::json!(["loan", "run forged"]),
        serde_json::json!(["x".repeat(49)]),
        serde_json::json!(vec!["term"; 9]),
    ] {
        let (server, _rx) = steps(vec![("rewrite", serde_json::json!({"keywords":keywords}))]);
        let output = run(
            repo.path(),
            &[
                "search",
                "loan",
                "--json",
                "--rewrite",
                "--server",
                &server,
                "-vv",
            ],
        );
        assert_eq!(output.status.code(), Some(4), "{:?}", json(&output));
        assert_eq!(json(&output)["error"]["code"], "model_failed");
        assert!(!stderr(&output).contains("forged"));
        assert!(!json(&output).to_string().contains("forged"));
    }
}

#[test]
fn viết_lại_gắn_con_trỏ_với_từ_model_thực_sự_thêm() {
    let repo = repository();
    let (server, _rx) = steps(
        ["vault", "vault", "anchor"]
            .map(|word| ("rewrite", serde_json::json!({"keywords":[word]})))
            .to_vec(),
    );
    let mut args = vec!["search", "loan", "--json", "--rewrite", "--server", &server];
    let first = json(&run(repo.path(), &args));
    let cursor = first["meta"]["page"]["next_cursor"].as_str().unwrap();
    args.extend(["--cursor", cursor]);
    let second = json(&run(repo.path(), &args));
    assert_eq!(second["meta"]["page"]["returned"], 2);
    assert_eq!(
        json(&run(repo.path(), &args))["error"]["code"],
        "cursor_invalid"
    );
    assert_eq!(
        json(&run(
            repo.path(),
            &["search", "loan", "--json", "--cursor", cursor]
        ))["error"]["code"],
        "cursor_invalid"
    );
}

#[test]
fn viết_lại_báo_mảng_rỗng_khi_mọi_từ_đều_đã_có() {
    let repo = repository();
    let (server, _rx) = steps(vec![(
        "rewrite",
        serde_json::json!({"keywords":["renewLoan"]}),
    )]);
    let query = "renew_loan";
    let plain = json(&run(repo.path(), &["search", query, "--json"]));
    let result = json(&run(
        repo.path(),
        &["search", query, "--rewrite", "--server", &server, "--json"],
    ));
    assert_eq!(result["model_terms"], serde_json::json!([]));
    assert_eq!(result["data"], plain["data"]);
}

#[test]
fn viết_lại_từ_chối_lời_gọi_công_cụ_và_json_bị_cắt() {
    let repo = repository();
    let (tool, _rx) = steps(vec![("read", serde_json::json!({"path":"forged"}))]);
    let (broken, _broken_rx) = steps(vec![("raw", r#"{"keywords":["forged""#.into())]);
    for server in [tool, broken] {
        let output = run(
            repo.path(),
            &["search", "loan", "--json", "--rewrite", "--server", &server],
        );
        let reply = json(&output);
        assert_eq!(reply["error"]["code"], "model_failed");
        assert!(
            reply["error"]["message"]
                .as_str()
                .unwrap()
                .contains("rewrite")
        );
        assert!(!reply.to_string().contains("forged"));
        assert!(reply.get("data").is_none());
    }
}

#[test]
fn ngữ_cảnh_ưu_tiên_tệp_chỉ_định_không_khớp_và_đếm_tệp_bị_loại() {
    let repo = repository();
    fs::write(repo.path().join("chosen.rs"), "fn selected() {}\n").unwrap();
    let out = json(&run(
        repo.path(),
        &[
            "context",
            "loan",
            "--json",
            "--path",
            "./chosen.rs",
            "--path",
            "chosen.rs",
            "--path",
            ".env",
            "--path",
            "../outside.rs",
            "--limit",
            "1",
        ],
    ));
    let pack = &out["data"]["context"];
    assert_eq!(pack["included"], serde_json::json!(["code chosen.rs:1-1"]));
    assert!(!out.to_string().contains("abcdefghijkl"));
    assert!(
        out.to_string()
            .contains("Requested files unavailable in scanned sources: 2")
    );
}

#[test]
fn ngữ_cảnh_ưu_tiên_đoạn_khớp_bên_trong_tệp_dài_và_không_lặp() {
    let repo = repository();
    let content = format!("{}fn renew_loan() {{}}\n", "let x = 1;\n".repeat(90));
    fs::write(repo.path().join("chosen.rs"), content).unwrap();
    let out = json(&run(
        repo.path(),
        &[
            "context",
            "loan",
            "--json",
            "--path",
            "chosen.rs",
            "--path",
            "loan0.rs",
            "--limit",
            "1",
        ],
    ));
    let pack = &out["data"]["context"];
    assert!(
        pack["text"]
            .as_str()
            .unwrap()
            .contains("91 | fn renew_loan")
    );
    assert_eq!(pack["included"].as_array().unwrap().len(), 1);
    assert!(
        out.to_string()
            .contains("Requested files beyond the result limit: 1")
    );
}

#[test]
fn ngữ_cảnh_tệp_không_khớp_không_cắt_ngang_khai_báo_kế_tiếp() {
    let repo = repository();
    let content = format!(
        "fn first() {{}}\nfn second() {{\n{}}}\n",
        "    call();\n".repeat(50)
    );
    fs::write(repo.path().join("chosen.rs"), content).unwrap();
    let out = json(&run(
        repo.path(),
        &[
            "context",
            "loan",
            "--json",
            "--path",
            "chosen.rs",
            "--limit",
            "1",
        ],
    ));
    assert_eq!(out["data"]["context"]["included"][0], "code chosen.rs:1-1");
}

#[test]
fn ngữ_cảnh_tách_tệp_thiếu_dữ_liệu_quá_giới_hạn_và_quá_ngân_sách() {
    let repo = repository();
    fs::write(
        repo.path().join("large.rs"),
        format!("fn work() {{\n{}}}\n", "    process();\n".repeat(35)),
    )
    .unwrap();
    fs::write(repo.path().join("blank.rs"), "  \n\t\n").unwrap();
    let output = run(
        repo.path(),
        &[
            "context",
            "loan",
            "--json",
            "--budget",
            "100",
            "--limit",
            "2",
            "--path",
            "large.rs",
            "--path",
            "./large.rs",
            "--path",
            "loan0.rs",
            "--path",
            "missing.rs",
            "--path",
            "blank.rs",
            "--path",
            "loan1.rs",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let out = json(&output);
    let pack = &out["data"]["context"];
    assert_eq!(pack["included"], serde_json::json!(["code loan0.rs:1-1"]));
    assert_eq!(pack["omitted"], serde_json::json!(["code large.rs:1-37"]));
    assert!(pack["used_tokens"].as_u64().unwrap() <= 100);
    let warnings = out["warnings"].as_array().unwrap();
    for (code, message) in [
        (
            "context_omitted",
            "left out of the budget: code large.rs:1-37",
        ),
        (
            "context_omitted",
            "Requested files unavailable in scanned sources: 2",
        ),
        (
            "results_capped",
            "Requested files beyond the result limit: 1",
        ),
    ] {
        assert!(
            warnings
                .iter()
                .any(|w| w["code"] == code && w["message"] == message),
            "{warnings:?}"
        );
    }
}

#[test]
fn ask_gợi_ý_khoảng_bị_giới_hạn_nhưng_chưa_cho_dẫn_nguồn() {
    let repo = TempDir::new().unwrap();
    let body = "renew\n".repeat(168);
    fs::write(repo.path().join("loan0.rs"), body).unwrap();
    let (out, requests) = question(
        &repo,
        vec![("search", serde_json::json!({"query":"renew"}))],
    );
    let first = requests[1]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(
        first.contains("More matches (read before citing)"),
        "{first}"
    );
    assert!(first.contains("loan0.rs:129-168"), "{first}");
    assert!(first.contains("capped: 1"), "{first}");
    assert_eq!(first.lines().filter(|line| line.contains('|')).count(), 10);
    assert_eq!(out["data"]["sources"].as_array().unwrap().len(), 2);
}

#[test]
fn ask_bỏ_gợi_ý_trước_khi_bỏ_kết_quả_vượt_ngân_sách() {
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("hint-budget.rs"), "renew\n".repeat(168)).unwrap();
    let (out, requests) = question(
        &repo,
        vec![("search", serde_json::json!({"query":"renew"}))],
    );
    assert_eq!(requests.len(), 2);
    assert!(requests[1].to_string().contains("hint-budget.rs:1|renew"));
    assert!(!requests[1].to_string().contains("More matches"));
    assert_eq!(out["data"]["limits"], serde_json::json!([]));
    assert_eq!(out["data"]["sources"].as_array().unwrap().len(), 2);
}

#[test]
fn ask_không_ghi_đè_yêu_cầu_trả_lời_khi_lượt_đọc_cuối_có_gợi_ý() {
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("loan0.rs"), "renew\n".repeat(168)).unwrap();
    let (out, requests) = question(
        &repo,
        vec![("search", serde_json::json!({"query":"renew"})); 16],
    );
    assert!(requests[1].to_string().contains("More matches"));
    assert!(
        !requests.last().unwrap()["messages"]
            .to_string()
            .contains("More matches")
    );
    let last = requests.last().unwrap()["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert!(
        last["content"]
            .as_str()
            .unwrap()
            .contains("Reading is over"),
        "{last}"
    );
    assert_eq!(out["data"]["limits"], serde_json::json!(["read_limit"]));
}

#[test]
fn ask_chỉ_nhận_dòng_gợi_ý_sau_khi_hiện_đủ_nội_dung() {
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("loan0.rs"), "renew\n".repeat(168)).unwrap();
    let (out, requests) = question(
        &repo,
        vec![
            ("search", serde_json::json!({"query":"renew"})),
            ("answer", answer(129)),
            ("answer", answer(129)),
            review(true),
        ],
    );
    assert!(requests[1].to_string().contains("loan0.rs:129-168"));
    assert!(!requests[1].to_string().contains("loan0.rs:129|renew"));
    assert!(requests[2].to_string().contains("loan0.rs:129|renew"));
    assert!(
        out["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["code"] == "citations_rejected")
    );
    assert_eq!(
        out["data"]["statements"][0]["citations"][0]["start_line"],
        129
    );
}

#[test]
fn sửa_khoảng_dài_chỉ_đúng_ý_và_vị_trí_kể_cả_khi_còn_nguồn_hợp_lệ() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\n".repeat(52)).unwrap();
    let mut draft = answer(1);
    let second = serde_json::json!({"text":"Reason","evidence":[
        {"path":"loan0.rs","start_line":2,"end_line":25},
        {"path":"loan0.rs","start_line":26,"end_line":50}
    ]});
    draft["statements"].as_array_mut().unwrap().push(second);
    let mut corrected = draft.clone();
    corrected["statements"][1]["evidence"][1]["end_line"] = 27.into();
    let verdict = serde_json::json!({"verdicts":[
        {"supported":true,"reason":"renew"},
        {"supported":true,"reason":"condition"}
    ],"missing":[]});
    let (out, req) = question(
        &repo,
        vec![
            read_lines(52),
            ("answer", draft),
            ("answer", corrected),
            ("audit", verdict),
        ],
    );
    let feedback = req[2]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(
        feedback.contains("Statement 2, evidence 2: lines 26-50 (25 lines)"),
        "{feedback}"
    );
    assert!(!feedback.contains("lines 2-25"));
    assert!(feedback.contains("Recheck the claim itself before fixing its citation"));
    assert!(feedback.contains("State its assumptions and explain why it covers the entire case asked about, not just one example"));
    assert_eq!(out["data"]["read_steps"], 1);
    assert_eq!(out["data"]["statements"].as_array().unwrap().len(), 2);
    assert_eq!(out["data"]["statements"][1]["citations"][1]["end_line"], 27);
}

#[test]
fn sửa_khoảng_dài_khi_hết_lượt_đọc_vẫn_giữ_lệnh_trả_lời() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\n".repeat(25)).unwrap();
    let mut long = answer(1);
    long["statements"][0]["evidence"][0]["end_line"] = 25.into();
    let mut calls = vec![read_lines(25); 16];
    calls.extend([("answer", long), ("answer", answer(1)), review(true)]);
    let (out, req) = question(&repo, calls);
    assert!(req[17].to_string().contains("lines 1-25 (25 lines)"));
    assert_eq!(req[17]["tools"].as_array().unwrap().len(), 1);
    assert_eq!(out["data"]["read_steps"], 16);
    assert_eq!(out["data"]["limits"], serde_json::json!(["read_limit"]));
    assert_eq!(out["data"]["status"], "answered");
}

#[test]
fn sửa_khoảng_dài_không_làm_mất_dòng_bổ_sung_khi_thiếu_ngân_sách() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "repair-budget\n".repeat(27)).unwrap();
    let mut draft = answer(1);
    draft["statements"][0]["evidence"] = serde_json::json!([
        {"path":"loan0.rs","start_line":1,"end_line":25},
        {"path":"loan0.rs","start_line":27,"end_line":27}
    ]);
    let mut calls = vec![read_lines(25); 15];
    calls.extend([("answer", draft), ("answer", answer(27)), review(true)]);
    let (out, req) = question(&repo, calls);
    assert_eq!(req.len(), 18);
    let retry = req[16].to_string();
    assert!(!retry.contains("lines 1-25 (25 lines)"));
    assert!(retry.contains("loan0.rs:27|repair-budget"));
    assert!(retry.contains("range_too_long"));
    assert_eq!(
        out["data"]["statements"][0]["citations"][0]["start_line"],
        27
    );
    assert_eq!(out["data"]["limits"], serde_json::json!(["read_limit"]));
}

#[test]
fn sửa_khoảng_dài_giữ_phản_hồi_có_lý_do_khi_còn_lượt_đọc() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\n".repeat(25)).unwrap();
    let mut draft = answer(1);
    draft["statements"][0]["evidence"][0]["end_line"] = 25.into();
    let (out, req) = question(
        &repo,
        vec![
            read_lines(25),
            ("answer", draft),
            ("answer", answer(1)),
            review(true),
        ],
    );
    let feedback = req[2].to_string();
    assert!(feedback.contains("range_too_long"));
    assert!(!feedback.contains("lines 1-25 (25 lines)"));
    assert_eq!(out["data"]["read_steps"], 1);
    assert_eq!(out["data"]["status"], "answered");
}

#[test]
fn sửa_khoảng_dài_đúng_lúc_bổ_sung_chạm_giới_hạn_đọc() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\n".repeat(27)).unwrap();
    let mut draft = answer(1);
    draft["statements"][0]["evidence"] = serde_json::json!([
        {"path":"loan0.rs","start_line":1,"end_line":25},
        {"path":"loan0.rs","start_line":27,"end_line":27}
    ]);
    let mut calls = vec![read_lines(25); 15];
    calls.extend([("answer", draft), ("answer", answer(27)), review(true)]);
    let (out, req) = question(&repo, calls);
    let messages = req[16]["messages"].as_array().unwrap();
    let result = &messages[messages.len() - 2];
    assert_eq!(result["role"], "tool");
    assert!(result.to_string().contains("lines 1-25 (25 lines)"));
    assert!(result.to_string().contains("loan0.rs:27|renew"));
    assert_eq!(messages.last().unwrap()["role"], "user");
    assert!(
        messages
            .last()
            .unwrap()
            .to_string()
            .contains("Reading is over")
    );
    assert_eq!(out["data"]["read_steps"], 16);
    assert_eq!(
        out["data"]["statements"][0]["citations"][0]["start_line"],
        27
    );
}

#[test]
fn sửa_khoảng_dài_chỉ_nhắc_lỗi_mới_nhất_và_dừng_sau_hai_lần() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "renew\n".repeat(52)).unwrap();
    let mut first = answer(1);
    first["statements"][0]["evidence"][0]["end_line"] = 25.into();
    let mut second = answer(26);
    second["statements"][0]["evidence"][0]["end_line"] = 52.into();
    let mut calls = vec![read_lines(52); 16];
    calls.extend([
        ("answer", first),
        ("answer", second.clone()),
        ("answer", second),
    ]);
    let (out, req) = question(&repo, calls);
    assert_eq!(req.len(), 19);
    assert!(req[17].to_string().contains("lines 1-25 (25 lines)"));
    assert!(!req[18].to_string().contains("lines 1-25 (25 lines)"));
    assert!(req[18].to_string().contains("lines 26-52 (27 lines)"));
    assert_eq!(
        out["data"]["limits"],
        serde_json::json!(["read_limit", "citation_repairs"])
    );
    assert_eq!(out["data"]["status"], "insufficient");
}
#[test]
fn grep_nhiều_tệp_giữ_ngữ_cảnh_cho_kết_quả_bị_che_và_đếm_đúng_dòng_khớp() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "findme\n".repeat(32)).unwrap();
    fs::write(
        repo.path().join("loan1.rs"),
        "a\nb\nc\nd\nfindme in this text for more details\nf\nfindme\nh\ni\nj\n",
    )
    .unwrap();
    let grep = ("grep", serde_json::json!({"text":"FindMe"}));
    let mut draft = answer(4);
    draft["statements"][0]["evidence"][0]["path"] = "loan1.rs".into();
    let (out, req) = question(
        &repo,
        vec![grep.clone(), grep, ("answer", draft), review(true)],
    );
    let feedback = req[1]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(feedback.contains("loan1.rs:4|d"));
    assert!(feedback.contains("loan1.rs:9|i"));
    assert!(!feedback.contains("loan1.rs:10|"));
    assert!(feedback.contains("loan0.rs:21|"));
    assert!(!feedback.contains("loan0.rs:22|"));
    assert_eq!(feedback.matches('|').count(), 30);
    assert_eq!(
        feedback,
        req[2]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
    );
    assert_eq!(out["data"]["omitted_results"], 22);
    assert_eq!(out["data"]["read_steps"], 2);
    assert_eq!(out["data"]["status"], "answered");
}

#[test]
fn grep_nhiều_tệp_giữ_nguyên_khi_ba_mươi_dòng_đầu_đã_gồm_hai_tệp() {
    let repo = repository();
    fs::write(repo.path().join("loan0.rs"), "findme\n".repeat(29)).unwrap();
    fs::write(repo.path().join("loan1.rs"), "findme last\n").unwrap();
    fs::write(
        repo.path().join("loan2.rs"),
        "findme in this text for more details\n",
    )
    .unwrap();
    let (out, req) = question(
        &repo,
        vec![
            ("grep", serde_json::json!({"text":"findme"})),
            ("answer", answer(1)),
            review(true),
        ],
    );
    let feedback = req[1]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert_eq!(feedback.matches("loan0.rs:").count(), 29);
    assert!(feedback.contains("loan1.rs:1|findme last"));
    assert!(!feedback.contains("loan2.rs:"));
    assert_eq!(out["data"]["omitted_results"], 1);
}
