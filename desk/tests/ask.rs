use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use flow_desk::ask::{AskEvent, AskRequest, AskSessions, model_state};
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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (hung_in, hung) = channel();
    let (closed_in, closed) = channel();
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
                json!({"tokens":[1]})
            } else {
                assert!(body.get("messages").is_some());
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
            repo.path(),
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
        "fn renew() {}"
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
                &Request::start("ask"),
                &old,
            )
        });
        first.hung.recv_timeout(LIMIT).unwrap();
        sessions
            .run(
                &asked("two", &second.address),
                repo.path(),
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
