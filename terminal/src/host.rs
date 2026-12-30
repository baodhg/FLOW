use crate::wire::{
    Activity, Asked, Claimed, Ending, Listed, Reply, Request, VERSION, check_same_user,
    is_closed_by_peer, read_environment, receive, send,
};
use crate::{Supervisor, TerminalConfig, TerminalError, TerminalExitStatus};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard};
use std::thread;
use std::time::{Duration, Instant};

pub const HOST_SOCKET_VARIABLE: &str = "FLOW_SESSION_HOST_SOCKET";
const CLAIMED_WITHIN: Duration = Duration::from_secs(30);
const OBSERVED_EVERY: Duration = Duration::from_secs(1);
const TAKEOVER_WAITS_AT_MOST: Duration = Duration::from_millis(300);
const RELEASE_CHECKED_EVERY: Duration = Duration::from_millis(2);

enum Change {
    Claimed,
    Left,
}

type Service = dyn Fn(&Supervisor, Value) -> Result<Value, TerminalError> + Send + Sync;

struct Host {
    service: Box<Service>,
    supervisor: Supervisor,
    kept: Mutex<BTreeMap<u64, Kept>>,
    is_claimed: AtomicBool,
    holder: Mutex<Option<UnixStream>>,
    claims: RwLock<u64>,
    is_changing_hands: AtomicBool,
    changes: Sender<Change>,
}

struct Kept {
    listed: Listed,
    outlives_its_end: bool,
    is_end_known: bool,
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
        kept: Mutex::default(),
        is_claimed: AtomicBool::new(false),
        holder: Mutex::default(),
        claims: RwLock::default(),
        is_changing_hands: AtomicBool::new(false),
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
    let is_claimed = matches!(changed.recv_timeout(CLAIMED_WITHIN), Ok(Change::Claimed));
    if is_claimed || !host.retire(&socket) {
        while host.outlasts_a_desk(&changed, &socket) {}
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
    fn kept(&self) -> MutexGuard<'_, BTreeMap<u64, Kept>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_running(&self, id: u64) -> bool {
        self.supervisor
            .terminal(id)
            .is_ok_and(|terminal| matches!(terminal.try_exit_status(), Ok(None)))
    }

    fn outlasts_a_desk(&self, changed: &Receiver<Change>, socket: &Path) -> bool {
        while let Ok(change) = changed.recv() {
            if matches!(change, Change::Left) {
                break;
            }
        }
        if !self.has_news() {
            return !self.retire(socket);
        }
        loop {
            match changed.recv_timeout(OBSERVED_EVERY) {
                Ok(Change::Claimed) => return true,
                Ok(Change::Left) => {}
                Err(RecvTimeoutError::Timeout) => {
                    self.drop_ended();
                    if !socket.exists() {
                        return false;
                    }
                    if self.kept().is_empty() {
                        return !self.retire(socket);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    fn has_news(&self) -> bool {
        let (unknown, others): (Vec<_>, Vec<_>) = self
            .kept()
            .iter()
            .map(|(id, kept)| (*id, kept.outlives_its_end && !kept.is_end_known))
            .partition(|(_, is_unknown)| *is_unknown);
        !unknown.is_empty() || others.into_iter().any(|(id, _)| self.is_running(id))
    }

    fn exit_status(&self, id: u64) -> Result<Option<TerminalExitStatus>, TerminalError> {
        self.supervisor.terminal(id)?.try_exit_status()
    }

    fn acknowledge_end(&self, id: u64) -> Result<(), TerminalError> {
        if self.exit_status(id)?.is_some()
            && let Some(kept) = self.kept().get_mut(&id)
        {
            kept.is_end_known = true;
        }
        Ok(())
    }

    fn drop_ended(&self) {
        let passing: Vec<u64> = self
            .kept()
            .iter()
            .filter(|(_, kept)| !kept.outlives_its_end)
            .map(|(id, _)| *id)
            .collect();
        for id in passing.into_iter().filter(|id| !self.is_running(*id)) {
            if let Err(error) = self.close(id) {
                eprintln!("the session host cannot close terminal {id}: {error}");
            }
        }
    }

    fn close(&self, id: u64) -> Result<(), TerminalError> {
        self.kept().remove(&id);
        self.supervisor.close(id)
    }

    fn open(&self, config: TerminalConfig, environment: &[u8]) -> Result<u64, TerminalError> {
        let mut listed = Listed {
            id: 0,
            note: config.note.clone(),
            heading: config.heading.clone(),
        };
        let outlives_its_end = config.outlives_its_end;
        let id = self
            .supervisor
            .open(config.over(read_environment(environment)))?
            .id();
        listed.id = id;
        self.kept().insert(
            id,
            Kept {
                listed,
                outlives_its_end,
                is_end_known: false,
            },
        );
        Ok(id)
    }

    fn note(&self, id: u64, note: Value) -> Result<(), TerminalError> {
        self.kept()
            .get_mut(&id)
            .map(|kept| kept.listed.note = note)
            .ok_or_else(|| TerminalError(format!("terminal {id} is not open")))
    }

    fn serve(&self, mut stream: UnixStream) {
        if let Err(error) = check_same_user(&stream) {
            eprintln!("the session host refused a connection: {error}");
            return;
        }
        let mut holds_claim = false;
        let mut claim = *self.claims.read().unwrap_or_else(PoisonError::into_inner);
        while let Ok((header, payload)) = receive(&mut stream) {
            let answer = match serde_json::from_slice(&header) {
                Ok(Asked {
                    request: Request::Claim { version },
                    ..
                }) => self.claim(version, &stream, &mut claim, &mut holds_claim),
                Ok(Asked {
                    request,
                    claim: named,
                }) => self.answer_holder(request, payload, named.unwrap_or(claim)),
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
            let _ = self.changes.send(Change::Left);
            self.is_claimed.store(false, Ordering::Release);
        }
    }

    fn takes_free_claim(&self, holder: &Option<UnixStream>) -> bool {
        while self.is_claimed.swap(true, Ordering::AcqRel) {
            if !holder.as_ref().is_some_and(is_closed_by_peer) {
                return false;
            }
            thread::sleep(RELEASE_CHECKED_EVERY);
        }
        true
    }

    fn retire(&self, socket: &Path) -> bool {
        let mut holder = self.holder.lock().unwrap_or_else(PoisonError::into_inner);
        let is_free = self.takes_free_claim(&holder);
        if is_free {
            *holder = None;
            let _ = fs::remove_file(socket);
        }
        is_free
    }

    fn take_claim(&self, stream: &UnixStream) -> io::Result<bool> {
        let mut holder = self.holder.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.takes_free_claim(&holder) {
            return Ok(false);
        }
        match stream.try_clone() {
            Ok(stream) => {
                *holder = Some(stream);
                Ok(true)
            }
            Err(error) => {
                self.is_claimed.store(false, Ordering::Release);
                Err(error)
            }
        }
    }

    fn holding(&self, claim: u64) -> Result<RwLockReadGuard<'_, u64>, TerminalError> {
        if !self.is_changing_hands.load(Ordering::Acquire) {
            let claims = self.claims.read().unwrap_or_else(PoisonError::into_inner);
            if *claims == claim {
                return Ok(claims);
            }
        }
        Err(TerminalError("another FLOW Desk took over".into()))
    }

    fn answer_holder(&self, request: Request, payload: Vec<u8>, claim: u64) -> Answer {
        if let Request::NextOutput { id, wait_ms } = request {
            return self.next_output(id, wait_ms, claim);
        }
        let held = self.holding(claim)?;
        let _until_answered = request.ends_before_a_takeover().then_some(held);
        self.answer(request, payload)
    }

    fn next_output(&self, id: u64, wait_ms: u64, claim: u64) -> Answer {
        let ends = Instant::now() + Duration::from_millis(wait_ms);
        loop {
            let held = self.holding(claim)?;
            let left = ends.saturating_duration_since(Instant::now());
            let output = self
                .supervisor
                .terminal(id)?
                .next_output(left.min(TAKEOVER_WAITS_AT_MOST))?;
            drop(held);
            let is_quiet = output.as_ref().is_some_and(Vec::is_empty);
            if !is_quiet || left <= TAKEOVER_WAITS_AT_MOST {
                return Ok((output.is_some().into(), output.unwrap_or_default()));
            }
        }
    }

    fn claim(
        &self,
        version: u32,
        stream: &UnixStream,
        claim: &mut u64,
        holds_claim: &mut bool,
    ) -> Answer {
        let is_held = version == VERSION && self.take_claim(stream)?;
        if is_held {
            *holds_claim = true;
            self.is_changing_hands.store(true, Ordering::Release);
            let mut claims = self.claims.write().unwrap_or_else(PoisonError::into_inner);
            self.is_changing_hands.store(false, Ordering::Release);
            *claims += 1;
            *claim = *claims;
            let _ = self.changes.send(Change::Claimed);
        }
        value(Claimed {
            version: VERSION,
            process: std::process::id(),
            is_held,
            claim: is_held.then_some(*claim),
        })
    }

    fn ending(&self, id: u64) -> Answer {
        let terminal = self.supervisor.terminal(id)?;
        let copy = terminal.output_copy()?;
        let (ending, _) = value(Ending {
            status: self.exit_status(id)?,
            left_out_of_copy: copy.discarded,
        })?;
        Ok((ending, copy.bytes))
    }

    fn answer(&self, request: Request, payload: Vec<u8>) -> Answer {
        let terminal = |id| self.supervisor.terminal(id);
        match request {
            Request::Claim { .. } | Request::NextOutput { .. } => {
                Err(TerminalError("the request is out of place".into()))
            }
            Request::Open { config } => value(self.open(config, &payload)?),
            Request::Close { id } => value(self.close(id)?),
            Request::List => {
                let listed: Vec<_> = self
                    .kept()
                    .values()
                    .map(|kept| kept.listed.clone())
                    .collect();
                value(listed)
            }
            Request::Note { id, note } => value(self.note(id, note)?),
            Request::Ending { id } => self.ending(id),
            Request::Stop { id } => value(terminal(id)?.close()?),
            Request::Write { id } => value(terminal(id)?.write_all(&payload)?),
            Request::Resize { id, rows, columns } => value(terminal(id)?.resize(rows, columns)?),
            Request::OutputCopy { id } => {
                let copy = terminal(id)?.output_copy()?;
                Ok((copy.discarded.into(), copy.bytes))
            }
            Request::OutputActivity { id } => {
                value(terminal(id)?.output_activity().map(|activity| Activity {
                    quiet_ms: activity.quiet_for.as_millis() as u64,
                    closed: activity.closed,
                }))
            }
            Request::DiscardedBytes { id } => value(terminal(id)?.discarded_bytes()?),
            Request::Rewind { id } => value(terminal(id)?.rewind()?),
            Request::AskToRedraw { id } => value(terminal(id)?.ask_to_redraw()?),
            Request::ExitStatus { id } => value(self.exit_status(id)?),
            Request::AcknowledgeEnd { id } => value(self.acknowledge_end(id)?),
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
