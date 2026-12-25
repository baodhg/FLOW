use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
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

fn read_request(stream: &TcpStream) -> Vec<u8> {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    body
}

fn respond(status: &'static str, body: String) -> String {
    respond_with(status, move |_| body.clone())
}

fn respond_with(
    status: &'static str,
    mut reply: impl FnMut(&[u8]) -> String + Send + 'static,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let request = read_request(&stream);
            let body = if let Ok(data) = serde_json::from_slice::<Value>(&request)
                && data.get("add_special").is_some()
            {
                let count = if data["content"] == "too-long" {
                    257
                } else {
                    1
                };
                serde_json::json!({"tokens":vec![1;count]}).to_string()
            } else {
                reply(&request)
            };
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

fn chat(answer: &Value) -> String {
    respond("200 OK", chat_body(answer))
}

fn chat_body(answer: &Value) -> String {
    let body = serde_json::json!({
        "model_path": "/models/tiny.gguf", "build_info": "b1",
        "choices": [{ "finish_reason": "stop", "message": { "content": answer.to_string(),"reasoning_content":"private-thought" } }],
        "timings": { "cache_n": 0, "prompt_n": 9, "prompt_ms": 5.0, "prompt_per_second": 1.0,
            "predicted_n": 3, "predicted_ms": 5.0, "predicted_per_second": 1.0 }
    });
    body.to_string()
}

#[test]
fn schema_bằng_chứng_chỉ_yêu_cầu_nguồn_và_khoảng_dòng() {
    let repo = repository();
    let (send, recv) = std::sync::mpsc::channel();
    let server = respond_with("200 OK", move |body| {
        if !body.is_empty() {
            send.send(serde_json::from_slice::<Value>(body).unwrap())
                .unwrap();
        }
        chat_body(&serde_json::json!({"answered":false,"statements":[],"search":[]}))
    });
    let output = run(
        repo.path(),
        &["ask", "renew loan", "--json", "--server", &server],
    );
    assert_eq!(json(&output)["data"]["status"], "insufficient");
    let request = recv.try_recv().unwrap();
    let schema = &request["response_format"]["json_schema"]["schema"];
    let evidence = &schema["properties"]["statements"]["items"]["properties"]["evidence"]["items"];
    let required = evidence["required"].as_array().unwrap();
    let properties = evidence["properties"].as_object().unwrap();
    assert_eq!(required.len(), 3);
    assert_eq!(properties.len(), 3);
    for field in ["source", "start_line", "end_line"] {
        assert!(required.iter().any(|name| name == field));
        assert!(properties.contains_key(field));
    }
    for field in ["start_line", "end_line"] {
        assert_eq!(properties[field]["type"], "integer");
        assert_eq!(properties[field]["minimum"], 1);
    }
}

#[test]
fn hỏi_đáp_trả_câu_trả_lời_kèm_tệp_và_dòng() {
    let repo = repository();
    let server = chat(
        &serde_json::json!({ "answered": true, "reasons":["supported"],"supported":[true], "statements": [
        { "text": "It renews.", "evidence": [
            { "source": "loan3.rs:1-1", "start_line": 1, "end_line": 1 }] },
        { "text": "It charges a fee.", "evidence": [
            { "source": "loan3.rs:1-1", "start_line": 2, "end_line": 2 }] }
    ] }),
    );
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "renew loan",
            "--json",
            "--limit",
            "7",
            "--server",
            &server,
        ],
    ));
    let citation = &reply["data"]["statements"][0]["citations"][0];
    assert_eq!(reply["data"]["status"], "answered");
    assert_eq!(citation["path"], "loan3.rs");
    assert_eq!(citation["start_line"], 1);
    assert_eq!(citation["end_line"], 1);
    assert_eq!(citation["quote"], "fn renew_loan_3() {}");
    assert_eq!(reply["data"]["model"]["name"], "tiny.gguf");
    let warnings = reply["warnings"].to_string();
    assert!(warnings.contains("statements_unverified"), "{warnings}");
    let output = run(
        repo.path(),
        &["ask", "renew loan", "--limit", "7", "--server", &server],
    );
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(text.contains("loan3.rs:1"), "{text}");
    let (verified, rejected) = text.split_once("Unverified statements").unwrap();
    assert!(!verified.contains("charges a fee"));
    assert!(rejected.contains("[line_out_of_range] It charges a fee."));
}

#[test]
fn lượt_đầu_thiếu_bằng_chứng_thì_tìm_thêm_một_lượt_trên_phần_chưa_xem() {
    let repo = repository();
    let server = chat(&serde_json::json!({
        "answered": false, "statements": [], "search": ["renew", "loan"], "order":[1]
    }));
    let args = [
        "ask",
        "renew loan",
        "--json",
        "--limit",
        "1",
        "--server",
        &server,
    ];
    let data = json(&run(repo.path(), &args))["data"].clone();
    let sources = data["sources"].as_array().unwrap();
    assert_eq!(data["status"], "insufficient");
    assert_eq!(data["searched"], serde_json::json!(["renew", "loan"]));
    assert_eq!(data["timings"].as_array().unwrap().len(), 3);
    assert_eq!(sources.len(), 2);
    assert_ne!(sources[0], sources[1]);
}

#[test]
fn không_có_mã_liên_quan_thì_nói_thiếu_mà_không_cần_hỏi_model() {
    let repo = repository();
    let args = ["ask", "zebra", "--json", "--server", "127.0.0.1:1"];
    let output = run(repo.path(), &args);
    let reply = json(&output);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(reply["data"]["status"], "insufficient");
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
fn hỏi_tiếng_việt_tìm_được_mã_chỉ_có_tên_tiếng_anh() {
    let repo = repository();
    let server = chat(&serde_json::json!({
        "answered": true, "reasons":["supported"],"supported":[true], "search": ["renew", "loan"], "statements": [
            {"text": "Gia hạn.", "evidence": [
                {"source": "loan3.rs:1-1", "start_line": 1, "end_line": 1}
            ]}
        ]
    }));
    let output = run(
        repo.path(),
        &["ask", "Gia hạn khoản vay", "--json", "--server", &server],
    );
    let reply = json(&output);
    let data = &reply["data"];
    assert_eq!(data["status"], "answered", "{reply}");
    assert_eq!(data["searched"], serde_json::json!(["renew", "loan"]));
    assert_eq!(data["timings"].as_array().unwrap().len(), 3);
}

#[test]
fn hỏi_đáp_giữ_bằng_chứng_ngay_trước_mép_đoạn_và_số_dòng_gốc() {
    let repo = tempfile::tempdir().unwrap();
    let text = format!(
        "{}/// Edits are ignored after loading.\n{}fn reload() {{}}\n",
        "x\n".repeat(30),
        "x\n".repeat(11)
    );
    fs::write(repo.path().join("example.rs"), text).unwrap();
    let server = chat(&serde_json::json!({
        "answered": true, "reasons":["supported"],"supported":[true], "statements": [
            {"text": "Edits are ignored.", "evidence": [
                {"source": "example.rs:25-43", "start_line": 31, "end_line": 31}
            ]}
        ]
    }));
    let reply = json(&run(
        repo.path(),
        &["ask", "reload", "--json", "--server", &server],
    ));
    assert_eq!(
        reply["data"]["statements"][0]["citations"][0]["start_line"], 31,
        "{reply}"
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

#[test]
fn từ_khoá_model_vượt_giới_hạn_bị_từ_chối() {
    let repo = repository();
    let server = chat(&serde_json::json!({"search":["loan", "x".repeat(41)]}));
    let output = run(
        repo.path(),
        &["ask", "Gia hạn khoản vay", "--json", "--server", &server],
    );
    assert_eq!(json(&output)["error"]["code"], "model_failed");
}

#[test]
fn không_nới_đoạn_khi_phần_bổ_sung_làm_mất_bằng_chứng_gốc() {
    let repo = tempfile::tempdir().unwrap();
    let text = format!(
        "{}{}{}fn reload() {{}}\n",
        "x\n".repeat(30),
        "y".repeat(4096),
        "\n".repeat(12)
    );
    fs::write(repo.path().join("example.rs"), text).unwrap();
    let server = chat(&serde_json::json!({"answered":false, "statements":[]}));
    let output = run(
        repo.path(),
        &[
            "ask", "reload", "--budget", "150", "--json", "--server", &server,
        ],
    );
    assert_eq!(
        json(&output)["data"]["sources"],
        serde_json::json!(["example.rs:33-43"])
    );
}

#[test]
fn lượt_tìm_thêm_bỏ_qua_đoạn_đã_xem_nhờ_nới_biên() {
    let repo = tempfile::tempdir().unwrap();
    let text = format!("anchor\n{}needle needle needle\n", "x\n".repeat(41));
    fs::write(repo.path().join("a.rs"), text).unwrap();
    fs::write(
        repo.path().join("b.rs"),
        format!("needle {}", "x ".repeat(100)),
    )
    .unwrap();
    let server = chat(&serde_json::json!({"answered":false, "search":["needle"],"statements":[]}));
    let output = run(
        repo.path(),
        &[
            "ask", "anchor", "--limit", "1", "--json", "--server", &server,
        ],
    );
    assert_eq!(
        json(&output)["data"]["sources"],
        serde_json::json!(["a.rs:1-43", "b.rs:1-1"])
    );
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
fn tìm_thêm_không_có_đoạn_mới_vẫn_báo_từ_đã_tìm() {
    let repo = repository();
    let server = chat(&serde_json::json!({"answered":false,"search":["zebra"],"statements":[]}));
    let output = run(repo.path(), &["ask", "loan", "--json", "--server", &server]);
    assert_eq!(
        json(&output)["data"]["searched"],
        serde_json::json!(["zebra"])
    );
}

#[test]
fn đoạn_đã_xem_không_loại_đoạn_kế_bên_chứa_bằng_chứng_mới() {
    let repo = tempfile::tempdir().unwrap();
    let text = format!(
        "anchor needle needle needle\n{}needle\n{}",
        "x\n".repeat(58),
        "x\n".repeat(12)
    );
    fs::write(repo.path().join("adjacent.rs"), text).unwrap();
    let server = chat(&serde_json::json!({"answered":false, "search":["needle"],"statements":[]}));
    let output = run(
        repo.path(),
        &[
            "ask", "anchor", "--limit", "1", "--json", "--server", &server,
        ],
    );
    assert_eq!(
        json(&output)["data"]["sources"],
        serde_json::json!(["adjacent.rs:1-48", "adjacent.rs:25-72"])
    );
}

#[test]
fn log_chẩn_đoán_nêu_lý_do_loại_trích_dẫn_mà_không_lộ_nội_dung() {
    let repo = repository();
    let server = chat(&serde_json::json!({
        "answered":true,"statements":[
            {"text":"private answer", "evidence":[
                {"source":"loan3.rs:1-1","start_line":2,"end_line":2},
                {"source":"private.rs:1-1","start_line":1,"end_line":1}
            ]}
        ]
    }));
    let output = run(
        repo.path(),
        &["ask", "renew loan", "--json", "-vv", "--server", &server],
    );
    let log = stderr(&output);
    assert_eq!(json(&output)["data"]["status"], "insufficient");
    assert!(
        log.contains("line_out_of_range") && log.contains("unknown_source"),
        "{log}"
    );
    assert!(!log.contains("private") && !log.contains("loan"), "{log}");
}

#[test]
fn trích_dẫn_khớp_dòng_nhưng_không_chứng_minh_ý_thì_tách_ra() {
    let repo = repository();
    let server = chat(&serde_json::json!({
        "answered": true,
        "statements": [
            {"text":"It renews.", "evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]},
            {"text":"It charges a fee.", "evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]}
        ],
        "reasons":["matches","unrelated"],"supported":[true,false]
    }));
    let output = run(
        repo.path(),
        &["ask", "renew loan", "--json", "--server", &server],
    );
    let reply = json(&output);
    assert_eq!(reply["data"]["statements"].as_array().unwrap().len(), 1);
    assert_eq!(
        reply["data"]["unverified"],
        serde_json::json!(["It charges a fee."])
    );
    assert_eq!(reply["data"]["timings"].as_array().unwrap().len(), 2);
    assert!(
        reply["warnings"]
            .to_string()
            .contains("statements_unverified")
    );
}

#[test]
fn thiếu_kết_luận_kiểm_chứng_thì_báo_lỗi_model() {
    let repo = repository();
    let server = chat(&serde_json::json!({
        "answered": true,
        "statements": [{"text":"It renews.", "evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]}],
        "reasons":["missing"],"supported":[]
    }));
    let output = run(
        repo.path(),
        &["ask", "renew loan", "--json", "--server", &server],
    );
    assert_eq!(json(&output)["error"]["code"], "model_failed");
}

#[test]
fn xếp_hạng_ngữ_nghĩa_đưa_đoạn_sau_lên_trước_khi_giới_hạn() {
    let repo = repository();
    let server = chat(&serde_json::json!({
        "answered":false,"statements":[],"order":[4]
    }));
    let output = run(
        repo.path(),
        &[
            "ask",
            "renew loan",
            "--limit",
            "1",
            "--json",
            "--server",
            &server,
        ],
    );
    let reply = json(&output);
    assert_eq!(
        reply["data"]["sources"],
        serde_json::json!(["loan3.rs:1-1", "loan0.rs:1-1"])
    );
    assert_eq!(reply["data"]["timings"].as_array().unwrap().len(), 3);
}

#[test]
fn không_cho_model_chọn_ngoài_danh_sách_ứng_viên() {
    let repo = repository();
    let server = chat(&serde_json::json!({"answered":false,"statements":[],"order":[8]}));
    let output = run(
        repo.path(),
        &[
            "ask",
            "renew loan",
            "--limit",
            "1",
            "--json",
            "--server",
            &server,
        ],
    );
    assert_eq!(json(&output)["error"]["code"], "model_failed");
}

#[test]
fn truy_vấn_ngữ_nghĩa_tìm_được_nguồn_không_trùng_từ_gốc() {
    let repo = repository();
    for i in 0..20 {
        fs::write(repo.path().join(format!("item{i}.rs")), "fn other() {}").unwrap();
    }
    let server = chat(&serde_json::json!({"answered":true,"statements":[
        {"text":"Extend repayment.", "evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]}
    ], "search":["renew","loan"],"reasons":["supported"],"supported":[true]}));
    let output = run(
        repo.path(),
        &["ask", "extend repayment", "--json", "--server", &server],
    );
    assert_eq!(json(&output)["data"]["status"], "answered");
}

#[test]
fn từ_chối_bảng_xếp_hạng_không_phải_đối_tượng() {
    let repo = repository();
    let server = chat(&serde_json::json!([[1]]));
    let output = run(
        repo.path(),
        &[
            "ask",
            "renew loan",
            "--limit",
            "1",
            "--json",
            "--server",
            &server,
        ],
    );
    assert_eq!(json(&output)["error"]["message"], "invalid excerpt ranking");
}

#[test]
fn lỗi_sai_kiểu_không_để_lộ_nội_dung_model() {
    let repo = repository();
    for (limit, answer) in [
        ("1", serde_json::json!({"order":["private passage"]})),
        (
            "7",
            serde_json::json!({"answered":true,"reasons":["private reason"],"supported":["private passage"], "statements":[
                {"text":"It renews.", "evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]}
            ]}),
        ),
        (
            "7",
            serde_json::json!({"answered":"private passage","statements":[]}),
        ),
    ] {
        let server = chat(&answer);
        let output = run(
            repo.path(),
            &[
                "ask",
                "renew loan",
                "--limit",
                limit,
                "--json",
                "--server",
                &server,
            ],
        );
        let reply = json(&output);
        assert_eq!(reply["error"]["code"], "model_failed");
        assert!(!reply.to_string().contains("private passage"));
        assert!(!stderr(&output).contains("private passage"));
    }
}

#[test]
fn ưu_tiên_đoạn_có_trong_cả_hai_danh_sách_khi_model_không_chọn() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(repo.path().join("a.rs"), "hạn hạn hạn hạn").unwrap();
    fs::write(repo.path().join("b.rs"), "extend extend extend extend").unwrap();
    fs::write(repo.path().join("c.rs"), "hạn extend").unwrap();
    let server = chat(
        &serde_json::json!({"search":["extend"],"order":[],"answered":true,"reasons":["supported"],"supported":[true],"statements":[]}),
    );
    let output = run(
        repo.path(),
        &["ask", "hạn", "--limit", "1", "--server", &server, "--json"],
    );
    let reply = json(&output);
    assert_eq!(reply["data"]["sources"][0], "c.rs:1-1");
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
fn lượt_đối_chiếu_chỉ_nhận_ý_đã_khớp_và_dòng_thật_của_ý_đó() {
    let repo = repository();
    let (send, recv) = std::sync::mpsc::channel();
    let mut chats = 0;
    let server = respond_with("200 OK", move |body| {
        if body.is_empty() {
            return chat_body(&Value::Null);
        }
        chats += 1;
        if chats == 1 {
            return chat_body(&serde_json::json!({"answered":true,"statements":[
                {"text":"Renew.", "evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]},
                {"text":"Guess.", "evidence":[{"source":"loan2.rs:1-1","start_line":2,"end_line":2}]}
            ]}));
        }
        send.send(serde_json::from_slice::<Value>(body).unwrap())
            .unwrap();
        chat_body(&serde_json::json!({"reasons":["unsupported"],"supported":[false]}))
    });
    let output = run(
        repo.path(),
        &["ask", "renew loan", "--json", "--server", &server],
    );
    let reply = json(&output);
    assert_eq!(reply["data"]["status"], "insufficient", "{reply}");
    let request = recv.try_recv().unwrap();
    let payload: Value =
        serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        payload,
        serde_json::json!({"question":"renew loan","statements":[
            {"text":"Renew.","citations":[{"path":"loan3.rs","start_line":1,"end_line":1,"quote":"fn renew_loan_3() {}"}]}
        ]})
    );
}

#[test]
fn hỏi_đúng_tên_hàm_lấy_trọn_thân_và_bỏ_lượt_mở_rộng() {
    let repo = tempfile::tempdir().unwrap();
    let source = format!(
        "export class Catalog {{\n  async listBooks() {{\n{}    return 42;\n  }}\n  findBook() {{\n    return 0;\n  }}\n}}\n",
        "    skip();\n".repeat(47)
    );
    fs::write(repo.path().join("catalog.ts"), source).unwrap();
    let server = chat(
        &serde_json::json!({"answered":true,"search":[],"reasons":["supported"],"supported":[true],"statements":[
            {"text":"42","evidence":[{"source":"catalog.ts:2-51","start_line":50,"end_line":50}]}
        ]}),
    );
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "Hàm listBooks trả gì?",
            "--limit",
            "1",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert_eq!(
        reply["data"]["sources"],
        serde_json::json!(["catalog.ts:2-51"])
    );
    assert_eq!(
        reply["data"]["statements"][0]["citations"][0]["start_line"],
        50
    );
    assert_eq!(reply["data"]["timings"].as_array().unwrap().len(), 2);
    fs::write(
        repo.path().join("catalog.ts"),
        format!(
            "export function listBooks() {{\n{}    return 42;\n}}",
            "    skip();\n".repeat(47)
        ),
    )
    .unwrap();
    let again = chat(&serde_json::json!({"answered":false,"statements":[],"search":[]}));
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "listBooks",
            "--limit",
            "2",
            "--json",
            "--server",
            &again,
        ],
    ));
    assert_eq!(
        reply["data"]["sources"],
        serde_json::json!(["catalog.ts:1-50"])
    );
}

#[test]
fn từ_chối_bằng_chứng_của_hàm_khác_khi_hỏi_đích_danh() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(repo.path().join("catalog.ts"),"class Catalog {\n  listBooks() {\n    return 42;\n  }\n  findBook() {\n    return 0;\n  }\n}").unwrap();
    let server = chat(
        &serde_json::json!({"answered":true,"reasons":["different routine"],"supported":[false],"statements":[
            {"text":"Zero","evidence":[{"source":"catalog.ts:1-8","start_line":6,"end_line":6}]}
        ]}),
    );
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "What does listBooks return?",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert_eq!(reply["data"]["status"], "insufficient");
    assert_eq!(reply["data"]["unverified"][0], "Zero");
    assert_eq!(
        reply["data"]["unverified_reasons"][0][0],
        "unsupported_claim"
    );
}

#[test]
fn chấp_nhận_lời_gọi_hàm_trong_phương_thức_khác() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(repo.path().join("catalog.rs"), "mod catalog {\n    pub fn list_books() {\n        display();\n    }\n    fn refresh() {\n        list_books();\n    }\n}").unwrap();
    let server = chat(
        &serde_json::json!({"answered":true,"reasons":["supported"],"supported":[true],"statements":[
            {"text":"refresh","evidence":[{"source":"catalog.rs:1-8","start_line":6,"end_line":6}]}
        ]}),
    );
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "Which function calls list_books?",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert_eq!(reply["data"]["status"], "answered");
}

#[test]
fn giá_trị_trả_về_của_hàm_con_không_chứng_minh_kết_quả_hàm_ngoài() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(
        repo.path().join("catalog.js"),
        "function outerTask() {\n  function innerTask() {\n    return 0;\n  }\n  return 42;\n}",
    )
    .unwrap();
    let server = chat(
        &serde_json::json!({"answered":true,"reasons":["different routine"],"supported":[false],"statements":[
            {"text":"Zero","evidence":[{"source":"catalog.js:1-6","start_line":3,"end_line":3}]}
        ]}),
    );
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "What does outerTask return?",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert_eq!(reply["data"]["status"], "insufficient");
    assert_eq!(
        reply["data"]["unverified_reasons"][0][0],
        "unsupported_claim"
    );
}

#[test]
fn ưu_tiên_tên_thành_phần_từ_câu_hỏi_tiếng_việt() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(repo.path().join("billing.ts"), "const ORDER_TIMEOUT = 60;").unwrap();
    fs::write(repo.path().join("parcel-tracking.ts"), "const AGE = 15;").unwrap();
    let server = chat(
        &serde_json::json!({"component":"parcel tracking","search":["order timeout"],"order":[1],"answered":false,"statements":[]}),
    );
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "Sau bao lâu hết hạn theo dõi kiện hàng?",
            "--limit",
            "1",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert_eq!(reply["data"]["sources"][0], "parcel-tracking.ts:1-1");
}

#[test]
fn dẫn_nhầm_thành_phần_thì_tìm_lại_dù_bản_nháp_không_đề_nghị_từ_mới() {
    let repo = tempfile::tempdir().unwrap();
    for (file, code) in [
        ("billing.ts", "const ORDER_TIMEOUT = 60;"),
        ("parcel-tracking.ts", "const ORDER_TIMEOUT = enabled;"),
        ("parcel-tracking-worker.ts", "const AGE = 15;"),
    ] {
        fs::write(repo.path().join(file), code).unwrap();
    }
    let mut reads = 0;
    let server = respond_with("200 OK", move |body| {
        if body.is_empty() {
            return chat_body(&Value::Null);
        }
        let request = serde_json::from_slice::<Value>(body).unwrap();
        let prompt = request["messages"][0]["content"].as_str().unwrap();
        if prompt.starts_with("Audit each") {
            return chat_body(
                &serde_json::json!({"reasons":["compare source"],"supported":[reads == 2]}),
            );
        }
        if prompt.starts_with("Rank code") {
            let payload: Value =
                serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
            let order: Vec<_> = payload["candidates"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|item| item["source"] != "parcel-tracking-worker.ts:1-1")
                .map(|item| &item["id"])
                .collect();
            return chat_body(&serde_json::json!({"order":order}));
        }
        if prompt.starts_with("You answer") {
            reads += 1;
            let (source, claim) = if reads == 1 {
                ("billing.ts:1-1", "const ORDER_TIMEOUT = 60;")
            } else {
                ("parcel-tracking-worker.ts:1-1", "const AGE = 15;")
            };
            return chat_body(
                &serde_json::json!({"answered":true,"search":[],"statements":[{"text":claim,"evidence":[{"source":source,"start_line":1,"end_line":1}]}]}),
            );
        }
        chat_body(
            &serde_json::json!({"component":"ParcelTracking","search":["order timeout"],"order":[],"reasons":["supported"],"supported":[true]}),
        )
    });
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "Hạn theo dõi kiện hàng?",
            "--limit",
            "2",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert_eq!(
        reply["data"]["unverified"][0], "const ORDER_TIMEOUT = 60;",
        "{reply}"
    );
    assert_eq!(
        reply["data"]["sources"],
        serde_json::json!([
            "parcel-tracking.ts:1-1",
            "billing.ts:1-1",
            "parcel-tracking-worker.ts:1-1"
        ])
    );
    assert_eq!(reply["data"]["statements"][0]["text"], "const AGE = 15;");
}

#[test]
fn từ_chối_bản_nháp_vượt_năm_ý_dù_model_xác_nhận_tất_cả() {
    let repo = repository();
    let statement = serde_json::json!({"text":"Renew.","evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]});
    let server = chat(
        &serde_json::json!({"answered":true,"statements":vec![statement;6],"supported":vec![true;6]}),
    );
    let reply = json(&run(
        repo.path(),
        &["ask", "renew loan", "--json", "--server", &server],
    ));
    assert_eq!(reply["error"]["code"], "model_failed");
}

#[test]
fn cụm_danh_từ_đầy_đủ_ưu_tiên_hơn_tên_bộ_xử_lý_chung() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(
        repo.path().join("price-processor.ts"),
        "const TIMEOUT = 60;",
    )
    .unwrap();
    fs::write(repo.path().join("book-price-worker.ts"), "const AGE = 15;").unwrap();
    let server = chat(
        &serde_json::json!({"domain":"book price","component":"price processor","search":["timeout"],"order":[1],"answered":false,"statements":[]}),
    );
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "Bộ xử lý giá sách chờ bao lâu?",
            "--limit",
            "1",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert_eq!(reply["data"]["sources"][0], "book-price-worker.ts:1-1");
}

#[test]
fn thiếu_lý_do_hoặc_lý_do_quá_dài_thì_không_nhận_kết_luận() {
    let repo = repository();
    for reasons in [serde_json::json!([]), serde_json::json!(["x".repeat(81)])] {
        let server = chat(
            &serde_json::json!({"answered":true,"statements":[{"text":"Renew.","evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]}],"reasons":reasons,"supported":[true]}),
        );
        let output = run(
            repo.path(),
            &["ask", "renew loan", "--json", "--server", &server],
        );
        assert_eq!(json(&output)["error"]["code"], "model_failed");
    }
}

#[test]
fn nhận_hai_mươi_bốn_dòng_và_chỉ_ghi_độ_dài_khoảng_vượt_mức() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(
        repo.path().join("range.ts"),
        "private_value();\n".repeat(25),
    )
    .unwrap();
    let server = chat(&serde_json::json!({"answered":true,"statements":[
        {"text":"Valid","evidence":[{"source":"range.ts:1-25","start_line":2,"end_line":25}]},
        {"text":"Rejected","evidence":[{"source":"range.ts:1-25","start_line":1,"end_line":25}]}
    ],"supported":[true],"reasons":["valid"]}));
    let output = run(
        repo.path(),
        &["ask", "private_value", "--json", "-vv", "--server", &server],
    );
    let log = stderr(&output);
    assert!(
        log.contains("range_too_long")
            && log.contains("line_count=25")
            && !log.contains("private_value")
    );
    let reply = json(&output);
    assert_eq!(reply["data"]["unverified"], serde_json::json!(["Rejected"]));
    assert_eq!(
        reply["data"]["statements"][0]["citations"][0]["end_line"],
        25
    );
}

#[test]
fn hiện_ý_chưa_kiểm_kèm_lý_do_kể_cả_khi_model_từ_chối() {
    let repo = repository();
    for (answered, code) in [(false, "not_answered"), (true, "line_out_of_range")] {
        let server = chat(
            &serde_json::json!({"answered":answered,"statements":[{"text":"Draft answer.","evidence":[
                {"source":"loan3.rs:1-1","start_line":2,"end_line":2}
            ]}]}),
        );
        let output = run(repo.path(), &["ask", "renew loan", "--server", &server]);
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(
            text.contains("Unverified") && text.contains(code) && text.contains("Draft answer."),
            "{text}"
        );
        assert!(text.contains("does not answer"));
        let reply = json(&run(
            repo.path(),
            &["ask", "renew loan", "--json", "--server", &server],
        ));
        assert_eq!(
            reply["data"]["unverified"],
            serde_json::json!(["Draft answer."])
        );
        assert_eq!(
            reply["data"]["unverified_reasons"],
            serde_json::json!([[code]])
        );
        assert!(
            reply["warnings"]
                .to_string()
                .contains("statements_unverified")
        );
    }
}

#[test]
fn chọn_lại_dòng_thành_công_thì_bỏ_ý_đã_chứng_minh_khỏi_nhóm_chưa_kiểm() {
    let repo = repository();
    let (send, recv) = std::sync::mpsc::channel();
    let mut reads = 0;
    let server = respond_with("200 OK", move |body| {
        if body.is_empty() {
            return chat_body(&Value::Null);
        }
        let request = serde_json::from_slice::<Value>(body).unwrap();
        if request["messages"][0]["content"]
            .as_str()
            .unwrap()
            .starts_with("Audit each")
        {
            return chat_body(&serde_json::json!({"reasons":["valid"],"supported":[true]}));
        }
        reads += 1;
        send.send(request).unwrap();
        let line = if reads == 1 { 2 } else { 1 };
        chat_body(
            &serde_json::json!({"answered":true,"statements":[{"text":"Renew","evidence":[{"source":"loan3.rs:1-1","start_line":line,"end_line":line}]}]}),
        )
    });
    let result = json(&run(
        repo.path(),
        &["ask", "renew loan", "--json", "--server", &server],
    ));
    assert_eq!(result["data"]["status"], "answered");
    assert_eq!(result["data"]["timings"].as_array().unwrap().len(), 3);
    let requests: Vec<_> = recv.try_iter().collect();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0]["messages"][1], requests[1]["messages"][1]);
    assert_eq!(
        requests[1]["chat_template_kwargs"]["enable_thinking"],
        false
    );
    assert_eq!(requests[1]["max_tokens"], 1024);
    assert!(
        requests[1]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("line_out_of_range")
    );
    assert_eq!(result["data"]["unverified"], serde_json::json!([]));
    assert_eq!(result["data"]["unverified_reasons"], serde_json::json!([]));
    assert!(
        !result["warnings"]
            .to_string()
            .contains("statements_unverified")
    );
}

#[test]
fn hết_ý_sau_đối_chiếu_vẫn_tìm_đoạn_mới_một_lần_khi_thiếu_từ_gợi_ý() {
    let repo = repository();
    let server = chat(
        &serde_json::json!({"answered":true,"order":[],"statements":[{"text":"Renew","evidence":[{"source":"loan0.rs:1-1","start_line":1,"end_line":1}]}],"reasons":["no"],"supported":[false]}),
    );
    let result = json(&run(
        repo.path(),
        &[
            "ask",
            "renew loan",
            "--limit",
            "1",
            "--json",
            "--server",
            &server,
        ],
    ));
    let sources = result["data"]["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2);
    assert_ne!(sources[0], sources[1]);
    assert_eq!(
        result["data"]["unverified_reasons"][0][0],
        "unsupported_claim"
    );
}

#[test]
fn tên_thành_phần_dịch_sai_chỉ_là_gợi_ý_khi_đối_chiếu() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(repo.path().join("parcel-config.ts"), "const EXAMPLE = 42;").unwrap();
    fs::write(repo.path().join("parcel.ts"), "const PARCEL_LIMIT = 15;").unwrap();
    let (send, recv) = std::sync::mpsc::channel();
    let server = respond_with("200 OK", move |body| {
        if body.is_empty() {
            return chat_body(&Value::Null);
        }
        let request = serde_json::from_slice::<Value>(body).unwrap();
        if request["messages"][0]["content"]
            .as_str()
            .unwrap()
            .starts_with("Audit each")
        {
            let payload: Value =
                serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
            send.send(payload).unwrap();
        }
        chat_body(
            &serde_json::json!({"component":"parcel config","search":["parcel limit"],"answered":true,"statements":[
            {"text":"15","evidence":[{"source":"parcel.ts:1-1","start_line":1,"end_line":1}]}
        ],"reasons":["constant"],"supported":[true]}),
        )
    });
    let output = run(
        repo.path(),
        &[
            "ask",
            "Giới hạn số kiện hàng?",
            "--json",
            "--server",
            &server,
        ],
    );
    assert_eq!(json(&output)["data"]["status"], "answered");
    let payload = recv.try_recv().unwrap();
    assert_eq!(
        payload["retrieval_hint"]["path_matches"],
        serde_json::json!([false])
    );
    assert_eq!(
        payload["retrieval_hint"]["translated_terms"],
        serde_json::json!(["parcel", "config"])
    );
}

#[test]
fn xếp_hạng_trùng_giữ_lần_đầu() {
    let repo = repository();
    let server = chat(&serde_json::json!({"order":[3,3,2],"answered":false,"statements":[]}));
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "renew loan",
            "--json",
            "--limit",
            "2",
            "--server",
            &server,
        ],
    ));
    assert_eq!(
        reply["data"]["sources"],
        serde_json::json!([
            "loan2.rs:1-1",
            "loan1.rs:1-1",
            "loan0.rs:1-1",
            "loan3.rs:1-1"
        ])
    );
}

#[test]
fn hỏi_báo_khi_bỏ_đoạn_vì_giới_hạn_mỗi_tệp() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(repo.path().join("a.rs"), "needle\n".repeat(210)).unwrap();
    let server = chat(&serde_json::json!({"answered":false,"statements":[]}));
    let reply = json(&run(
        repo.path(),
        &["ask", "needle", "--json", "--server", &server],
    ));
    assert!(reply["warnings"].to_string().contains("results_capped"));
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

#[test]
fn dịch_câu_hỏi_tiếng_việt_không_dấu() {
    let repo = repository();
    let server =
        chat(&serde_json::json!({"search":["renew loan"],"answered":false,"statements":[]}));
    let result = json(&run(
        repo.path(),
        &[
            "ask",
            "Lam sao de gia han sach?",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert!(!result["data"]["sources"].as_array().unwrap().is_empty());
}

#[test]
fn lý_do_rỗng_chỉ_loại_ý_đó() {
    let repo = repository();
    let s = serde_json::json!({"text":"Renew","evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1}]});
    let server = chat(
        &serde_json::json!({"answered":true,"statements":[s,{"text":"Renew loan","evidence":s["evidence"]}],"supported":[true,true],"reasons":["","valid"]}),
    );
    let reply = json(&run(
        repo.path(),
        &["ask", "renew loan", "--json", "--server", &server],
    ));
    assert_eq!(reply["data"]["unverified_reasons"][0][0], "empty_reason");
    assert_eq!(reply["data"]["statements"].as_array().unwrap().len(), 1);
}

fn scripted_answer(mut step: impl FnMut(&str, usize, &Value) -> Value + Send + 'static) -> String {
    let mut reads = 0;
    respond_with("200 OK", move |body| {
        if body.is_empty() {
            return chat_body(&Value::Null);
        }
        let request: Value = serde_json::from_slice(body).unwrap();
        let prompt = request["messages"][0]["content"].as_str().unwrap();
        let kind = if prompt.starts_with("Audit each") {
            "audit"
        } else if prompt.starts_with("Rank") {
            "rank"
        } else if prompt.starts_with("Treat the question") {
            "rewrite"
        } else {
            reads += 1;
            "read"
        };
        chat_body(&step(kind, reads, &request))
    })
}

#[test]
fn quá_ngân_sách_đối_chiếu_chỉ_gác_các_ý_cuối() {
    let repo = tempfile::tempdir().unwrap();
    for f in 0..5 {
        fs::write(
            repo.path().join(format!("big{f}.ts")),
            format!("renewLoan {}\n", "x".repeat(100)).repeat(24),
        )
        .unwrap();
    }
    let server = scripted_answer(|kind, _, request| {
        if kind == "audit" {
            let data: Value =
                serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
            let n = data["statements"].as_array().unwrap().len();
            return serde_json::json!({"reasons":vec!["valid";n],"supported":vec![true;n]});
        }
        let schema = request["response_format"].to_string();
        let evidence: Vec<_> = (0..5)
            .map(|i| format!("big{i}.ts:1-24"))
            .filter(|id| schema.contains(id))
            .take(2)
            .map(|id| serde_json::json!({"source":id,"start_line":1,"end_line":24}))
            .collect();
        let statements: Vec<_> = (0..5)
            .map(|i| serde_json::json!({"text":format!("Fact {i}"),"evidence":evidence}))
            .collect();
        serde_json::json!({"answered":true,"statements":statements})
    });
    let reply = json(&run(
        repo.path(),
        &["ask", "renewLoan", "--json", "--server", &server],
    ));
    assert_eq!(reply["data"]["statements"][0]["text"], "Fact 0", "{reply}");
    assert_eq!(reply["data"]["unverified_reasons"][0][0], "check_budget");
    assert_eq!(
        reply["data"]["statements"].as_array().unwrap().len()
            + reply["data"]["unverified"].as_array().unwrap().len(),
        5
    );
}

#[test]
fn báo_trích_dẫn_bị_loại_khi_còn_nguồn_hợp_lệ() {
    let repo = repository();
    let server = chat(
        &serde_json::json!({"answered":true,"statements":[{"text":"Renew","evidence":[{"source":"loan3.rs:1-1","start_line":1,"end_line":1},{"source":"loan4.rs:1-1","start_line":5,"end_line":9}]}],"supported":[true],"reasons":["valid"]}),
    );
    let reply = json(&run(
        repo.path(),
        &["ask", "renew loan", "--json", "--server", &server],
    ));
    assert_eq!(
        reply["data"]["statements"][0]["citations"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        reply["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "citations_rejected"
                && w["message"].as_str().unwrap().starts_with("1 "))
    );
}

#[test]
fn chọn_lại_hỏng_giữ_nguyên_bản_đầu_và_cảnh_báo() {
    let repo = repository();
    for bad_audit in [true, false] {
        let server = scripted_answer(move |kind, n, _| {
            if kind == "audit" || (n == 2 && !bad_audit) {
                return serde_json::json!({"bad":true});
            }
            let line = if n == 1 { 9 } else { 1 };
            serde_json::json!({"answered":true,"statements":[{"text":format!("Draft {n}"),"evidence":[{"source":"loan3.rs:1-1","start_line":line,"end_line":line}]}]})
        });
        let reply = json(&run(
            repo.path(),
            &["ask", "renew loan", "--json", "--server", &server],
        ));
        assert_eq!(reply["data"]["status"], "insufficient", "{reply}");
        assert_eq!(reply["data"]["unverified"], serde_json::json!(["Draft 1"]));
        assert!(reply["warnings"].to_string().contains("reselection_failed"));
    }
}

#[test]
fn tìm_thêm_khi_hết_ý_dù_không_có_gợi_ý() {
    for answered in [true, false] {
        let repo = repository();
        let server =
            chat(&serde_json::json!({"answered":answered,"order":[],"statements":[],"search":[]}));
        let reply = json(&run(
            repo.path(),
            &[
                "ask",
                "renew loan",
                "--limit",
                "1",
                "--json",
                "--server",
                &server,
            ],
        ));
        let sources = reply["data"]["sources"].as_array().unwrap();
        assert_eq!(sources.len(), 2);
        assert_ne!(sources[0], sources[1]);
    }
}

#[test]
fn khi_hết_ý_sau_chọn_lại_báo_gợi_ý_chưa_dùng_và_dừng() {
    let repo = repository();
    let server = chat(
        &serde_json::json!({"answered":true,"order":[],"statements":[{"text":"Draft","evidence":[{"source":"loan3.rs:1-1","start_line":9,"end_line":9}]}],"search":["loan6"]}),
    );
    let reply = json(&run(
        repo.path(),
        &[
            "ask",
            "renew loan",
            "--limit",
            "1",
            "--json",
            "--server",
            &server,
        ],
    ));
    assert_eq!(reply["data"]["sources"].as_array().unwrap().len(), 1);
    assert_eq!(reply["data"]["searched"], serde_json::json!([]));
    assert!(reply["warnings"].to_string().contains("search_skipped"));
}

#[test]
fn hiện_khoảng_dòng_và_bỏ_qua_dòng_trống_hay_chỉ_có_dấu() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(
        repo.path().join("a.ts"),
        "function test(){\n\n {\n throw error;\n}\n}",
    )
    .unwrap();
    let server = chat(
        &serde_json::json!({"answered":true,"statements":[{"text":"Throws","evidence":[{"source":"a.ts:1-6","start_line":2,"end_line":5}]}],"supported":[true],"reasons":["valid"]}),
    );
    let out = run(repo.path(), &["ask", "throw error", "--server", &server]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("a.ts:2-5  throw error;"), "{text}");
}

#[test]
fn bật_suy_nghĩ_cho_cả_hai_bản_nháp_nhưng_tắt_khi_xếp_hạng_và_đối_chiếu() {
    let repo = repository();
    let (tx, rx) = std::sync::mpsc::channel();
    let server = scripted_answer(move |kind, n, r| {
        tx.send((kind.to_owned(), r.clone())).unwrap();
        match kind {
            "rank" => serde_json::json!({"order":[]}),
            "audit" => serde_json::json!({"reasons":["ok"],"supported":[true]}),
            _ if n == 1 => serde_json::json!({"answered":false,"statements":[],"search":["loan6"]}),
            _ => {
                serde_json::json!({"answered":true,"statements":[{"text":"Renew","evidence":[{"source":"loan6.rs:1-1","start_line":1,"end_line":1}]}]})
            }
        }
    });
    let out = run(
        repo.path(),
        &[
            "ask",
            "renew loan",
            "--limit",
            "1",
            "--server",
            &server,
            "--json",
            "-vv",
        ],
    );
    assert_eq!(json(&out)["data"]["status"], "answered");
    assert!(!stderr(&out).contains("private-thought"));
    assert!(!String::from_utf8_lossy(&out.stdout).contains("private-thought"));
    let calls: Vec<_> = rx.try_iter().collect();
    assert_eq!(
        calls.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
        ["rank", "read", "read", "audit"]
    );
    for (kind, r) in calls {
        assert_eq!(r["chat_template_kwargs"]["enable_thinking"], kind == "read");
        if kind == "read" {
            assert_eq!(r["reasoning_budget_tokens"], 256);
            assert_eq!(r["max_tokens"], 1280);
        }
    }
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
