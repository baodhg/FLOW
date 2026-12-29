use crate::host::{HOST_SOCKET_VARIABLE, unready};
use crate::wire::{Claimed, Request, VERSION, check_same_user, read_reply, receive, send};
use crate::{TerminalError, lock_error};
use serde::de::DeserializeOwned;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{SocketAddr, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const OWNER_ONLY: u32 = 0o700;
const READY_WITHIN: Duration = Duration::from_secs(15);
const MAX_IDLE: usize = 32;
const NAME_CHARACTERS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

pub(crate) struct HostPlace {
    folder: PathBuf,
    start: Mutex<Command>,
    current: Mutex<Option<Arc<Client>>>,
}

pub(crate) struct Client {
    socket: PathBuf,
    process: u32,
    idle: Mutex<Vec<UnixStream>>,
    is_gone: AtomicBool,
    _claim: UnixStream,
}

impl HostPlace {
    pub(crate) fn new(folder: PathBuf, start: Command) -> Self {
        Self {
            folder,
            start: Mutex::new(start),
            current: Mutex::new(None),
        }
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    pub(crate) fn current(&self) -> Option<Arc<Client>> {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|client| !client.is_gone())
    }

    pub(crate) fn client(&self) -> Result<Arc<Client>, TerminalError> {
        let mut current = self.current.lock().map_err(lock_error)?;
        if let Some(client) = current.as_ref().filter(|client| client.answers()) {
            return Ok(Arc::clone(client));
        }
        let client = Arc::new(self.launch().map_err(|error| {
            TerminalError(format!("cannot start the terminal session host: {error}"))
        })?);
        *current = Some(Arc::clone(&client));
        Ok(client)
    }

    fn launch(&self) -> Result<Client, TerminalError> {
        prepare(&self.folder)?;
        let socket = self.folder.join(unique_name());
        SocketAddr::from_pathname(unready(&socket)).map_err(|error| {
            TerminalError(format!(
                "{} cannot hold a socket: {error}",
                self.folder.display()
            ))
        })?;
        let mut child = self
            .start
            .lock()
            .map_err(lock_error)?
            .env(HOST_SOCKET_VARIABLE, &socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .process_group(0)
            .spawn()?;
        let deadline = Instant::now() + READY_WITHIN;
        let claim = loop {
            match UnixStream::connect(&socket) {
                Ok(stream) => break stream,
                Err(error) if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(TerminalError(format!("it is not ready: {error}")));
                }
                Err(_) => {}
            }
            if let Some(status) = child.try_wait()? {
                return Err(TerminalError(format!("it ended at once with {status}")));
            }
            thread::sleep(Duration::from_millis(5));
        };
        thread::spawn(move || child.wait());
        Client::claim(socket, claim)
    }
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
    fn claim(socket: PathBuf, mut stream: UnixStream) -> Result<Self, TerminalError> {
        check_same_user(&stream)?;
        stream.set_read_timeout(Some(READY_WITHIN))?;
        send(&mut stream, &Request::Claim { version: VERSION }, &[])?;
        let claimed = read_reply::<Claimed>(&receive(&mut stream)?.0)?;
        Ok(Self {
            socket,
            process: claimed.process,
            idle: Mutex::default(),
            is_gone: AtomicBool::new(false),
            _claim: stream,
        })
    }

    pub(crate) fn process(&self) -> u32 {
        self.process
    }

    pub(crate) fn is_gone(&self) -> bool {
        self.is_gone.load(Ordering::Acquire)
    }

    fn answers(&self) -> bool {
        !self.is_gone()
            && self
                .connect()
                .inspect_err(|_| self.is_gone.store(true, Ordering::Release))
                .is_ok()
    }

    pub(crate) fn ask<T: DeserializeOwned>(&self, request: &Request) -> Result<T, TerminalError> {
        self.exchange(request, &[]).map(|(value, _)| value)
    }

    pub(crate) fn exchange<T: DeserializeOwned>(
        &self,
        request: &Request,
        payload: &[u8],
    ) -> Result<(T, Vec<u8>), TerminalError> {
        let (header, payload) = self.transfer(request, payload).map_err(|error| {
            if !matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::InvalidData
            ) {
                self.is_gone.store(true, Ordering::Release);
            }
            TerminalError(format!("the terminal session host did not answer: {error}"))
        })?;
        Ok((read_reply(&header)?, payload))
    }

    fn transfer(&self, request: &Request, payload: &[u8]) -> io::Result<(Vec<u8>, Vec<u8>)> {
        if self.is_gone() {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "it is no longer running",
            ));
        }
        let kept = self.idle().pop();
        let mut stream = match kept {
            Some(stream) => stream,
            None => self.connect()?,
        };
        let time_limit = request.time_limit();
        if time_limit.is_some() {
            stream.set_read_timeout(time_limit)?;
        }
        send(&mut stream, request, payload)?;
        let answer = receive(&mut stream)?;
        let mut idle = self.idle();
        if time_limit.is_none() && idle.len() < MAX_IDLE {
            idle.push(stream);
        }
        Ok(answer)
    }

    fn connect(&self) -> io::Result<UnixStream> {
        let stream = UnixStream::connect(&self.socket)?;
        check_same_user(&stream)?;
        Ok(stream)
    }

    fn idle(&self) -> std::sync::MutexGuard<'_, Vec<UnixStream>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
