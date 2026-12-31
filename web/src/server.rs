use std::fs;
use std::io::{self, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::door::Door;
use crate::outbox::{Frames, Outbox, PageId, heartbeat};
use crate::request::{Refusal, Request};

const HEARTBEAT: Duration = Duration::from_secs(1);
const IDLE_CONNECTION: Duration = Duration::from_secs(60);
const PARTING: Duration = Duration::from_secs(1);
const LONGEST_PARTING: u64 = 1024 * 1024;
pub const MOST_CONNECTIONS: usize = 64;
const SLICE: usize = 64 * 1024;
const COMMAND_HEADER: &str = "x-flow-command";
const CALL_HEADER: &str = "x-flow-call";
const PAGE_HEADER: &str = "x-flow-page";
const NEW_PAGE: &str = "new";

pub trait Core: Send + Sync + 'static {
    fn call(&self, page: PageId, command: String, input: Value, call: u32);
    fn code_used(&self);
    fn page_opened(&self);
    fn page_left(&self);
}

pub struct Server<C> {
    pub core: C,
    pub door: Arc<Door>,
    pub outbox: Arc<Outbox>,
    pub ui: PathBuf,
    pub policy: String,
    pub patience: Duration,
    pub stall: Duration,
}

impl<C: Core> Server<C> {
    pub fn serve(self, listener: TcpListener) {
        let server = Arc::new(self);
        for mut connection in listener.incoming().flatten() {
            if Arc::strong_count(&server) > MOST_CONNECTIONS {
                let _ = server.reply(
                    &mut connection,
                    "503 Service Unavailable",
                    "text/plain",
                    b"",
                );
                continue;
            }
            let server = Arc::clone(&server);
            thread::spawn(move || server.converse(connection));
        }
    }

    fn converse(&self, mut connection: TcpStream) {
        let _ = connection.set_read_timeout(Some(IDLE_CONNECTION));
        let _ = connection.set_nodelay(true);
        let Ok(reading) = connection.try_clone() else {
            return;
        };
        let mut reading = BufReader::new(reading);
        loop {
            let request = match Request::read(&mut reading) {
                Ok(Some(request)) => request,
                Ok(None) => return,
                Err(refusal) => {
                    let _ = self.reply(&mut connection, refusal.status(), "text/plain", b"");
                    let _ = connection.shutdown(Shutdown::Write);
                    let _ = connection.set_read_timeout(Some(PARTING));
                    let _ = io::copy(&mut reading.take(LONGEST_PARTING), &mut io::sink());
                    return;
                }
            };
            if (request.method.as_str(), request.path.as_str()) == ("POST", "/api/stream") {
                match self.seat(&request) {
                    Ok((page, frames)) => self.stream(connection, page, frames),
                    Err(refusal) => {
                        let _ = self.reply(&mut connection, refusal.status(), "text/plain", b"");
                    }
                }
                return;
            }
            let sent = match self.answer(&request) {
                Ok((kind, body)) => self.reply(&mut connection, "200 OK", kind, &body),
                Err(refusal) => self.reply(&mut connection, refusal.status(), "text/plain", b""),
            };
            if sent.is_err() {
                return;
            }
        }
    }

    fn admit(&self, request: &Request) -> Result<(), Refusal> {
        self.door.admit_host(request)?;
        self.door.admit_origin(request)?;
        self.door.admit_session(request)
    }

    fn seat(&self, request: &Request) -> Result<(PageId, Frames), Refusal> {
        self.admit(request)?;
        let claim = request.header(PAGE_HEADER).ok_or(Refusal::Malformed)?;
        let _handover = self.outbox.handover();
        let seated = if claim == NEW_PAGE {
            self.outbox.open()
        } else {
            self.outbox.reopen(claim).ok_or(Refusal::Replaced)?
        };
        self.core.page_opened();
        Ok(seated)
    }

    fn answer(&self, request: &Request) -> Result<(&'static str, Vec<u8>), Refusal> {
        self.door.admit_host(request)?;
        match (request.method.as_str(), request.path.as_str()) {
            ("POST", "/api/enter") => {
                self.door.admit_origin(request)?;
                let session = self.door.redeem(&request.body)?;
                self.core.code_used();
                Ok(("text/plain", session.into_bytes()))
            }
            ("POST", "/api/invoke") => {
                self.admit(request)?;
                let name = request.header(PAGE_HEADER).ok_or(Refusal::Malformed)?;
                let page = self
                    .outbox
                    .holder()
                    .filter(|page| page.to_string() == name)
                    .ok_or(Refusal::Replaced)?;
                let command = request.header(COMMAND_HEADER).ok_or(Refusal::Malformed)?;
                let call = request
                    .header(CALL_HEADER)
                    .and_then(|call| call.parse().ok())
                    .ok_or(Refusal::Malformed)?;
                let input =
                    serde_json::from_slice(&request.body).map_err(|_| Refusal::Malformed)?;
                self.core.call(page, command.to_owned(), input, call);
                Ok(("text/plain", Vec::new()))
            }
            ("POST", "/api/return") => {
                self.admit(request)?;
                let name = request.header(PAGE_HEADER).ok_or(Refusal::Malformed)?;
                if !self.outbox.admits(name) {
                    return Err(Refusal::Replaced);
                }
                Ok(("text/plain", Vec::new()))
            }
            ("GET", path) => self.file(path),
            _ => Err(Refusal::Missing),
        }
    }

    fn file(&self, path: &str) -> Result<(&'static str, Vec<u8>), Refusal> {
        let path = path.split('?').next().unwrap_or_default();
        let name = match path.trim_start_matches('/') {
            "" => "index.html",
            name => name,
        };
        let name = Path::new(name);
        let is_plain = name
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        if !is_plain {
            return Err(Refusal::Missing);
        }
        let kind = match name.extension().and_then(|extension| extension.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("js") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("woff2") => "font/woff2",
            Some("map") => "application/json",
            _ => "text/plain; charset=utf-8",
        };
        let body = fs::read(self.ui.join(name)).map_err(|_| Refusal::Missing)?;
        Ok((kind, body))
    }

    fn stream(&self, mut connection: TcpStream, page: PageId, frames: Frames) {
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\nX-Flow-Page: {page}\r\nX-Flow-Channels: {}\r\n{}\r\n",
            page.first_channel(),
            self.protections()
        );
        let mut sent = self.write(&mut connection, head.as_bytes());
        while sent.is_ok() {
            sent = match frames.next(HEARTBEAT) {
                Ok(batch) => {
                    let sent = self.write(&mut connection, &batch);
                    if sent.is_ok() {
                        frames.delivered(batch.len());
                    }
                    sent
                }
                Err(RecvTimeoutError::Timeout) => self.write(&mut connection, &heartbeat()),
                Err(RecvTimeoutError::Disconnected) => break,
            };
        }
        self.outbox.close(page);
        if sent.is_err_and(|error| error.kind() == ErrorKind::TimedOut) {
            let unread = frames.unread();
            eprintln!(
                "the browser stopped reading with {unread} bytes unread; FLOW disconnects it"
            );
        }
        drop(frames);
        drop(connection);
        thread::sleep(self.patience);
        let _handover = self.outbox.handover();
        if self.outbox.give_up(page) {
            self.core.page_left();
        }
    }

    fn reply(
        &self,
        connection: &mut TcpStream,
        status: &str,
        kind: &str,
        body: &[u8],
    ) -> io::Result<()> {
        let mut answer = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{}\r\n",
            body.len(),
            self.protections()
        )
        .into_bytes();
        answer.extend(body);
        self.write(connection, &answer)
    }

    fn write(&self, connection: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
        for slice in bytes.chunks(SLICE) {
            let begun = Instant::now();
            let mut rest = slice;
            while !rest.is_empty() {
                let left = self.stall.saturating_sub(begun.elapsed());
                if left.is_zero() {
                    return Err(ErrorKind::TimedOut.into());
                }
                connection.set_write_timeout(Some(left))?;
                match connection.write(rest) {
                    Ok(0) => return Err(ErrorKind::WriteZero.into()),
                    Ok(written) => rest = &rest[written..],
                    Err(error) if is_worth_another_look(&error) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(())
    }

    fn protections(&self) -> String {
        format!(
            "Content-Security-Policy: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nCross-Origin-Opener-Policy: same-origin\r\n",
            self.policy
        )
    }
}

fn is_worth_another_look(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::Interrupted | ErrorKind::WouldBlock | ErrorKind::TimedOut
    )
}
