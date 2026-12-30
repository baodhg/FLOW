use std::fs;
use std::io::{self, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::door::Door;
use crate::outbox::{Outbox, heartbeat};
use crate::request::{Refusal, Request};

const HEARTBEAT: Duration = Duration::from_secs(1);
const IDLE_CONNECTION: Duration = Duration::from_secs(60);
const PARTING: Duration = Duration::from_secs(1);
const LONGEST_PARTING: u64 = 1024 * 1024;
const COMMAND_HEADER: &str = "x-flow-command";
const CALL_HEADER: &str = "x-flow-call";

pub trait Core: Send + Sync + 'static {
    fn call(&self, command: String, input: Value, call: u32);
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
}

impl<C: Core> Server<C> {
    pub fn serve(self, listener: TcpListener) {
        let server = Arc::new(self);
        for connection in listener.incoming().flatten() {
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
                match self.admit(&request) {
                    Ok(()) => return self.stream(connection),
                    Err(refusal) => {
                        let _ = self.reply(&mut connection, refusal.status(), "text/plain", b"");
                        return;
                    }
                }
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
                let command = request.header(COMMAND_HEADER).ok_or(Refusal::Malformed)?;
                let call = request
                    .header(CALL_HEADER)
                    .and_then(|call| call.parse().ok())
                    .ok_or(Refusal::Malformed)?;
                let input =
                    serde_json::from_slice(&request.body).map_err(|_| Refusal::Malformed)?;
                self.core.call(command.to_owned(), input, call);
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

    fn stream(&self, mut connection: TcpStream) {
        self.core.page_opened();
        let (turn, frames) = self.outbox.open();
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n{}\r\n",
            self.protections()
        );
        let mut sent = connection.write_all(head.as_bytes());
        while sent.is_ok() {
            sent = match frames.recv_timeout(HEARTBEAT) {
                Ok(first) => {
                    let mut waiting = first;
                    frames.try_iter().for_each(|frame| waiting.extend(frame));
                    connection.write_all(&waiting)
                }
                Err(RecvTimeoutError::Timeout) => connection.write_all(&heartbeat()),
                Err(RecvTimeoutError::Disconnected) => break,
            };
        }
        self.outbox.close(turn);
        drop(connection);
        thread::sleep(self.patience);
        if self.outbox.is_unread_since(turn) {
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
        connection.write_all(&answer)
    }

    fn protections(&self) -> String {
        format!(
            "Content-Security-Policy: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nCross-Origin-Opener-Policy: same-origin\r\n",
            self.policy
        )
    }
}
