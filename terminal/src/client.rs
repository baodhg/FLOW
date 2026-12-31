use crate::TerminalError;
use crate::host::unready;
use crate::launch::HostLauncher;
use crate::wire::{
    Asked, Claimed, Listed, Request, VERSION, check_same_user, is_closed_by_peer, read_reply,
    receive, send,
};
use nix::errno::Errno;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::net::Shutdown;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const OWNER_ONLY: u32 = 0o700;
const READY_WITHIN: Duration = Duration::from_secs(15);
const MAX_IDLE: usize = 32;
const MAX_TERMINALS: usize = 40;
const LAUNCHES: usize = 5;
const TRIED_AGAIN_AFTER: Duration = Duration::from_millis(20);
const NAME_CHARACTERS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

pub(crate) struct HostPlace {
    folder: PathBuf,
    start: Box<HostLauncher>,
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    clients: Vec<Arc<Client>>,
    slots: HashMap<u64, Slot>,
}

#[derive(Clone)]
pub(crate) struct Slot {
    pub(crate) client: Arc<Client>,
    pub(crate) is_taken: Arc<AtomicBool>,
}

impl Slot {
    fn new(client: &Arc<Client>) -> Self {
        Self {
            client: Arc::clone(client),
            is_taken: Arc::new(AtomicBool::new(true)),
        }
    }

    pub(crate) fn free(&self) {
        self.is_taken.store(false, Ordering::Release);
    }
}

impl Held {
    fn has_room(&self, client: &Arc<Client>) -> bool {
        let taken = self.slots.values().filter(|slot| {
            Arc::ptr_eq(&slot.client, client) && slot.is_taken.load(Ordering::Acquire)
        });
        taken.count() < MAX_TERMINALS
    }
}

pub(crate) struct Client {
    socket: PathBuf,
    process: u32,
    number: Option<u64>,
    idle: Mutex<Vec<UnixStream>>,
    is_gone: AtomicBool,
    claim: Mutex<Option<UnixStream>>,
}

#[derive(Default)]
pub(crate) struct Found {
    pub(crate) terminals: Vec<(Slot, Listed)>,
    pub(crate) held_by_others: usize,
    pub(crate) failures: Vec<TerminalError>,
    pub(crate) ended: Vec<SystemTime>,
}

enum Adoption {
    Claimed(Claim, Vec<Listed>),
    Ended(SystemTime),
    Retired,
}

enum Claim {
    Held(Client),
    Taken,
    Version(u32),
}

impl HostPlace {
    pub(crate) fn new(folder: PathBuf, start: Box<HostLauncher>) -> Self {
        Self {
            folder,
            start,
            held: Mutex::default(),
        }
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    fn lock(&self) -> MutexGuard<'_, Held> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.clients.retain(|client| {
            let is_gone = client.is_gone();
            if is_gone {
                client.forget_if_ended();
            }
            !is_gone
        });
        held.slots.retain(|_, slot| !slot.client.is_gone());
        held
    }

    pub(crate) fn clients(&self) -> Vec<Arc<Client>> {
        self.lock().clients.clone()
    }

    pub(crate) fn slot_of(&self, id: u64) -> Option<Slot> {
        self.lock().slots.get(&id).cloned()
    }

    pub(crate) fn slot_for(&self, id: u64) -> Result<Slot, TerminalError> {
        let mut held = self.lock();
        if let Some(slot) = held.slots.get(&id) {
            return Ok(slot.clone());
        }
        let free = held
            .clients
            .iter()
            .filter(|client| client.refuses_replaced_desk())
            .find(|client| held.has_room(client) && client.answers())
            .cloned();
        let client = match free {
            Some(client) => client,
            None => {
                let client = Arc::new(self.launch().map_err(|error| {
                    TerminalError(format!("cannot start the terminal session host: {error}"))
                })?);
                held.clients.push(Arc::clone(&client));
                client
            }
        };
        let slot = Slot::new(&client);
        held.slots.insert(id, slot.clone());
        Ok(slot)
    }

    pub(crate) fn adopt(&self) -> Result<Found, TerminalError> {
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Found::default()),
            Err(error) => return Err(error.into()),
        };
        let mut sockets = Vec::new();
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_socket() && !entry.file_name().as_bytes().starts_with(b".") {
                sockets.push(entry.path());
            }
        }
        sockets.sort();
        let mut held = self.lock();
        let mut found = Found::default();
        for socket in sockets {
            if held.clients.iter().any(|client| client.socket == socket) {
                continue;
            }
            match adopt_at(&socket) {
                Ok(Adoption::Claimed(Claim::Held(client), listed)) => {
                    let client = Arc::new(client);
                    held.clients.push(Arc::clone(&client));
                    for listed in listed {
                        if held.slots.contains_key(&listed.id) {
                            found.failures.push(TerminalError(format!(
                                "terminal {} also runs in another session host, so the copy in {} is not shown",
                                listed.id,
                                socket.display()
                            )));
                            continue;
                        }
                        let slot = Slot::new(&client);
                        held.slots.insert(listed.id, slot.clone());
                        found.terminals.push((slot, listed));
                    }
                }
                Ok(Adoption::Claimed(Claim::Taken, _)) => found.held_by_others += 1,
                Ok(Adoption::Claimed(Claim::Version(version), _)) => {
                    found.held_by_others += 1;
                    found.failures.push(TerminalError(format!(
                        "it speaks version {version} and this FLOW Desk speaks {VERSION}"
                    )));
                }
                Ok(Adoption::Ended(started)) => found.ended.push(started),
                Ok(Adoption::Retired) => {}
                Err(error) => {
                    found.held_by_others += 1;
                    found.failures.push(error);
                }
            }
        }
        Ok(found)
    }

    pub(crate) fn leave(&self) {
        let mut held = self.lock();
        held.slots.clear();
        for client in held.clients.drain(..) {
            client.leave();
        }
    }

    fn launch(&self) -> Result<Client, TerminalError> {
        for _ in 0..LAUNCHES {
            if let Some(client) = self.launch_once()? {
                return Ok(client);
            }
        }
        Err(TerminalError(
            "another FLOW Desk took every session host this one started".into(),
        ))
    }

    fn launch_once(&self) -> Result<Option<Client>, TerminalError> {
        prepare(&self.folder)?;
        let socket = self.folder.join(unique_name());
        SocketAddr::from_pathname(unready(&socket)).map_err(|error| {
            TerminalError(format!(
                "{} cannot hold a socket: {error}",
                self.folder.display()
            ))
        })?;
        let mut process = (self.start)(&socket)?;
        let deadline = Instant::now() + READY_WITHIN;
        let stream = loop {
            match UnixStream::connect(&socket) {
                Ok(stream) => break stream,
                Err(error) if Instant::now() >= deadline => {
                    process.stop();
                    return Err(TerminalError(format!("it is not ready: {error}")));
                }
                Err(_) => {}
            }
            if let Some(reason) = process.ended()? {
                return Err(TerminalError(format!("it ended at once with {reason}")));
            }
            thread::sleep(Duration::from_millis(5));
        };
        process.leave();
        match Client::claim(socket, stream)? {
            Claim::Held(client) => Ok(Some(client)),
            Claim::Taken => Ok(None),
            Claim::Version(version) => Err(TerminalError(format!(
                "it speaks version {version}, not {VERSION}"
            ))),
        }
    }
}

fn adopt_at(socket: &Path) -> Result<Adoption, TerminalError> {
    let stream = match UnixStream::connect(socket) {
        Ok(stream) => stream,
        Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
            let started = fs::symlink_metadata(socket)?.modified()?;
            forget(socket)?;
            return Ok(Adoption::Ended(started));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Adoption::Retired),
        Err(error) => return Err(error.into()),
    };
    let found = claim_and_list(socket, stream);
    let is_retired = !matches!(found, Ok((Claim::Held(_), _))) && !socket.exists();
    if is_retired {
        Ok(Adoption::Retired)
    } else {
        found.map(|(claim, listed)| Adoption::Claimed(claim, listed))
    }
}

fn forget(socket: &Path) -> io::Result<()> {
    fs::remove_file(socket)?;
    let _ = fs::remove_file(socket.with_extension("log"));
    Ok(())
}

fn claim_and_list(
    socket: &Path,
    stream: UnixStream,
) -> Result<(Claim, Vec<Listed>), TerminalError> {
    let claim = Client::claim(socket.to_owned(), stream)?;
    let listed = match &claim {
        Claim::Held(client) => client.ask(&Request::List)?,
        _ => Vec::new(),
    };
    Ok((claim, listed))
}

pub(crate) fn prepare(folder: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(OWNER_ONLY)
        .create(folder)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(OWNER_ONLY))
}

fn unique_name() -> String {
    let mut left = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros();
    let mut name = String::new();
    while left > 0 {
        name.push(char::from(NAME_CHARACTERS[(left % 36) as usize]));
        left /= 36;
    }
    name
}

impl Client {
    fn claim(socket: PathBuf, mut stream: UnixStream) -> Result<Claim, TerminalError> {
        check_same_user(&stream)?;
        send(&mut stream, &Request::Claim { version: VERSION }, &[])?;
        let claimed = read_reply::<Claimed>(&first_answer(&mut stream, READY_WITHIN)?)?;
        if claimed.version != VERSION {
            return Ok(Claim::Version(claimed.version));
        }
        if !claimed.is_held {
            return Ok(Claim::Taken);
        }
        Ok(Claim::Held(Self {
            socket,
            process: claimed.process,
            number: claimed.claim,
            idle: Mutex::default(),
            is_gone: AtomicBool::new(false),
            claim: Mutex::new(Some(stream)),
        }))
    }

    fn leave(&self) {
        self.is_gone.store(true, Ordering::Release);
        self.idle().clear();
        let claim = self
            .claim
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(claim) = claim {
            let _ = claim.shutdown(Shutdown::Both);
        }
    }

    fn forget_if_ended(&self) {
        let connected = UnixStream::connect(&self.socket);
        if connected.is_err_and(|error| error.kind() == io::ErrorKind::ConnectionRefused) {
            let _ = forget(&self.socket);
        }
    }

    pub(crate) fn process(&self) -> u32 {
        self.process
    }

    pub(crate) fn refuses_replaced_desk(&self) -> bool {
        self.number.is_some()
    }

    pub(crate) fn is_gone(&self) -> bool {
        self.is_gone.load(Ordering::Acquire)
    }

    fn answers(&self) -> bool {
        !self.is_gone()
            && match self.connect() {
                Ok(_) => true,
                Err(error) if is_out_of_files(&error) || self.is_refused(&error) => true,
                Err(_) => {
                    self.is_gone.store(true, Ordering::Release);
                    false
                }
            }
    }

    pub(crate) fn ask<T: DeserializeOwned>(&self, request: &Request) -> Result<T, TerminalError> {
        self.exchange(request, &[]).map(|(value, _)| value)
    }

    pub(crate) fn exchange<T: DeserializeOwned>(
        &self,
        request: &Request,
        payload: &[u8],
    ) -> Result<(T, Vec<u8>), TerminalError> {
        let started = Instant::now();
        loop {
            let error = match self.transfer(request, payload) {
                Ok((header, payload)) => return Ok((read_reply(&header)?, payload)),
                Err(error) => error,
            };
            let is_refused = self.is_refused(&error);
            let is_late = request
                .time_limit()
                .is_some_and(|limit| started.elapsed() >= limit);
            if is_refused && request.can_repeat() && !is_late {
                thread::sleep(TRIED_AGAIN_AFTER);
                continue;
            }
            let is_slow = matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::InvalidData
            );
            if !is_refused && !is_slow {
                self.is_gone.store(true, Ordering::Release);
            }
            return Err(TerminalError(format!(
                "the terminal session host did not answer: {error}"
            )));
        }
    }

    fn is_refused(&self, error: &io::Error) -> bool {
        is_cut_off(error) && !self.has_left()
    }

    fn has_left(&self) -> bool {
        self.claim
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_none_or(is_closed_by_peer)
    }

    fn transfer(&self, request: &Request, payload: &[u8]) -> io::Result<(Vec<u8>, Vec<u8>)> {
        let time_limit = request.time_limit();
        let mut stream = self.free_connection(time_limit)?;
        if time_limit.is_some() {
            stream.set_read_timeout(time_limit)?;
        }
        let asked = Asked {
            request,
            claim: self.number,
        };
        send(&mut stream, &asked, payload)?;
        let answer = receive(&mut stream)?;
        let mut idle = self.idle();
        if time_limit.is_none() && idle.len() < MAX_IDLE {
            idle.push(stream);
        }
        Ok(answer)
    }

    fn free_connection(&self, time_limit: Option<Duration>) -> io::Result<UnixStream> {
        let started = Instant::now();
        loop {
            if self.is_gone() {
                return Err(io::Error::new(
                    io::ErrorKind::NotConnected,
                    "it is no longer running",
                ));
            }
            let kept = self.idle().pop();
            match kept.map_or_else(|| self.connect(), Ok) {
                Err(error) if is_out_of_files(&error) => {
                    if time_limit.is_some_and(|limit| started.elapsed() >= limit) {
                        return Err(io::Error::new(io::ErrorKind::TimedOut, error));
                    }
                }
                connected => return connected,
            }
            thread::sleep(TRIED_AGAIN_AFTER);
        }
    }

    fn connect(&self) -> io::Result<UnixStream> {
        let stream = UnixStream::connect(&self.socket)?;
        check_same_user(&stream)?;
        Ok(stream)
    }

    fn idle(&self) -> MutexGuard<'_, Vec<UnixStream>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn first_answer(stream: &mut UnixStream, within: Duration) -> Result<Vec<u8>, TerminalError> {
    stream.set_read_timeout(Some(within))?;
    match receive(stream) {
        Ok((header, _)) => Ok(header),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) =>
        {
            Err(TerminalError(format!(
                "the terminal session host did not answer within {within:?} and may be paused; \
                 quit FLOW and open it again to look for its sessions"
            )))
        }
        Err(error) => Err(error.into()),
    }
}

fn is_cut_off(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
    ) || error.raw_os_error() == Some(Errno::ENOTCONN as i32)
}

fn is_out_of_files(error: &io::Error) -> bool {
    error
        .raw_os_error()
        .is_some_and(|code| matches!(Errno::from_raw(code), Errno::EMFILE | Errno::ENFILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Reply;
    use std::os::unix::net::UnixListener;

    #[test]
    fn tiến_trình_giữ_phiên_cắt_một_kết_nối_thì_hỏi_lại_chứ_không_coi_là_đã_mất() {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("host");
        let listener = UnixListener::bind(&socket).unwrap();
        let host = thread::spawn(move || {
            let mut holder = listener.accept().unwrap().0;
            receive(&mut holder).unwrap();
            let claimed = Claimed {
                version: VERSION,
                process: 9,
                is_held: true,
                claim: Some(1),
            };
            send(&mut holder, &Reply::Value(claimed), &[]).unwrap();
            for _ in 0..3 {
                drop(listener.accept().unwrap());
            }
            let mut asking = listener.accept().unwrap().0;
            receive(&mut asking).unwrap();
            send(&mut asking, &Reply::Value(7), &[]).unwrap();
        });
        let stream = UnixStream::connect(&socket).unwrap();
        let Ok(Claim::Held(client)) = Client::claim(socket, stream) else {
            panic!("the claim was refused");
        };
        assert!(client.ask::<()>(&Request::Write { id: 7 }).is_err());
        assert!(!client.is_gone());
        assert_eq!(client.ask::<u64>(&Request::ProcessId { id: 7 }).unwrap(), 7);
        host.join().unwrap();
        assert!(client.ask::<u64>(&Request::ProcessId { id: 7 }).is_err());
        assert!(client.is_gone());
    }

    #[test]
    fn hệ_điều_hành_báo_kết_nối_vừa_bị_cắt_thì_không_coi_là_tiến_trình_giữ_phiên_đã_mất() {
        for code in [Errno::EPIPE, Errno::ECONNRESET, Errno::ENOTCONN] {
            assert!(
                is_cut_off(&io::Error::from_raw_os_error(code as i32)),
                "{code}"
            );
        }
        assert!(!is_cut_off(&io::Error::from_raw_os_error(
            Errno::ECONNREFUSED as i32
        )));
        assert!(!is_cut_off(&io::Error::new(
            io::ErrorKind::NotConnected,
            "it is no longer running"
        )));
    }

    fn header_after_claiming(claimed: &'static str) -> String {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("host");
        let listener = UnixListener::bind(&socket).unwrap();
        let host = thread::spawn(move || {
            let mut holder = listener.accept().unwrap().0;
            receive(&mut holder).unwrap();
            send(
                &mut holder,
                &serde_json::from_str::<serde_json::Value>(claimed).unwrap(),
                &[],
            )
            .unwrap();
            let mut asking = listener.accept().unwrap().0;
            let (header, _) = receive(&mut asking).unwrap();
            send(&mut asking, &serde_json::json!({ "value": null }), &[]).unwrap();
            String::from_utf8(header).unwrap()
        });
        let stream = UnixStream::connect(&socket).unwrap();
        let Ok(Claim::Held(client)) = Client::claim(socket, stream) else {
            panic!("the claim was refused");
        };
        client.ask::<()>(&Request::Stop { id: 7 }).unwrap();
        host.join().unwrap()
    }

    #[test]
    fn tiến_trình_giữ_phiên_im_lặng_thì_lỗi_nói_đã_chờ_bao_lâu_và_phải_làm_gì() {
        let (mut asking, _silent) = UnixStream::pair().unwrap();
        let error = first_answer(&mut asking, Duration::from_millis(20)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "the terminal session host did not answer within 20ms and may be paused; \
             quit FLOW and open it again to look for its sessions"
        );
    }

    #[test]
    fn mọi_yêu_cầu_mang_số_lượt_giữ_và_bản_cũ_không_cấp_số_thì_không_gửi() {
        assert_eq!(
            header_after_claiming(
                r#"{"value":{"version":1,"process":9,"is_held":true,"claim":4}}"#
            ),
            r#"{"do":"stop","id":7,"claim":4}"#
        );
        assert_eq!(
            header_after_claiming(r#"{"value":{"version":1,"process":9,"is_held":true}}"#),
            r#"{"do":"stop","id":7}"#
        );
    }
}
