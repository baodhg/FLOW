use crate::agent_launch::{Launch, Review};
use crate::edit_event::{Failure, MAX_BYTES};
use crate::language::Language;
use crate::session_impact::{Link, SessionImpactRegistry, snapshot};
use flow_local::error::{Error, ErrorCode, Result};
use nix::sys::termios::{self, LocalFlags, SetArg, SpecialCharacterIndices, Termios};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};

pub(crate) struct ReviewLaunch(String, bool);

impl ReviewLaunch {
    pub(crate) fn new(launch: &Launch) -> Result<Self> {
        let words = arguments(launch)?;
        let decision = Self(
            crate::command_words::readable(&words[1..]),
            launch.is_unrestricted,
        );
        decision.check_length()?;
        Ok(decision)
    }
}

impl Review for ReviewLaunch {
    fn confirmation_label(&self, language: Language) -> &'static str {
        language.pick("Start", "Bắt đầu")
    }
    fn title(&self, language: Language) -> String {
        language
            .pick("Start Codex over stdio", "Chạy Codex qua stdio")
            .to_owned()
    }
    fn text(&self, language: Language) -> String {
        let notice = language.pick(
            "Start Codex App Server for this session only? Codex may send code to OpenAI. Interactive approval requests are declined.",
            "Chạy Codex App Server cho riêng phiên này? Codex có thể gửi mã tới OpenAI. Yêu cầu duyệt trong lúc chạy sẽ bị từ chối.",
        );
        format!("{notice}\n{}", self.0)
    }
    fn is_unrestricted(&self) -> bool {
        self.1
    }
}

pub(crate) fn arguments(launch: &Launch) -> Result<Vec<String>> {
    let invalid = || {
        Error::new(
            ErrorCode::InvalidArgument,
            "unsupported Codex App Server arguments",
        )
    };
    let mut words = vec![
        "--flow-codex-shared".to_owned(),
        launch.program.to_str().ok_or_else(invalid)?.to_owned(),
        "app-server".to_owned(),
    ];
    let mut source = launch.arguments.iter();
    while let Some(word) = source.next() {
        let value = match word.as_str() {
            "-c" => source.next().ok_or_else(invalid)?.clone(),
            "-m" => format!(
                "model={}",
                Value::String(source.next().ok_or_else(invalid)?.clone())
            ),
            "--sandbox" => format!("sandbox_mode={}", source.next().ok_or_else(invalid)?),
            "--dangerously-bypass-approvals-and-sandbox" => "approval_policy=never".into(),
            _ => return Err(invalid()),
        };
        words.extend(["-c".to_owned(), value]);
    }
    Ok(words)
}

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

fn line(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut text = String::new();
    if reader.take(MAX_BYTES as u64 + 1).read_line(&mut text)? == 0 {
        return Ok(None);
    }
    if !text.ends_with('\n') {
        return Err(invalid("incomplete or oversized input line"));
    }
    Ok(Some(text))
}

fn prompt(reader: &mut impl BufRead, terminal: bool) -> io::Result<Option<(String, bool)>> {
    const START: &str = "\x1b[200~";
    const END: &str = "\x1b[201~";
    let mut text = String::new();
    let mut pasted = false;
    let mut inside = false;
    loop {
        let Some(part) = (if terminal {
            terminal_line(reader, inside)
        } else {
            line(reader)
        })?
        else {
            return if inside {
                Err(invalid("incomplete paste"))
            } else {
                Ok(None)
            };
        };
        if text.len() + part.len() > MAX_BYTES {
            return Err(invalid("prompt too long"));
        }
        let mut rest = part.as_str();
        while let Some((prefix, marker)) = rest.split_once('\x1b') {
            text.push_str(prefix);
            rest = marker
                .strip_prefix(if inside { &END[1..] } else { &START[1..] })
                .ok_or_else(|| invalid("invalid terminal input"))?;
            pasted = true;
            inside = !inside;
        }
        text.push_str(rest);
        if !inside {
            return Ok(Some((text, pasted)));
        }
    }
}

fn terminal_line(reader: &mut impl BufRead, mut inside: bool) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    let mut escape = None;
    loop {
        let input = reader.fill_buf()?;
        if input.is_empty() {
            return if bytes.is_empty() {
                Ok(None)
            } else {
                Err(invalid("incomplete terminal input"))
            };
        }
        let n = input
            .iter()
            .position(|b| *b == b'\n')
            .map_or(input.len(), |i| i + 1);
        let mut echo = Vec::new();
        for &b in &input[..n] {
            if let Some(start) = escape {
                if !inside && b == b'\n' && bytes.len() == start + 1 {
                    bytes.truncate(start);
                    escape = None;
                } else if b != b'\n' {
                    if bytes.len() - start >= 32 || bytes.len() >= MAX_BYTES {
                        return Err(invalid("invalid terminal sequence"));
                    }
                    bytes.push(b);
                    if bytes.len() == start + 2 && matches!(b, b'[' | b'O') {
                        continue;
                    }
                    if (0x40..=0x7e).contains(&b) {
                        match &bytes[start..] {
                            b"\x1b[201~" if inside => inside = false,
                            _ if inside => return Err(invalid("invalid paste sequence")),
                            b"\x1b[200~" => inside = true,
                            [0x1b, b'[' | b'O', params @ .., b'A'..=b'D' | b'H' | b'F']
                                if params.iter().all(|b| b.is_ascii_digit() || *b == b';') =>
                            {
                                bytes.truncate(start)
                            }
                            b"\x1b[1~" | b"\x1b[4~" | b"\x1b[5~" | b"\x1b[6~" | b"\x1b[7~"
                            | b"\x1b[8~" => bytes.truncate(start),
                            _ => return Err(invalid("invalid terminal sequence")),
                        }
                        escape = None;
                    }
                    continue;
                } else {
                    return Err(invalid("incomplete terminal sequence"));
                }
            }
            match b {
                4 | 8 | 21 | 127 if inside => return Err(invalid("invalid paste input")),
                4 if bytes.is_empty() => return Ok(None),
                8 | 127 if bytes.is_empty() => {}
                8 | 127 => {
                    while let Some(last) = bytes.pop() {
                        if last & 0xc0 != 0x80 {
                            break;
                        }
                    }
                    echo.extend_from_slice(b"\x08 \x08");
                }
                21 => {
                    bytes.clear();
                    echo.extend_from_slice(b"\r\x1b[2K");
                }
                _ => {
                    if bytes.len() >= MAX_BYTES {
                        return Err(invalid("terminal input too long"));
                    }
                    bytes.push(b);
                    if b == 0x1b {
                        escape = Some(bytes.len() - 1);
                    } else if !b.is_ascii_control() || matches!(b, b'\n' | b'\t') {
                        echo.push(b)
                    }
                }
            }
        }
        if !inside
            && bytes.starts_with(b"\x1b[200~")
            && bytes.ends_with(b"\x1b[201~")
            && !bytes[6..bytes.len() - 6].contains(&0x1b)
        {
            echo.extend_from_slice(crate::paste_echo::READY);
        }
        reader.consume(n);
        let mut out = io::stdout().lock();
        out.write_all(&echo)?;
        out.flush()?;
        if bytes.last() == Some(&b'\n') {
            return String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| invalid("invalid terminal text"));
        }
    }
}

struct PasteMode(Option<Termios>);
impl PasteMode {
    fn enter() -> io::Result<Self> {
        if !io::stdin().is_terminal() {
            return Ok(Self(None));
        }
        let original = termios::tcgetattr(io::stdin())?;
        let mut input = original.clone();
        input
            .local_flags
            .remove(LocalFlags::ICANON | LocalFlags::ECHO);
        input.control_chars[SpecialCharacterIndices::VMIN as usize] = 1;
        input.control_chars[SpecialCharacterIndices::VTIME as usize] = 0;
        termios::tcsetattr(io::stdin(), SetArg::TCSANOW, &input)?;
        Ok(Self(Some(original)))
    }
}

impl Drop for PasteMode {
    fn drop(&mut self) {
        if let Some(original) = &self.0 {
            let _ = termios::tcsetattr(io::stdin(), SetArg::TCSANOW, original);
        }
        if io::stdout().is_terminal() {
            let _ = io::stdout().write_all(b"\x1b[?2004l");
        }
    }
}

pub fn run(program: &OsString, options: &[OsString]) -> io::Result<()> {
    let root = std::env::current_dir()?;
    let impact = SessionImpactRegistry::default().join(1, &root)?;
    start(program, options, root, impact)
}

pub fn shared(program: &OsString, options: &[OsString]) -> io::Result<()> {
    let root = std::env::current_dir()?;
    let impact = Link::connect(&root, &std::env::temp_dir())?;
    start(program, options, root, impact)
}

fn start(program: &OsString, options: &[OsString], root: PathBuf, impact: Link) -> io::Result<()> {
    if !Path::new(program).is_absolute() || options.first().is_none_or(|s| s != "app-server") {
        return Err(invalid("expected an absolute Codex path and app-server"));
    }
    let root = flow_local::workspace::open_folder(&root, ".").map_err(io::Error::other)?;
    let mut child = Command::new(program)
        .args(options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let diagnostics = child.stderr.take().map(crate::probe::read_tail);
    let result = (|| {
        let input = child
            .stdin
            .take()
            .ok_or_else(|| invalid("missing Codex input"))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| invalid("missing Codex output"))?;
        let (sender, events) = sync_channel(8);
        std::thread::Builder::new().spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                let next = line(&mut reader);
                let stop = !matches!(next, Ok(Some(_)));
                if sender.send(next).is_err() || stop {
                    break;
                }
            }
        })?;
        Client {
            input,
            events,
            root,
            thread: String::new(),
            impact,
        }
        .chat(&mut child)
    })();
    let _ = child.kill();
    let status = child.wait()?;
    result.map_err(|error| {
        let bytes = diagnostics
            .and_then(|rx| rx.recv_timeout(Duration::from_millis(200)).ok())
            .unwrap_or_default();
        let truncated=bytes.len()>=crate::probe::DIAGNOSTICS_LIMIT;
        let complete=if truncated{bytes.iter().position(|b|*b==b'\n').map_or(&[][..],|n|&bytes[n+1..])}else{&bytes[..]};
        let (text, count) =
            flow_local::workspace::hide_secret_lines(&String::from_utf8_lossy(complete));
        let clean: String = text
            .chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .collect();
        io::Error::new(
            error.kind(),
            format!("{error} ({status}). Diagnostic tail (possibly truncated={truncated}, {count} hidden lines): {clean}"),
        )
    })
}

struct Client {
    input: ChildStdin,
    events: Receiver<io::Result<Option<String>>>,
    root: PathBuf,
    thread: String,
    impact: Link,
}

fn display(text: &str) {
    let (redacted, _) = flow_local::workspace::hide_secret_lines(text);
    let safe: String = redacted
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect();
    println!("{safe}");
}

impl Client {
    fn send(&mut self, value: Value) -> io::Result<()> {
        writeln!(self.input, "{value}")
    }

    fn track(&mut self, path: &str) -> std::result::Result<(), Failure> {
        let text = snapshot(&self.root, path)?;
        if self.impact.track(&self.thread, path, text.as_deref())? {
            println!(
                "Shared history was reset. Only this file is tracked. Register other files again."
            );
        }
        Ok(())
    }

    fn diff(&mut self, path: &str) -> std::result::Result<(), Failure> {
        self.impact.follow(path, false)?;
        let review = self
            .impact
            .review(path, snapshot(&self.root, path)?.as_deref())?;
        println!("Verified current lines: {:?}", review.lines);
        println!("Verified edit history:");
        for row in review.history {
            display(&row)
        }
        Ok(())
    }

    fn chat(&mut self, child: &mut std::process::Child) -> io::Result<()> {
        self.send(json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"flow","version":env!("CARGO_PKG_VERSION")},"capabilities":{}}}))?;
        self.wait(1)?;
        self.send(json!({"method":"initialized","params":{}}))?;
        self.send(json!({"id":2,"method":"thread/start","params":{"cwd":self.root}}))?;
        let reply = self.wait(2)?;
        if reply["cwd"].as_str().map(Path::new) != Some(self.root.as_path()) {
            return Err(invalid("Codex opened another directory"));
        }
        self.thread = reply["thread"]["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| invalid("missing Codex thread"))?
            .to_owned();
        println!(
            "Codex App Server ready. One prompt per line or bracketed paste. Verified file changes are tracked automatically. Use :track PATH for an early baseline, :diff PATH to review, :quit to close. Interactive approvals are declined."
        );
        let _paste = PasteMode::enter()?;
        let terminal = _paste.0.is_some();
        if io::stdout().is_terminal() {
            io::stdout().write_all(b"\x1b[?2004h")?;
        }
        io::stdout().flush()?;
        let (sender, prompts) = sync_channel(0);
        std::thread::Builder::new().spawn(move || {
            let mut reader = io::stdin().lock();
            loop {
                let next = prompt(&mut reader, terminal);
                let stop = !matches!(next, Ok(Some(_)));
                if sender.send(next).is_err() || stop {
                    break;
                }
            }
        })?;
        let mut id = 2u64;
        loop {
            let (text, pasted) = match prompts.recv_timeout(Duration::from_millis(500)) {
                Ok(input) => match input? {
                    Some(text) => text,
                    None => break,
                },
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(status) = child.try_wait()? {
                        return Err(io::Error::other(format!(
                            "Codex exited while idle: {status}"
                        )));
                    }
                    continue;
                }
                Err(_) => return Err(invalid("prompt reader stopped")),
            };
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            if pasted && text.starts_with(':') && !text.contains('\n') {
                println!("Type local commands directly. Pasted command not sent.");
                continue;
            }
            if !pasted && text == ":quit" {
                break;
            }
            if !pasted && text.starts_with(':') {
                let result = if let Some(path) = text.strip_prefix(":track ") {
                    self.track(path).map(|()| println!("Tracking file"))
                } else if let Some(path) = text.strip_prefix(":diff ") {
                    self.diff(path)
                } else {
                    println!("Unknown local command");
                    continue;
                };
                if let Err(error) = result {
                    println!("Cannot verify file: {error:?}")
                }
                continue;
            }
            id += 1;
            self.send(json!({"id":id,"method":"turn/start","params":{"threadId":self.thread,"input":[{"type":"text","text":text,"text_elements":[]}]}}))?;
            self.wait(id)?;
        }
        Ok(())
    }
    fn wait(&mut self, id: u64) -> io::Result<Value> {
        let deadline = Instant::now() + Duration::from_secs(if id <= 2 { 30 } else { 3600 });
        let mut turn = None;
        let mut stopped = false;
        loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| invalid("Codex request timed out"))?;
            let raw = self
                .events
                .recv_timeout(remaining)
                .map_err(|_| invalid("Codex stopped or request timed out"))??
                .ok_or_else(|| invalid("Codex disconnected"))?;
            let message: Value = serde_json::from_str(&raw)?;
            if message.get("id").is_some() {
                if message.get("method").is_some() {
                    self.send(json!({"id":message["id"],"error":{"code":-32601,"message":"interactive requests are disabled"}}))?;
                    println!("Declined unsupported Codex request");
                    continue;
                }
                if message["id"] != id || turn.is_some() {
                    return Err(invalid("unexpected Codex response ID"));
                }
                if let Some(error) = message.get("error") {
                    display(
                        error["message"]
                            .as_str()
                            .unwrap_or("Codex rejected the request"),
                    );
                    return Err(invalid("Codex request failed"));
                }
                let reply = &message["result"];
                if !reply.is_object() {
                    return Err(invalid("missing Codex response"));
                }
                if id <= 2 {
                    return Ok(reply.clone());
                }
                turn = Some(
                    reply["turn"]["id"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| invalid("missing Codex turn"))?
                        .to_owned(),
                );
                continue;
            }
            let method = message["method"]
                .as_str()
                .ok_or_else(|| invalid("missing Codex method"))?;
            if !matches!(
                method,
                "item/started" | "item/completed" | "turn/started" | "turn/completed"
            ) {
                continue;
            }
            let params = &message["params"];
            let event_turn = if method.starts_with("turn/") {
                &params["turn"]["id"]
            } else {
                &params["turnId"]
            };
            if turn.is_none()
                || params["threadId"] != self.thread
                || event_turn.as_str() != turn.as_deref()
            {
                return Err(invalid("unexpected Codex thread or turn"));
            }
            if !stopped {
                match self
                    .impact
                    .event(&message, |path| snapshot(&self.root, path))
                {
                    Ok(0) => {}
                    Ok(count) => println!("Verified edits in {count} file(s)"),
                    Err(error) => {
                        stopped = true;
                        println!(
                            "Tracking stopped: {error:?}. Use :track PATH before the next edit for an early baseline."
                        );
                    }
                }
            } else if method == "item/completed" && params["item"]["type"] == "fileChange" {
                println!("File edit unverified. Tracking stopped for this turn.");
            }
            if method == "item/completed" {
                let item = &params["item"];
                if item["type"] == "agentMessage" {
                    display(
                        item["text"]
                            .as_str()
                            .ok_or_else(|| invalid("missing Codex message"))?,
                    );
                } else if item["type"] == "commandExecution" {
                    println!("Command completed. Shell writes are not attributed.")
                }
            }
            if method == "turn/completed" {
                if params["turn"]["status"] != "completed" {
                    display(
                        params["turn"]["error"]["message"]
                            .as_str()
                            .unwrap_or("Codex turn did not complete"),
                    );
                }
                return Ok(Value::Null);
            }
        }
    }
}

#[test]
fn không_bỏ_phím_điều_hướng_trong_nội_dung_dán() {
    for prefix in ["a", "a\n"] {
        let text = format!("\x1b[200~{prefix}\x1b[Db\x1b[201~\n");
        assert!(prompt(&mut text.as_bytes(), true).is_err());
    }
}
