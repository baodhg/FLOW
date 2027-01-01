#[path = "../../tests/support/worktree.rs"]
mod contract;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use flow_desk::ask::{AskEvent, AskRequest, AskSessions, HarnessStatus, model_state};
use flow_desk::search_path::SearchPath;
use flow_local::error::ErrorCode;
use flow_local::output::Request;
use serde_json::{Value, json};
use tauri::ipc::Channel;
use tempfile::TempDir;

const LIMIT: Duration = Duration::from_secs(5);

#[cfg(test)]
fn read_request(stream: &TcpStream) -> (String, Value) {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.read_line(&mut first).unwrap();
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    (first, serde_json::from_slice(&body).unwrap_or_default())
}

struct Model {
    address: String,
    hung: Receiver<()>,
    closed: Receiver<()>,
    chats: Arc<Mutex<Vec<Value>>>,
}

#[cfg(test)]
fn hang(mut stream: TcpStream, hung: &Sender<()>, closed: &Sender<()>) {
    hung.send(()).unwrap();
    stream.set_read_timeout(Some(LIMIT)).unwrap();
    if matches!(stream.read(&mut [0; 1]), Ok(0)) {
        let _ = closed.send(());
    }
}

#[cfg(test)]
fn model(replies: Vec<Value>) -> Model {
    model_counting(replies, 1)
}

#[cfg(test)]
fn model_counting(replies: Vec<Value>, prompt_tokens: usize) -> Model {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (hung_in, hung) = channel();
    let (closed_in, closed) = channel();
    let chats = Arc::new(Mutex::new(Vec::new()));
    let received = Arc::clone(&chats);
    thread::spawn(move || {
        let mut replies = replies.into_iter();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let (first, body) = read_request(&stream);
            let reply = if first.contains("/props") {
                json!({"model_path":"/models/tiny.gguf","build_info":"b1","default_generation_settings":{"n_ctx":34000}})
            } else if first.contains("/apply-template") {
                json!({"prompt":"template"})
            } else if first.contains("/tokenize") {
                let count = if body["content"] == "template" { prompt_tokens } else { 1 };
                json!({"tokens":vec![1; count]})
            } else {
                assert!(body.get("messages").is_some());
                received.lock().unwrap().push(body);
                let Some(message) = replies.next() else {
                    hang(stream, &hung_in, &closed_in);
                    continue;
                };
                json!({"choices":[{"finish_reason":"stop","message":message}],"timings":{"cache_n":0,"prompt_n":1,"prompt_ms":1.0,"prompt_per_second":1.0,"predicted_n":1,"predicted_ms":1.0,"predicted_per_second":1.0}})
            }
            .to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    Model {
        address,
        hung,
        closed,
        chats,
    }
}

#[cfg(test)]
fn call(name: &str, arguments: Value) -> Value {
    json!({"content":"","reasoning_content":"thinking","tool_calls":[{"type":"function","id":"one","function":{"name":name,"arguments":arguments.to_string()}}]})
}

#[cfg(test)]
fn repository() -> TempDir {
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("loan.rs"), "fn renew() {}\n").unwrap();
    fs::write(repo.path().join(".env"), "KEY=value\n").unwrap();
    repo
}

#[cfg(test)]
fn asked(id: &str, server: &str) -> AskRequest {
    AskRequest {
        query_id: id.to_owned(),
        question: "renew loan".to_owned(),
        worktree: ".".to_owned(),
        server: server.to_owned(),
        harness: false,
        budget_tokens: 32_000,
        excerpts: 8,
    }
}

type Events = Arc<Mutex<Vec<Value>>>;

#[cfg(test)]
fn listener() -> (Channel<AskEvent>, Events) {
    let events = Events::default();
    let kept = Arc::clone(&events);
    let output = Channel::new(move |message| {
        kept.lock().unwrap().push(message.deserialize::<Value>()?);
        Ok(())
    });
    (output, events)
}

#[test]
fn gửi_từng_bước_rồi_câu_trả_lời_kèm_dẫn_chứng_và_phần_bị_bỏ() {
    let repo = repository();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    git(repo.path(), &["add", "loan.rs"]);
    git(repo.path(), &["commit", "-q", "-m", "base"]);
    let parent = TempDir::new().unwrap();
    let tree = parent.path().join("tree");
    git(
        repo.path(),
        &["worktree", "add", "-q", tree.to_str().unwrap()],
    );
    contract::populate(repo.path(), &tree).unwrap();
    fs::create_dir(repo.path().join(".flow")).unwrap();
    fs::write(repo.path().join(".flow/profile.json"), "{}").unwrap();
    let model = model(vec![
        call("search", json!({"query":"renew"})),
        call(
            "read",
            json!({"path":"loan.rs","start_line":1,"end_line":1}),
        ),
        call(
            "answer",
            json!({"answered":true,"statements":[{"text":"It renews.","evidence":[{"path":"loan.rs","start_line":1,"end_line":1}]}]}),
        ),
        json!({"content":json!({"verdicts":[{"reason":"valid","supported":true}],"missing":[]}).to_string()}),
    ]);
    let (output, events) = listener();
    AskSessions::default()
        .run(
            &asked("one", &model.address),
            &tree,
            &SearchPath::inherited(),
            &Request::start("ask"),
            &output,
        )
        .unwrap();

    let events = events.lock().unwrap();
    let steps: Vec<_> = events[..events.len() - 1]
        .iter()
        .map(|event| {
            (
                event["step"]["tool"].clone(),
                event["step"]["target"].clone(),
            )
        })
        .collect();
    assert_eq!(
        steps,
        [
            (json!("search"), json!("renew")),
            (json!("read"), json!("loan.rs:1-1")),
            (json!("check"), json!("")),
        ]
    );
    let last = events.last().unwrap();
    assert_eq!(last["kind"], "complete");
    let answer = &last["answer"];
    assert_eq!(
        answer["data"]["statements"][0]["citations"][0]["quote"],
        contract::QUOTE
    );
    assert_eq!(answer["data"]["model"]["name"], "tiny.gguf");
    let codes: Vec<_> = answer["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["code"].clone())
        .collect();
    assert_eq!(codes, ["files_skipped", "harness_failed"]);
}

#[test]
fn dừng_thì_ngắt_ngay_kết_nối_đang_chờ_model() {
    let repo = repository();
    let model = model(vec![]);
    let sessions = AskSessions::default();
    let (output, events) = listener();
    thread::scope(|scope| {
        let run = scope.spawn(|| {
            sessions.run(
                &asked("one", &model.address),
                repo.path(),
                &SearchPath::inherited(),
                &Request::start("ask"),
                &output,
            )
        });
        model.hung.recv_timeout(LIMIT).unwrap();
        sessions.cancel("other");
        assert!(
            model
                .closed
                .recv_timeout(Duration::from_millis(200))
                .is_err()
        );
        sessions.cancel("one");
        model.closed.recv_timeout(LIMIT).unwrap();
        run.join().unwrap().unwrap();
    });
    assert_eq!(*events.lock().unwrap(), [json!({"kind":"cancelled"})]);
}

#[test]
fn câu_mới_dừng_câu_đang_chạy() {
    let repo = repository();
    let first = model(vec![]);
    let second = model(vec![call(
        "answer",
        json!({"answered":false,"statements":[]}),
    )]);
    let sessions = AskSessions::default();
    let (old, old_events) = listener();
    let (new, new_events) = listener();
    thread::scope(|scope| {
        let run = scope.spawn(|| {
            sessions.run(
                &asked("one", &first.address),
                repo.path(),
                &SearchPath::inherited(),
                &Request::start("ask"),
                &old,
            )
        });
        first.hung.recv_timeout(LIMIT).unwrap();
        sessions
            .run(
                &asked("two", &second.address),
                repo.path(),
                &SearchPath::inherited(),
                &Request::start("ask"),
                &new,
            )
            .unwrap();
        run.join().unwrap().unwrap();
    });
    assert_eq!(*old_events.lock().unwrap(), [json!({"kind":"cancelled"})]);
    let last = new_events.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last["answer"]["data"]["status"], "insufficient");
}

#[test]
fn lỗi_nêu_nguyên_nhân_khi_địa_chỉ_ngoài_máy_hoặc_model_chưa_chạy() {
    let repo = repository();
    for (server, code) in [
        ("192.168.1.9:8080", ErrorCode::InvalidArgument),
        ("127.0.0.1:1", ErrorCode::ModelUnreachable),
    ] {
        let (output, events) = listener();
        let error = AskSessions::default()
            .run(
                &asked("one", server),
                repo.path(),
                &SearchPath::inherited(),
                &Request::start("ask"),
                &output,
            )
            .unwrap_err();
        assert_eq!(error.code, code);
        assert!(events.lock().unwrap().is_empty());
    }
}

#[cfg(test)]
fn health(reply: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let (first, _) = read_request(&stream);
        assert!(first.starts_with("GET /health "), "{first}");
        stream.write_all(reply.as_bytes()).unwrap();
    });
    address
}

#[test]
fn trạng_thái_model_phân_biệt_sẵn_sàng_đang_nạp_lỗi_và_không_kết_nối_được() {
    for (reply, expected) in [
        (
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}",
            "ready",
        ),
        (
            "HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}",
            "loading",
        ),
        (
            "HTTP/1.1 500 Internal Server Error\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}",
            "failed",
        ),
    ] {
        let state = serde_json::to_value(model_state(&health(reply)).unwrap()).unwrap();
        assert_eq!(state["state"], expected);
    }
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string();
    let state = serde_json::to_value(model_state(&closed).unwrap()).unwrap();
    assert_eq!(state["state"], "unreachable");
    assert!(!state["reason"].as_str().unwrap().is_empty());
}

#[test]
fn không_hỏi_trạng_thái_ở_địa_chỉ_ngoài_máy() {
    let error = model_state("192.0.2.1:8080").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgument);
}

#[cfg(test)]
fn executable(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(test)]
fn search_path(root: &Path) -> SearchPath {
    let shell = root.join("shell");
    let folder = root.join("bin");
    executable(
        &shell,
        &format!(
            "#!/bin/sh\necho flow-path-begin; echo '{}:/usr/bin:/bin'; echo flow-path-end\n",
            folder.display()
        ),
    );
    SearchPath::of_login_shell(shell, LIMIT)
}

#[cfg(test)]
fn git(folder: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(done.status.success(), "{done:?}");
}

#[cfg(test)]
fn answered_with(path: &SearchPath, folder: &Path, harness: bool) -> Value {
    let model = model(vec![call(
        "answer",
        json!({"answered":false,"statements":[]}),
    )]);
    let (output, events) = listener();
    let asked = AskRequest {
        harness,
        ..asked("one", &model.address)
    };
    AskSessions::default()
        .run(&asked, folder, path, &Request::start("ask"), &output)
        .unwrap();
    events.lock().unwrap().last().unwrap().clone()
}

#[cfg(test)]
fn warned(event: &Value) -> bool {
    event["answer"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning["code"] == "harness_failed")
}

#[test]
fn hỏi_trong_worktree_vẫn_kèm_luật_của_repo_gốc() {
    let tools = TempDir::new().unwrap();
    let path = search_path(tools.path());
    let repo = repository();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    git(repo.path(), &["add", "loan.rs"]);
    git(repo.path(), &["commit", "-q", "-m", "one"]);
    fs::create_dir(repo.path().join(".flow")).unwrap();
    fs::write(repo.path().join(".flow/profile.json"), "{}").unwrap();
    let tree = tools.path().join("tree");
    git(
        repo.path(),
        &["worktree", "add", "-q", tree.to_str().unwrap()],
    );

    let missing = answered_with(&path, &tree, true);
    assert!(warned(&missing), "{missing}");
    assert_eq!(missing["project"], json!({"rules":0,"plans":0,"memory":0}));

    let brief = json!({
        "rules":[{"id":"a","severity":"critical","title":"t","gist":"password=hunter2secret","file":"a.md"}],
        "memory":[{"name":"m","file":"m.md"}],
        "plans":[]
    });
    executable(
        &tools.path().join("bin/flow"),
        &format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 1.7.1; else pwd > '{}'; echo '{brief}'; fi\n",
            tools.path().join("folder").display()
        ),
    );
    let ready = answered_with(&path, &tree, true);
    assert!(!warned(&ready), "{ready}");
    assert_eq!(ready["project"], json!({"rules":1,"plans":0,"memory":1}));
    assert_eq!(ready["answer"]["meta"]["workspace"]["redacted_lines"], 1);
    let ran_in = fs::read_to_string(tools.path().join("folder")).unwrap();
    assert_eq!(
        Path::new(ran_in.trim()).canonicalize().unwrap(),
        repo.path().canonicalize().unwrap()
    );

    let off = answered_with(&path, &tree, false);
    assert!(warned(&off), "{off}");
    assert_eq!(off["project"], json!({"rules":0,"plans":0,"memory":0}));
}

#[test]
fn repo_không_có_luật_thì_không_báo_thiếu() {
    let tools = TempDir::new().unwrap();
    let path = search_path(tools.path());
    let repo = repository();
    assert!(!warned(&answered_with(&path, repo.path(), true)));
}

#[test]
fn ngân_sách_và_số_đoạn_trong_cài_đặt_tới_được_lõi() {
    let repo = TempDir::new().unwrap();
    for index in 0..6 {
        fs::write(
            repo.path().join(format!("loan{index}.rs")),
            "fn renew_loan() {}\n",
        )
        .unwrap();
    }
    let run = |budget_tokens, excerpts| {
        let replies = vec![
            call("search", json!({"query":"renew loan"})),
            call("answer", json!({"answered":false,"statements":[]})),
        ];
        let model = model_counting(replies, 9_000);
        let (output, _) = listener();
        let asked = AskRequest {
            budget_tokens,
            excerpts,
            ..asked("one", &model.address)
        };
        AskSessions::default().run(
            &asked,
            repo.path(),
            &SearchPath::inherited(),
            &Request::start("ask"),
            &output,
        )?;
        let chats = model.chats.lock().unwrap();
        let found = chats[1]["messages"].as_array().unwrap().last().unwrap()["content"].to_string();
        let files = (0..6).filter(|index| found.contains(&format!("loan{index}.rs")));
        Ok::<_, flow_local::error::Error>(files.count())
    };
    assert_eq!(run(32_000, 2).unwrap(), 2);
    assert_eq!(run(32_000, 5).unwrap(), 5);
    assert_eq!(run(8_000, 5).unwrap_err().code, ErrorCode::BudgetTooSmall);
}

#[test]
fn trạng_thái_harness_phân_biệt_chưa_cài_chưa_khởi_tạo_sai_bản_lỗi_và_sẵn_sàng() {
    let tools = TempDir::new().unwrap();
    let path = search_path(tools.path());
    let repo = repository();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    let status = || serde_json::to_value(HarnessStatus::read(repo.path(), &path)).unwrap();
    assert_eq!(status(), json!({"state":"missing"}));

    let program = tools.path().join("bin/flow");
    let install = |version: &str, brief: &str| {
        executable(
            &program,
            &format!(
                "#!/bin/sh\nif [ \"$1\" = --version ]; then echo {version}; else {brief}; fi\n"
            ),
        );
    };
    install("9.0.0", "exit 1");
    assert_eq!(status(), json!({"state":"unsupported","version":"9.0.0"}));
    install("1.7.1", "exit 1");
    assert_eq!(
        status(),
        json!({"state":"not_initialised","version":"1.7.1"})
    );
    fs::create_dir(repo.path().join(".flow")).unwrap();
    fs::write(repo.path().join(".flow/profile.json"), "{}").unwrap();
    install(
        "1.7.1",
        "printf 'rules are broken\\npassword=hunter2secret\\n' >&2; exit 1",
    );
    let failed = status();
    assert_eq!(failed["state"], "failed");
    let reason = failed["reason"].as_str().unwrap();
    assert!(reason.contains("rules are broken"), "{reason}");
    assert!(!reason.contains("hunter2secret"), "{reason}");
    let brief = json!({
        "rules":[{"id":"a","severity":"critical","title":"t","gist":"g","file":"a.md"}],
        "memory":[],
        "plans":[]
    });
    install("1.7.1", &format!("echo '{brief}'"));
    assert_eq!(
        status(),
        json!({"state":"ready","version":"1.7.1","rules":1})
    );
}
