use super::{Failure, Link, Member, Reply, Request, Route, SessionImpactRegistry};
use serde::{Serialize, de::DeserializeOwned};
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const IMPACT_SERVER_VARIABLE: &str = "FLOW_IMPACT_SERVER";
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_FRAME: usize = 24 * 1024 * 1024;

pub(super) fn peer(socket: &UnixStream) -> io::Result<u32> {
    use nix::sys::socket::{getsockopt, sockopt};
    #[cfg(target_os = "macos")]
    let pid = getsockopt(socket, sockopt::LocalPeerPid)?;
    #[cfg(target_os = "linux")]
    let pid = getsockopt(socket, sockopt::PeerCredentials)?.pid();
    u32::try_from(pid).map_err(io::Error::other)
}

pub(super) fn server() -> u32 {
    std::env::var(IMPACT_SERVER_VARIABLE)
        .ok()
        .and_then(|process| process.parse().ok())
        .unwrap_or_default()
}

pub(super) fn authenticate(socket: &UnixStream, expected: u32) -> io::Result<()> {
    if expected == 0 || peer(socket)? != expected {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unexpected impact peer",
        ));
    }
    socket.set_write_timeout(Some(TIMEOUT))
}

pub(super) fn send(socket: &mut UnixStream, message: &impl Serialize) -> io::Result<()> {
    send_limit(socket, message, MAX_FRAME)
}

pub(super) fn send_limit(
    socket: &mut UnixStream,
    message: &impl Serialize,
    limit: usize,
) -> io::Result<()> {
    let bytes = serde_json::to_vec(message)?;
    if bytes.len() > limit {
        return Err(io::Error::other("impact message too large"));
    }
    socket.write_all(&(bytes.len() as u32).to_be_bytes())?;
    socket.write_all(&bytes)
}

fn read<T: DeserializeOwned>(socket: &mut UnixStream) -> io::Result<T> {
    read_limit(socket, MAX_FRAME)
}

pub(super) fn read_limit<T: DeserializeOwned>(
    socket: &mut UnixStream,
    limit: usize,
) -> io::Result<T> {
    let mut header = [0; 4];
    socket.read_exact(&mut header)?;
    let size = u32::from_be_bytes(header) as usize;
    if size > limit {
        return Err(io::Error::other("impact message too large"));
    }
    let mut bytes = vec![0; size];
    socket.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub(crate) struct Listener {
    pub(super) socket: UnixListener,
    path: PathBuf,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Listener {
    pub(crate) fn bind(folder: &Path) -> io::Result<Self> {
        let path = folder.join("impact");
        let socket = UnixListener::bind(&path)?;
        Ok(Self { socket, path })
    }

    pub(crate) fn serve(
        self,
        registry: &SessionImpactRegistry,
        session: u64,
        root: &Path,
        pid: u32,
    ) -> io::Result<()> {
        let member = registry.member(session, root)?;
        self.socket.set_nonblocking(true)?;
        thread::Builder::new()
            .name(format!("impact-{session}"))
            .spawn(move || {
                if let Err(error) = self.accept(member, pid)
                    && !matches!(
                        error.kind(),
                        io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset
                    )
                {
                    eprintln!("impact channel {session} stopped: {error}");
                }
            })?;
        Ok(())
    }

    fn accept(self, mut member: Member, pid: u32) -> io::Result<()> {
        let deadline = Instant::now() + TIMEOUT;
        let mut socket = loop {
            if Instant::now() >= deadline {
                return Err(io::Error::other("impact handshake timed out"));
            }
            match self.socket.accept() {
                Ok((client, _)) => {
                    if authenticate(&client, pid).is_ok() {
                        break client;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10))
                }
                Err(error) => return Err(error),
            }
        };
        drop(self);
        socket.set_nonblocking(false)?;
        send(&mut socket, &member.root)?;
        loop {
            let message = read(&mut socket)?;
            let reply = member.handle(message);
            send(&mut socket, &reply)?;
        }
    }
}

pub(super) struct Connection(Option<UnixStream>);

impl Link {
    pub(crate) fn connect(root: &Path, folder: &Path) -> io::Result<Self> {
        let mut socket = UnixStream::connect(folder.join("impact"))?;
        authenticate(&socket, server())?;
        socket.set_read_timeout(Some(TIMEOUT))?;
        let expected: PathBuf = read(&mut socket)?;
        if expected != root {
            return Err(io::Error::other("impact root mismatch"));
        }
        Ok(Self::new(expected, Route::Remote(Connection(Some(socket)))))
    }
}

impl Connection {
    pub(super) fn exchange(&mut self, request: Request) -> Result<Reply, Failure> {
        let socket = self.0.as_mut().ok_or(Failure::Unverified)?;
        match send(socket, &request).and_then(|()| read(socket)) {
            Ok(reply) => reply,
            Err(_) => {
                self.0 = None;
                Err(Failure::Unverified)
            }
        }
    }
}
