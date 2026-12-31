use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use flow_desk::folder::Selection;
use flow_desk::search_path::SearchPath;
use flow_desk::session_host;
use flow_desk::settings::SettingsFile;
use flow_desk::terminals::Terminals;
use flow_desk::window::Confirmation;
use flow_web::door::Door;
use flow_web::outbox::{Outbox, PageId};
use flow_web::page::{DeskPage, context, deliver};
use flow_web::server::{Core, Server};
use serde_json::{Value, json};
use tauri::Manager;
use tauri::test::{INVOKE_KEY, MockRuntime, mock_builder};
use tempfile::TempDir;

const SESSION: &str = "session";
const STALL: Duration = Duration::from_secs(1);
const LIMIT: Duration = Duration::from_secs(20);

struct Direct {
    page: DeskPage<MockRuntime>,
    left: Sender<()>,
}

impl Core for Direct {
    fn call(&self, page: PageId, command: String, input: Value, call: u32) {
        let outbox = Arc::clone(&self.page.outbox);
        deliver(
            &self.page.app,
            outbox,
            INVOKE_KEY.into(),
            command,
            input,
            page,
            call,
        );
    }

    fn code_used(&self) {}

    fn page_opened(&self) {
        self.page.page_opened();
    }

    fn page_left(&self) {
        self.page.page_left();
        let _ = self.left.send(());
    }
}

struct Browser {
    address: String,
    stream: TcpStream,
    page: String,
    first_channel: u32,
    calls: u32,
    output: String,
    unacknowledged: usize,
}

#[cfg(test)]
impl Browser {
    fn open(address: &str) -> Self {
        let mut stream = post(address, "/api/stream", "", &[("X-Flow-Page", "new")]);
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
        }
        let head = String::from_utf8(head).unwrap();
        let header = |name: &str| {
            let line = head.lines().find_map(|line| line.strip_prefix(name));
            line.unwrap().to_owned()
        };
        Self {
            address: address.into(),
            stream,
            page: header("X-Flow-Page: "),
            first_channel: header("X-Flow-Channels: ").parse().unwrap(),
            calls: 100,
            output: String::new(),
            unacknowledged: 0,
        }
    }

    fn send(&mut self, command: &str, input: &Value) -> u32 {
        self.calls += 1;
        let call = self.calls.to_string();
        let headers = [
            ("X-Flow-Page", self.page.as_str()),
            ("X-Flow-Command", command),
            ("X-Flow-Call", call.as_str()),
        ];
        let mut sent = post(&self.address, "/api/invoke", &input.to_string(), &headers);
        let mut head = [0; 12];
        sent.read_exact(&mut head).unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        self.calls
    }

    fn call(&mut self, command: &str, input: &Value) -> Value {
        let call = self.send(command, input);
        loop {
            let (kind, id, payload) = self.read();
            if id == call && kind >= 2 {
                assert_eq!(kind, 2, "{}", String::from_utf8_lossy(&payload));
                return serde_json::from_slice(&payload).unwrap();
            }
        }
    }

    fn read(&mut self) -> (u8, u32, Vec<u8>) {
        let mut head = [0; 13];
        self.stream.read_exact(&mut head).unwrap();
        let number = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().unwrap());
        let mut payload = vec![0; number(0) as usize];
        self.stream.read_exact(&mut payload).unwrap();
        if head[4] == 1 {
            self.output.push_str(&String::from_utf8_lossy(&payload));
            self.unacknowledged += payload.len();
        }
        (head[4], number(5), payload)
    }

    fn open_terminal(&mut self) -> Value {
        let channel = format!("__CHANNEL__:{}", self.first_channel);
        self.call(
            "open_terminal",
            &json!({ "path": "", "pane": "tab", "rows": 24, "columns": 80, "output": channel }),
        )
    }

    fn read_until(&mut self, id: &Value, text: &str) {
        let deadline = Instant::now() + LIMIT;
        while !self.output.contains(text) {
            assert!(Instant::now() < deadline, "{text} never appeared");
            let bytes = std::mem::take(&mut self.unacknowledged);
            if bytes > 0 {
                self.send("acknowledge_terminal", &json!({ "id": id, "bytes": bytes }));
            }
            self.read();
        }
    }
}

#[cfg(test)]
fn post(address: &str, path: &str, body: &str, headers: &[(&str, &str)]) -> TcpStream {
    let mut connection = TcpStream::connect(address).unwrap();
    connection.set_read_timeout(Some(LIMIT)).unwrap();
    let extra: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    write!(
        connection,
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nX-Flow-Session: {SESSION}\r\nContent-Length: {}\r\n{extra}\r\n{body}",
        body.len()
    )
    .unwrap();
    connection
}

#[cfg(test)]
fn is_running(process: &str) -> bool {
    let status = Command::new("/bin/kill").args(["-0", process]).output();
    status.unwrap().status.success()
}

#[test]
fn trình_duyệt_ngừng_đọc_rồi_nối_lại_thì_vẫn_đúng_terminal_và_shell() {
    let root = TempDir::new().unwrap();
    let home = TempDir::new().unwrap();
    let selection = Selection::default();
    selection.choose(root.path()).unwrap();
    let app = flow_desk::configure(
        mock_builder(),
        selection,
        Terminals::over(
            Some(PathBuf::from("/bin/sh")),
            session_host::started_by(Path::new(env!("CARGO_BIN_EXE_flow-web")), home.path()),
        ),
        SettingsFile::new(home.path().join("settings.json")),
        SearchPath::inherited(),
        home.path().to_path_buf(),
        Confirmation::by(|_, _| false),
    );
    let outbox = Arc::new(Outbox::default());
    let sent = Arc::clone(&outbox);
    let app = app
        .channel_interceptor(move |_, channel, index, body| {
            sent.message(channel.0, index, body);
            true
        })
        .build(context())
        .unwrap();
    flow_desk::window::open(app.handle()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (left, has_left) = channel();
    let server = Server {
        core: Direct {
            page: DeskPage {
                app: app.handle().clone(),
                outbox: Arc::clone(&outbox),
            },
            left,
        },
        door: Arc::new(Door::new(address.clone(), SESSION.into())),
        outbox: Arc::clone(&outbox),
        ui: root.path().into(),
        policy: String::new(),
        patience: Duration::from_millis(100),
        stall: STALL,
    };
    thread::spawn(move || server.serve(listener));

    let mut stalled = Browser::open(&address);
    let id = stalled.open_terminal();
    let name = "KEPT=yes; echo shell-$((1+1))-$$-end\n";
    stalled.call("write_terminal", &json!({ "id": id, "input": name }));
    stalled.read_until(&id, "-end\r\n");
    stalled.read_until(&id, "shell-2-");
    let process = stalled.output.rsplit("shell-2-").next().unwrap();
    let process = process.split('-').next().unwrap().to_owned();
    assert!(is_running(&process), "{process}");
    let print = "yes 0123456789 | head -c 6000000; echo printed-$((1+1))\n";
    stalled.send("write_terminal", &json!({ "id": id, "input": print }));
    for index in 0..12 {
        let body = tauri::ipc::InvokeResponseBody::Raw(vec![7; 1024 * 1024]);
        outbox.message(stalled.first_channel + 1, index, &body);
    }
    has_left.recv_timeout(LIMIT).unwrap();

    let mut back = Browser::open(&address);
    assert_eq!(back.open_terminal(), id);
    back.read_until(&id, "printed-2");
    let check = json!({ "id": id, "input": "echo again-$$-$KEPT\n" });
    back.call("write_terminal", &check);
    back.read_until(&id, &format!("again-{process}-yes"));
    app.state::<Terminals>().close_all().unwrap();
}
