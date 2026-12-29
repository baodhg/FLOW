use crate::wire::{
    Activity, Claimed, Ending, Reply, Request, VERSION, check_same_user, read_environment, receive,
    send,
};
use crate::{Supervisor, TerminalError};
use serde::Serialize;
use serde_json::Value;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

pub const HOST_SOCKET_VARIABLE: &str = "FLOW_SESSION_HOST_SOCKET";
const CLAIMED_WITHIN: Duration = Duration::from_secs(30);

enum Change {
    Claimed,
    Left,
}

type Service = dyn Fn(&Supervisor, Value) -> Result<Value, TerminalError> + Send + Sync;

struct Host {
    service: Box<Service>,
    supervisor: Supervisor,
    is_claimed: AtomicBool,
    changes: Sender<Change>,
}

type Answer = Result<(Value, Vec<u8>), TerminalError>;

pub fn host_sessions(
    supervisor: Supervisor,
    service: impl Fn(&Supervisor, Value) -> Result<Value, TerminalError> + Send + Sync + 'static,
) -> Result<(), TerminalError> {
    let socket = std::env::var_os(HOST_SOCKET_VARIABLE)
        .map(PathBuf::from)
        .ok_or_else(|| TerminalError(format!("{HOST_SOCKET_VARIABLE} is not set")))?;
    let listener = publish(&socket).map_err(|error| {
        TerminalError(format!("cannot listen at {}: {error}", socket.display()))
    })?;
    let (changes, changed) = channel();
    let host = Arc::new(Host {
        service: Box::new(service),
        supervisor,
        is_claimed: AtomicBool::new(false),
        changes,
    });
    let serving = Arc::clone(&host);
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let host = Arc::clone(&serving);
                    thread::spawn(move || host.serve(stream));
                }
                Err(error) => {
                    eprintln!("the session host cannot accept a connection: {error}");
                    thread::sleep(Duration::from_millis(100));
                }
            }
        }
    });
    let mut wait = changed.recv_timeout(CLAIMED_WITHIN).ok();
    while let Some(Change::Claimed) = wait {
        wait = changed.recv().ok();
    }
    let removed = fs::remove_file(&socket);
    host.supervisor.close_all()?;
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn publish(socket: &Path) -> io::Result<UnixListener> {
    let unready = unready(socket);
    let listener = UnixListener::bind(&unready)?;
    fs::rename(&unready, socket)?;
    Ok(listener)
}

pub(crate) fn unready(socket: &Path) -> PathBuf {
    let mut name = OsString::from(".");
    name.push(socket.file_name().unwrap_or_default());
    socket.with_file_name(name)
}

impl Host {
    fn serve(&self, mut stream: UnixStream) {
        if let Err(error) = check_same_user(&stream) {
            eprintln!("the session host refused a connection: {error}");
            return;
        }
        let mut holds_claim = false;
        while let Ok((header, payload)) = receive(&mut stream) {
            let answer = match serde_json::from_slice(&header) {
                Ok(Request::Claim { version }) => self.claim(version, &mut holds_claim),
                Ok(request) => self.answer(request, payload),
                Err(error) => Err(TerminalError(format!(
                    "the session host does not know this request: {error}"
                ))),
            };
            let (reply, payload) = match answer {
                Ok((value, payload)) => (Reply::Value(value), payload),
                Err(error) => (Reply::Error(error.to_string()), Vec::new()),
            };
            if send(&mut stream, &reply, &payload).is_err() {
                break;
            }
        }
        if holds_claim {
            self.is_claimed.store(false, Ordering::Release);
            let _ = self.changes.send(Change::Left);
        }
    }

    fn claim(&self, version: u32, holds_claim: &mut bool) -> Answer {
        if version != VERSION {
            return Err(TerminalError(format!(
                "the session host speaks version {VERSION}, not {version}"
            )));
        }
        if self.is_claimed.swap(true, Ordering::AcqRel) {
            return Err(TerminalError(
                "another FLOW Desk already uses this session host".into(),
            ));
        }
        *holds_claim = true;
        let _ = self.changes.send(Change::Claimed);
        value(Claimed {
            version: VERSION,
            process: std::process::id(),
        })
    }

    fn ending(&self, id: u64) -> Answer {
        let terminal = self.supervisor.terminal(id)?;
        let copy = terminal.output_copy();
        let (ending, _) = value(Ending {
            status: terminal.try_exit_status()?,
            left_out_of_copy: copy.discarded,
        })?;
        Ok((ending, copy.bytes))
    }

    fn answer(&self, request: Request, payload: Vec<u8>) -> Answer {
        let terminal = |id| self.supervisor.terminal(id);
        match request {
            Request::Claim { .. } => Err(TerminalError("the claim is out of place".into())),
            Request::Open { config } => value(
                self.supervisor
                    .open(config.over(read_environment(&payload)))?
                    .id(),
            ),
            Request::Close { id } => value(self.supervisor.close(id)?),
            Request::Ending { id } => self.ending(id),
            Request::Stop { id } => value(terminal(id)?.close()?),
            Request::Write { id } => value(terminal(id)?.write_all(&payload)?),
            Request::Resize { id, rows, columns } => value(terminal(id)?.resize(rows, columns)?),
            Request::NextOutput { id, wait_ms } => {
                let output = terminal(id)?.next_output(Duration::from_millis(wait_ms))?;
                Ok((output.is_some().into(), output.unwrap_or_default()))
            }
            Request::OutputCopy { id } => {
                let copy = terminal(id)?.output_copy();
                Ok((copy.discarded.into(), copy.bytes))
            }
            Request::OutputActivity { id } => {
                value(terminal(id)?.output_activity().map(|activity| Activity {
                    quiet_ms: activity.quiet_for.as_millis() as u64,
                    closed: activity.closed,
                }))
            }
            Request::DiscardedBytes { id } => value(terminal(id)?.discarded_bytes()),
            Request::Rewind { id } => value(terminal(id)?.rewind()?),
            Request::AskToRedraw { id } => value(terminal(id)?.ask_to_redraw()?),
            Request::ExitStatus { id } => value(terminal(id)?.try_exit_status()?),
            Request::ProcessId { id } => value(terminal(id)?.process_id()?),
            Request::ForegroundGroup { id } => value(terminal(id)?.foreground_group()?),
            Request::ForegroundProcess { id } => value(terminal(id)?.foreground_process()?),
            Request::Service { request } => value((self.service)(&self.supervisor, request)?),
        }
    }
}

fn value(value: impl Serialize) -> Answer {
    serde_json::to_value(value)
        .map(|value| (value, Vec::new()))
        .map_err(|error| TerminalError(format!("the session host cannot answer: {error}")))
}
