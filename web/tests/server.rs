use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flow_web::door::Door;
use flow_web::outbox::{Outbox, PageId};
use flow_web::server::{Core, MOST_CONNECTIONS, Server};
use serde_json::Value;
use tauri::ipc::{InvokeResponse, InvokeResponseBody};
use tempfile::TempDir;

const SESSION: &str = "session-of-this-run";
const CODE: &str = "works-once";
const POLICY: &str = "default-src 'none'; frame-ancestors 'none'";
const LIMIT: Duration = Duration::from_secs(10);
const STALL: Duration = Duration::from_secs(1);

struct Recorder {
    seen: Mutex<Sender<String>>,
    outbox: Arc<Outbox>,
}

#[cfg(test)]
impl Recorder {
    fn note(&self, text: String) {
        self.seen.lock().unwrap().send(text).unwrap();
    }
}

impl Core for Recorder {
    fn call(&self, page: PageId, command: String, input: Value, call: u32) {
        self.note(format!("{call} {command} {input}"));
        if command == "echo" {
            let body = InvokeResponseBody::Json(input.to_string());
            self.outbox.answer(page, call, InvokeResponse::Ok(body));
        }
    }

    fn code_used(&self) {
        self.note("code used".into());
    }

    fn page_opened(&self) {
        self.note("opened".into());
    }

    fn page_left(&self) {
        self.note("left".into());
    }
}

struct Web {
    address: String,
    outbox: Arc<Outbox>,
    door: Arc<Door>,
    seen: Receiver<String>,
    _home: TempDir,
}

struct Page {
    stream: TcpStream,
    name: String,
    first_channel: u32,
}

#[cfg(test)]
impl Web {
    fn open(patience: Duration) -> Self {
        let home = TempDir::new().unwrap();
        let ui = home.path().join("ui");
        fs::create_dir(&ui).unwrap();
        fs::write(ui.join("index.html"), "<p>page</p>").unwrap();
        fs::write(home.path().join("secret.txt"), "outside").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let (sender, seen) = channel();
        let door = Arc::new(Door::new(address.clone(), SESSION.into()));
        door.expect(CODE.into());
        let outbox = Arc::new(Outbox::default());
        let server = Server {
            core: Recorder {
                seen: Mutex::new(sender),
                outbox: Arc::clone(&outbox),
            },
            door: Arc::clone(&door),
            outbox: Arc::clone(&outbox),
            ui,
            policy: POLICY.into(),
            patience,
            stall: STALL,
        };
        thread::spawn(move || server.serve(listener));
        Self {
            address,
            outbox,
            door,
            seen,
            _home: home,
        }
    }

    fn connect(&self) -> TcpStream {
        let connection = TcpStream::connect(&self.address).unwrap();
        connection.set_read_timeout(Some(LIMIT)).unwrap();
        connection
    }

    fn ask(&self, target: &str, headers: &[(&str, &str)], body: &str) -> String {
        let mut connection = self.connect();
        send(&mut connection, target, headers, body);
        let mut answer = String::new();
        connection.read_to_string(&mut answer).unwrap();
        answer
    }

    fn headers<'a>(&'a self, origin: &'a str) -> Vec<(&'a str, &'a str)> {
        vec![
            ("Host", &self.address),
            ("Origin", origin),
            ("X-Flow-Session", SESSION),
            ("X-Flow-Command", "current_folder"),
            ("X-Flow-Call", "7"),
        ]
    }

    fn origin(&self) -> String {
        format!("http://{}", self.address)
    }

    fn stream(&self) -> TcpStream {
        self.page().stream
    }

    fn page(&self) -> Page {
        self.arrive("new").unwrap()
    }

    fn arrive(&self, claim: &str) -> Result<Page, String> {
        arrive(&self.address, claim)
    }

    fn may_return(&self, page: &str) -> bool {
        let answer = self.ask_as(page, "POST /api/return", "", "");
        answer.starts_with("HTTP/1.1 200")
    }

    fn wait_until_unheld(&self) {
        let deadline = Instant::now() + LIMIT;
        while self.outbox.holder().is_some() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn is_served(&self, page: &mut Page) {
        let answer = self.ask_as(&page.name, "POST /api/invoke", "echo", "{}");
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        assert_eq!(self.next(), "7 echo {}");
        while frame(&mut page.stream) != (2, 7, 0, b"{}".to_vec()) {}
    }

    fn ask_as(&self, page: &str, target: &str, command: &str, body: &str) -> String {
        let origin = self.origin();
        let mut headers = self.headers(&origin);
        headers.retain(|(name, _)| *name != "X-Flow-Command");
        headers.extend([("X-Flow-Page", page), ("X-Flow-Command", command)]);
        self.ask(target, &headers, body)
    }

    fn next(&self) -> String {
        self.seen.recv_timeout(LIMIT).unwrap()
    }
}

#[cfg(test)]
fn arrive(address: &str, claim: &str) -> Result<Page, String> {
    let origin = format!("http://{address}");
    let mut connection = TcpStream::connect(address).unwrap();
    connection.set_read_timeout(Some(LIMIT)).unwrap();
    let headers = [
        ("Host", address),
        ("Origin", origin.as_str()),
        ("X-Flow-Session", SESSION),
        ("X-Flow-Page", claim),
    ];
    send(&mut connection, "POST /api/stream", &headers, "");
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        connection.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    if !head.starts_with("HTTP/1.1 200") {
        return Err(head[9..12].to_owned());
    }
    let header = |name: &str| {
        let line = head.lines().find_map(|line| line.strip_prefix(name));
        line.unwrap().to_owned()
    };
    Ok(Page {
        stream: connection,
        name: header("X-Flow-Page: "),
        first_channel: header("X-Flow-Channels: ").parse().unwrap(),
    })
}

#[cfg(test)]
fn send(connection: &mut TcpStream, target: &str, headers: &[(&str, &str)], body: &str) {
    let mut request = format!("{target} HTTP/1.1\r\nContent-Length: {}\r\n", body.len());
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    connection.write_all(request.as_bytes()).unwrap();
    if !target.ends_with("/api/stream") {
        connection.shutdown(std::net::Shutdown::Write).unwrap();
    }
}

#[cfg(test)]
fn frame(connection: &mut TcpStream) -> (u8, u32, u32, Vec<u8>) {
    let mut head = [0; 13];
    connection.read_exact(&mut head).unwrap();
    let number = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().unwrap());
    let mut payload = vec![0; number(0) as usize];
    connection.read_exact(&mut payload).unwrap();
    (head[4], number(5), number(9), payload)
}

#[test]
fn trang_của_mình_gọi_được_lệnh_và_phần_trả_lời_đi_qua_luồng() {
    let web = Web::open(LIMIT);
    let mut page = web.page();
    assert_eq!(web.next(), "opened");
    let answer = web.ask_as(&page.name, "POST /api/invoke", "echo", r#"{"path":"a"}"#);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(web.next(), r#"7 echo {"path":"a"}"#);
    let channel = page.first_channel + 9;
    web.outbox
        .message(channel, 4, &InvokeResponseBody::Raw(vec![0, 255]));
    assert_eq!(
        frame(&mut page.stream),
        (2, 7, 0, br#"{"path":"a"}"#.to_vec())
    );
    assert_eq!(frame(&mut page.stream), (1, channel, 4, vec![0, 255]));
}

#[test]
fn lệnh_đã_nhận_mất_phản_hồi_và_trả_muộn_không_sang_trang_thay_thế() {
    let web = Web::open(LIMIT);
    let mut old = web.page();
    assert_eq!(web.next(), "opened");
    let old_owner = web.outbox.holder().unwrap();

    let origin = web.origin();
    let mut headers = web.headers(&origin);
    headers.retain(|(name, _)| *name != "X-Flow-Command");
    headers.extend([
        ("X-Flow-Page", old.name.as_str()),
        ("X-Flow-Command", "defer"),
    ]);
    let mut request = web.connect();
    send(
        &mut request,
        "POST /api/invoke",
        &headers,
        r#"{"side":"old"}"#,
    );
    drop(request);
    assert_eq!(web.next(), r#"7 defer {"side":"old"}"#);

    let mut next = web.page();
    assert_eq!(web.next(), "opened");
    assert_ne!(web.outbox.holder(), Some(old_owner));
    let next_frame = |stream: &mut TcpStream| {
        let until = Instant::now() + LIMIT;
        loop {
            assert!(
                Instant::now() < until,
                "timed out waiting for a command or page frame"
            );
            let received = frame(stream);
            if received.3 != br#"{"type":"alive"}"# {
                return received;
            }
        }
    };
    assert_eq!(
        next_frame(&mut old.stream),
        (5, 0, 0, br#"{"type":"replaced"}"#.to_vec())
    );

    web.outbox.answer(
        old_owner,
        7,
        InvokeResponse::Ok(InvokeResponseBody::Json(r#""old result""#.into())),
    );
    let refused = web.ask_as(&old.name, "POST /api/invoke", "defer", "{}");
    assert!(refused.starts_with("HTTP/1.1 409"), "{refused}");

    let answer = web.ask_as(&next.name, "POST /api/invoke", "echo", r#"{"side":"new"}"#);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(web.next(), r#"7 echo {"side":"new"}"#);
    assert_eq!(
        next_frame(&mut next.stream),
        (2, 7, 0, br#"{"side":"new"}"#.to_vec())
    );
    assert!(web.seen.try_recv().is_err());
}

#[test]
fn trang_đã_bị_thay_không_chạy_được_lệnh_dù_còn_mã_phiên() {
    let web = Web::open(LIMIT);
    let old = web.page();
    let new = web.page();
    assert_eq!([web.next(), web.next()], ["opened", "opened"]);
    assert_ne!(old.name, new.name);
    let other_run = Web::open(LIMIT).page().name;
    for (name, status) in [(old.name.as_str(), "409"), (&other_run, "409"), ("", "409")] {
        let answer = web.ask_as(name, "POST /api/invoke", "echo", "{}");
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status}")),
            "{name}: {answer}"
        );
    }
    let origin = web.origin();
    let unnamed = web.ask("POST /api/invoke", &web.headers(&origin), "{}");
    assert!(unnamed.starts_with("HTTP/1.1 400"), "{unnamed}");
    assert!(web.seen.try_recv().is_err());
    let answer = web.ask_as(&new.name, "POST /api/invoke", "echo", "{}");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(web.next(), "7 echo {}");
}

#[test]
fn được_phép_quay_lại_rồi_mà_trang_khác_vào_trước_thì_vẫn_phải_nhường() {
    let web = Web::open(LIMIT);
    let old = web.page();
    assert_eq!(web.next(), "opened");
    let name = old.name.clone();
    drop(old);
    web.wait_until_unheld();
    assert!(web.may_return(&name));
    let mut new = web.page();
    assert_eq!(web.next(), "opened");
    assert_eq!(web.arrive(&name).err().as_deref(), Some("409"));
    assert!(web.seen.try_recv().is_err());
    web.is_served(&mut new);
    assert_eq!(web.arrive("unseated").err().as_deref(), Some("409"));
    let mut taken = web.page();
    assert_eq!(web.next(), "opened");
    while frame(&mut new.stream).3 != br#"{"type":"replaced"}"# {}
    web.is_served(&mut taken);
}

#[test]
fn trang_mất_luồng_tự_quay_lại_được_khi_không_ai_giữ_chỗ() {
    let web = Web::open(LIMIT);
    let old = web.page();
    assert_eq!(web.next(), "opened");
    let mut back = web.arrive(&old.name).unwrap();
    assert_eq!(web.next(), "opened");
    assert_ne!(back.name, old.name);
    web.is_served(&mut back);
    let name = back.name.clone();
    drop(back);
    web.wait_until_unheld();
    let mut again = web.arrive(&name).unwrap();
    assert_eq!(web.next(), "opened");
    web.is_served(&mut again);
}

#[test]
fn trang_cũ_không_chen_vào_lúc_trang_mới_đang_tải_lại() {
    let web = Web::open(Duration::from_millis(1500));
    let old = web.page();
    let new = web.page();
    assert_eq!([web.next(), web.next()], ["opened", "opened"]);
    let name = new.name.clone();
    drop(new);
    web.wait_until_unheld();
    assert!(!web.may_return(&old.name));
    assert!(web.arrive(&old.name).is_err());
    let back = web.arrive(&name).unwrap();
    assert_eq!(web.next(), "opened");
    drop(back);
    assert_eq!(web.next(), "left");
    assert!(web.may_return(&old.name));
    assert!(web.arrive(&old.name).is_ok());
}

#[test]
fn lõi_chạy_lại_thì_nhiều_trang_cùng_tự_quay_lại_chỉ_một_trang_được_chỗ() {
    let before = Web::open(LIMIT);
    let names = [before.page().name, before.page().name];
    let web = Web::open(LIMIT);
    assert!(names.iter().all(|name| web.may_return(name)));
    let address = web.address.as_str();
    let arrived: Vec<_> = thread::scope(|scope| {
        let pending: Vec<_> = names
            .iter()
            .map(|name| scope.spawn(|| arrive(address, name)))
            .collect();
        pending
            .into_iter()
            .map(|page| page.join().unwrap())
            .collect()
    });
    assert_eq!(arrived.iter().filter(|page| page.is_ok()).count(), 1);
    assert_eq!(web.next(), "opened");
    assert!(web.seen.try_recv().is_err());
    let mut kept = arrived.into_iter().find_map(Result::ok).unwrap();
    web.is_served(&mut kept);
}

#[test]
fn nối_luồng_mà_không_nói_là_trang_mới_hay_quay_lại_thì_bị_từ_chối() {
    let web = Web::open(LIMIT);
    let origin = web.origin();
    let answer = web.ask("POST /api/stream", &web.headers(&origin), "");
    assert!(answer.starts_with("HTTP/1.1 400"), "{answer}");
    assert!(web.seen.try_recv().is_err());
}

#[test]
fn trang_lạ_không_gọi_được_dù_biết_mã_phiên() {
    let web = Web::open(LIMIT);
    let own = web.origin();
    let port = web.address.split(':').nth(1).unwrap();
    let localhost = format!("http://localhost:{port}");
    for origin in ["https://evil.example", "null", &localhost] {
        for target in [
            "POST /api/invoke",
            "POST /api/stream",
            "POST /api/return",
            "POST /api/enter",
        ] {
            let answer = web.ask(target, &web.headers(origin), CODE);
            assert!(answer.starts_with("HTTP/1.1 403"), "{origin}: {answer}");
        }
    }
    let mut without = web.headers(&own);
    without.retain(|(name, _)| *name != "Origin");
    let answer = web.ask("POST /api/invoke", &without, "{}");
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(web.seen.try_recv().is_err());
}

#[test]
fn tên_miền_trỏ_về_máy_này_bị_từ_chối_cả_khi_chỉ_xem_trang() {
    let web = Web::open(LIMIT);
    let port = web.address.split(':').nth(1).unwrap();
    for host in [
        "evil.example".to_owned(),
        format!("localhost:{port}"),
        "127.0.0.1".to_owned(),
    ] {
        let answer = web.ask("GET /", &[("Host", &host)], "");
        assert!(answer.starts_with("HTTP/1.1 403"), "{host}: {answer}");
    }
    let twice = [("Host", web.address.as_str()), ("Host", "evil.example")];
    assert!(web.ask("GET /", &twice, "").starts_with("HTTP/1.1 403"));
    assert!(web.ask("GET /", &[], "").starts_with("HTTP/1.1 403"));
}

#[test]
fn thiếu_mã_phiên_hoặc_sai_mã_phiên_thì_không_có_lệnh_nào_chạy() {
    let web = Web::open(LIMIT);
    let origin = web.origin();
    for given in ["", "session-of-this-ruN", "session"] {
        for target in ["POST /api/invoke", "POST /api/stream", "POST /api/return"] {
            let mut headers = web.headers(&origin);
            headers.retain(|(name, _)| *name != "X-Flow-Session");
            headers.push(("X-Flow-Session", given));
            let answer = web.ask(target, &headers, "{}");
            assert!(answer.starts_with("HTTP/1.1 401"), "{given}: {answer}");
        }
    }
    assert!(web.seen.try_recv().is_err());
}

#[test]
fn mã_trong_địa_chỉ_chỉ_đổi_được_một_lần() {
    let web = Web::open(LIMIT);
    let origin = web.origin();
    let headers = [("Host", web.address.as_str()), ("Origin", origin.as_str())];
    let enter = |code: &str| web.ask("POST /api/enter", &headers, code);
    assert!(enter("wrong").starts_with("HTTP/1.1 401"));
    assert!(enter("").starts_with("HTTP/1.1 401"));
    assert!(web.seen.try_recv().is_err());
    assert!(enter(CODE).ends_with(SESSION));
    assert_eq!(web.next(), "code used");
    assert!(enter(CODE).starts_with("HTTP/1.1 401"));
    web.door.expect("second".into());
    assert!(enter("second").ends_with(SESSION));
}

#[test]
fn chỉ_đọc_tệp_trong_thư_mục_giao_diện_và_luôn_kèm_chính_sách() {
    let web = Web::open(LIMIT);
    let host = [("Host", web.address.as_str())];
    let page = web.ask("GET /", &host, "");
    assert!(page.ends_with("<p>page</p>"), "{page}");
    for header in [
        "Content-Security-Policy: default-src 'none'; frame-ancestors 'none'",
        "X-Content-Type-Options: nosniff",
        "Cross-Origin-Resource-Policy: same-origin",
        "Cache-Control: no-store",
    ] {
        assert!(page.contains(header), "{header}");
    }
    assert!(!page.to_lowercase().contains("access-control-allow"));
    for path in ["/../secret.txt", "//secret.txt", "/a/../../secret.txt"] {
        let answer = web.ask(&format!("GET {path}"), &host, "");
        assert!(answer.starts_with("HTTP/1.1 404"), "{path}: {answer}");
    }
}

#[test]
fn yêu_cầu_quá_lớn_hoặc_sai_dạng_bị_từ_chối() {
    let web = Web::open(LIMIT);
    let long = "a".repeat(20_000);
    let answer = web.ask("GET /", &[("Host", &long)], "");
    assert!(answer.starts_with("HTTP/1.1 413"), "{answer}");
    let chunked = [
        ("Host", web.address.as_str()),
        ("Transfer-Encoding", "chunked"),
    ];
    let answer = web.ask("POST /api/invoke", &chunked, "");
    assert!(answer.starts_with("HTTP/1.1 400"), "{answer}");
}

#[test]
fn trang_mở_sau_thay_trang_trước_còn_đóng_trang_thì_desk_biết() {
    let web = Web::open(Duration::from_millis(300));
    let mut first = web.stream();
    assert_eq!(web.next(), "opened");
    let second = web.stream();
    assert_eq!(web.next(), "opened");
    assert_eq!(
        frame(&mut first),
        (5, 0, 0, br#"{"type":"replaced"}"#.to_vec())
    );
    assert_eq!(first.read(&mut [0]).unwrap(), 0);
    thread::sleep(Duration::from_millis(600));
    assert!(web.seen.try_recv().is_err());
    drop(second);
    assert_eq!(web.next(), "left");
}

#[test]
fn trang_ngừng_đọc_thì_bị_ngắt_đúng_hạn_và_chỉ_nhận_phần_đầu_liền_mạch() {
    let web = Web::open(Duration::from_millis(100));
    let Page {
        stream: mut stalled,
        first_channel,
        ..
    } = web.page();
    assert_eq!(web.next(), "opened");
    for index in 0..16 {
        web.outbox.message(
            first_channel,
            index,
            &InvokeResponseBody::Raw(vec![7; 1024 * 1024]),
        );
    }
    let begun = Instant::now();
    assert_eq!(web.next(), "left");
    assert!(begun.elapsed() < STALL * 8, "{:?}", begun.elapsed());
    let mut received = Vec::new();
    let _ = stalled.read_to_end(&mut received);
    assert!(received.len() < 16 * 1024 * 1024, "{}", received.len());
    let next = web.stream();
    assert_eq!(web.next(), "opened");
    drop(next);
}

#[test]
fn trang_đọc_chậm_nhưng_đều_thì_không_bị_ngắt() {
    let web = Web::open(Duration::from_millis(100));
    let Page {
        stream: mut slow,
        first_channel,
        ..
    } = web.page();
    assert_eq!(web.next(), "opened");
    for index in 0..8 {
        web.outbox.message(
            first_channel,
            index,
            &InvokeResponseBody::Raw(vec![7; 1024 * 1024]),
        );
    }
    for index in 0..8 {
        thread::sleep(STALL / 4);
        let (kind, id, order, payload) = frame(&mut slow);
        assert_eq!((kind, id, order), (1, first_channel, index));
        assert_eq!(payload.len(), 1024 * 1024);
    }
    assert!(web.seen.try_recv().is_err());
}

#[test]
fn quá_số_kết_nối_thì_từ_chối_và_nhận_lại_khi_có_chỗ() {
    let web = Web::open(LIMIT);
    let host = [("Host", web.address.as_str())];
    let idle: Vec<_> = (0..MOST_CONNECTIONS).map(|_| web.connect()).collect();
    let mut refused = web.connect();
    let mut answer = String::new();
    let _ = refused.read_to_string(&mut answer);
    assert!(answer.starts_with("HTTP/1.1 503"), "{answer}");
    drop(idle);
    let deadline = Instant::now() + LIMIT;
    loop {
        let mut again = web.connect();
        send(&mut again, "GET /", &host, "");
        let mut answer = String::new();
        let _ = again.read_to_string(&mut answer);
        if answer.starts_with("HTTP/1.1 200") {
            return;
        }
        assert!(Instant::now() < deadline, "{answer}");
        thread::sleep(Duration::from_millis(20));
    }
}
