mod client;
mod guard;
mod host;
mod hosted;
mod launch;
mod process_tree;
mod session;
mod wire;

pub use guard::guard_sessions;
pub use host::{HOST_SOCKET_VARIABLE, host_sessions};
pub use launch::HostProcess;
pub use process_tree::belongs_to_terminal;

use client::{HostPlace, prepare};
use guard::Guard;
use hosted::HostedTerminal;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use process_tree::{SESSION_VARIABLE, process_name};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use session::{OutputBuffer, Session};
use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt::{Display, Formatter};
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use wire::{Listed, Request, write_environment};

const WRITTEN_AT_ONCE: usize = 1024 * 1024;
const LONGEST_WAIT: Duration = Duration::from_secs(30);
const IDS_APART: u64 = 1_000_000;

static NEXT_ID: LazyLock<AtomicU64> = LazyLock::new(|| {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let apart = RandomState::new().hash_one(std::process::id()) % IDS_APART;
    AtomicU64::new(since.as_micros() as u64 + apart)
});
static OPENING_PTY: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug)]
pub struct TerminalError(String);

impl Display for TerminalError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for TerminalError {}

impl From<io::Error> for TerminalError {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<anyhow::Error> for TerminalError {
    fn from(error: anyhow::Error) -> Self {
        Self(error.to_string())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TerminalExitStatus {
    exit_code: u32,
    signal: Option<String>,
}

impl TerminalExitStatus {
    pub fn exit_code(&self) -> u32 {
        self.exit_code
    }

    pub fn signal(&self) -> Option<&str> {
        self.signal.as_deref()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TerminalConfig {
    directory: PathBuf,
    shell: Option<PathBuf>,
    arguments: Vec<String>,
    environment: Vec<(String, String)>,
    rows: u16,
    columns: u16,
    id: Option<u64>,
    copy_limit: usize,
    heading: String,
    #[serde(default)]
    note: Value,
    #[serde(default)]
    outlives_its_end: bool,
    #[serde(skip)]
    base: Option<Vec<(OsString, OsString)>>,
}

pub fn reserve_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

impl TerminalConfig {
    pub fn new(directory: impl AsRef<Path>) -> Self {
        Self {
            directory: directory.as_ref().to_path_buf(),
            shell: None,
            arguments: Vec::new(),
            environment: Vec::new(),
            rows: 24,
            columns: 80,
            id: None,
            copy_limit: 0,
            heading: String::new(),
            note: Value::Null,
            outlives_its_end: false,
            base: None,
        }
    }

    pub fn reserved(mut self, id: u64) -> Self {
        self.id = Some(id);
        self
    }

    pub fn copying_last(mut self, bytes: usize) -> Self {
        self.copy_limit = bytes;
        self
    }

    pub fn heading(mut self, text: &str) -> Self {
        self.heading = text.to_owned();
        self
    }

    pub fn note(mut self, note: Value) -> Self {
        self.note = note;
        self
    }

    pub fn outliving_its_end(mut self) -> Self {
        self.outlives_its_end = true;
        self
    }

    pub fn shell(mut self, shell: impl Into<PathBuf>) -> Self {
        self.shell = Some(shell.into());
        self
    }

    pub fn program(mut self, program: impl Into<PathBuf>, arguments: &[String]) -> Self {
        self.shell = Some(program.into());
        self.arguments = arguments.to_vec();
        self
    }

    pub fn argument(mut self, argument: impl Into<String>) -> Self {
        self.arguments.push(argument.into());
        self
    }

    pub fn environment(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.environment.push((name.into(), value.into()));
        self
    }

    pub fn size(mut self, rows: u16, columns: u16) -> Self {
        self.rows = rows;
        self.columns = columns;
        self
    }

    pub(crate) fn over(mut self, base: Vec<(OsString, OsString)>) -> Self {
        self.base = Some(base);
        self
    }

    fn with_shell(mut self) -> Self {
        self.shell.get_or_insert_with(default_shell);
        self
    }
}

#[derive(Clone)]
enum Backing {
    Here(Arc<Session>),
    Hosted(Arc<HostedTerminal>),
}

#[derive(Clone)]
pub struct Terminal {
    id: u64,
    backing: Backing,
}

impl Terminal {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn write_all(&self, bytes: &[u8]) -> Result<(), TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.write_all(bytes),
            Backing::Hosted(terminal) => bytes.chunks(WRITTEN_AT_ONCE).try_for_each(|part| {
                terminal
                    .exchange(&Request::Write { id: self.id }, part)
                    .map(|((), _)| ())
            }),
        }
    }

    pub fn read_output(&self, timeout: Duration) -> Result<Vec<u8>, TerminalError> {
        Ok(self.next_output(timeout)?.unwrap_or_default())
    }

    pub fn next_output(&self, timeout: Duration) -> Result<Option<Vec<u8>>, TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.next_output(timeout),
            Backing::Hosted(terminal) => terminal.next_output(timeout.min(LONGEST_WAIT)),
        }
    }

    pub fn read_until(&self, needle: &[u8], timeout: Duration) -> Result<Vec<u8>, TerminalError> {
        let started = Instant::now();
        let mut result = Vec::new();
        while started.elapsed() < timeout {
            result.extend(self.read_output(Duration::from_millis(50))?);
            if result.windows(needle.len()).any(|window| window == needle) {
                return Ok(result);
            }
        }
        Err(TerminalError(format!(
            "timed out waiting for terminal output: {}",
            String::from_utf8_lossy(needle)
        )))
    }

    pub fn resize(&self, rows: u16, columns: u16) -> Result<(), TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.resize(rows, columns),
            Backing::Hosted(terminal) => terminal.ask(&Request::Resize {
                id: self.id,
                rows,
                columns,
            }),
        }
    }

    pub fn close(&self) -> Result<(), TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.stop(),
            Backing::Hosted(terminal) => terminal.stop(),
        }
    }

    pub fn refuses_replaced_desk(&self) -> bool {
        match &self.backing {
            Backing::Here(_) => true,
            Backing::Hosted(terminal) => terminal.refuses_replaced_desk(),
        }
    }

    pub fn process_id(&self) -> Result<u32, TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.process_id(),
            Backing::Hosted(terminal) => terminal.ask(&Request::ProcessId { id: self.id }),
        }
    }

    pub fn foreground_group(&self) -> Result<Option<u32>, TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.foreground_group(),
            Backing::Hosted(terminal) => terminal.ask(&Request::ForegroundGroup { id: self.id }),
        }
    }

    pub fn foreground_process(&self) -> Result<Option<String>, TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.foreground_group()?.map_or(Ok(None), process_name),
            Backing::Hosted(terminal) => terminal.ask(&Request::ForegroundProcess { id: self.id }),
        }
    }

    pub fn discarded_bytes(&self) -> Result<u64, TerminalError> {
        match &self.backing {
            Backing::Here(session) => Ok(session.discarded_bytes()),
            Backing::Hosted(terminal) => terminal.discarded_bytes(),
        }
    }

    pub fn output_copy(&self) -> Result<OutputCopy, TerminalError> {
        match &self.backing {
            Backing::Here(session) => Ok(session.output_copy()),
            Backing::Hosted(terminal) => terminal.output_copy(),
        }
    }

    pub fn rewind(&self) -> Result<bool, TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.rewind(),
            Backing::Hosted(terminal) => terminal.rewind(),
        }
    }

    pub fn ask_to_redraw(&self) -> Result<(), TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.shrink_by_one_row(),
            Backing::Hosted(terminal) => terminal.ask_to_redraw(),
        }
    }

    pub fn quiet_for(&self) -> Duration {
        self.output_activity()
            .map(|activity| activity.quiet_for)
            .unwrap_or_default()
    }

    pub fn output_activity(&self) -> Option<OutputActivity> {
        match &self.backing {
            Backing::Here(session) => session.output_activity(),
            Backing::Hosted(terminal) => terminal.output_activity(),
        }
    }

    pub fn try_exit_status(&self) -> Result<Option<TerminalExitStatus>, TerminalError> {
        match &self.backing {
            Backing::Here(session) => session.try_exit_status(),
            Backing::Hosted(terminal) => terminal.try_exit_status(),
        }
    }

    pub fn acknowledge_end(&self) -> Result<(), TerminalError> {
        match &self.backing {
            Backing::Here(_) => Ok(()),
            Backing::Hosted(terminal) => terminal.acknowledge_end(),
        }
    }
}

enum Place {
    Here {
        capacity: usize,
        guard: Option<Guard>,
    },
    Host(HostPlace),
}

pub struct Adopted {
    pub terminals: Vec<(Terminal, Value)>,
    pub held_by_others: usize,
    pub failures: Vec<TerminalError>,
    pub ended: Vec<SystemTime>,
}

pub struct Supervisor {
    place: Place,
    terminals: Mutex<HashMap<u64, Terminal>>,
}

impl Supervisor {
    pub fn new(scrollback_capacity: usize) -> Self {
        Self {
            place: Place::Here {
                capacity: scrollback_capacity.max(1),
                guard: None,
            },
            terminals: Mutex::new(HashMap::new()),
        }
    }

    pub fn hosted(folder: PathBuf, start: Command) -> Self {
        let start = Mutex::new(start);
        Self::hosted_by(folder, move |socket| {
            launch::as_child(&mut *start.lock().map_err(lock_error)?, socket)
        })
    }

    pub fn hosted_by(
        folder: PathBuf,
        start: impl Fn(&Path) -> Result<Box<dyn HostProcess>, TerminalError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            place: Place::Host(HostPlace::new(folder, Box::new(start))),
            terminals: Mutex::new(HashMap::new()),
        }
    }

    pub fn guarded_by(mut self, command: Command) -> Self {
        if let Place::Here { guard, .. } = &mut self.place {
            *guard = Some(Guard::new(command));
        }
        self
    }

    pub fn host_folder(&self) -> Result<Option<&Path>, TerminalError> {
        match &self.place {
            Place::Here { .. } => Ok(None),
            Place::Host(host) => {
                prepare(host.folder())?;
                Ok(Some(host.folder()))
            }
        }
    }

    pub fn is_hosted(&self) -> bool {
        matches!(self.place, Place::Host(_))
    }

    pub fn ask_host_for(&self, id: u64, request: Value) -> Result<Value, TerminalError> {
        let host = self.hosts()?;
        host.slot_for(id)?.client.ask(&Request::Service { request })
    }

    pub fn has_host_of(&self, id: u64) -> bool {
        self.hosts().is_ok_and(|host| host.slot_of(id).is_some())
    }

    fn hosts(&self) -> Result<&HostPlace, TerminalError> {
        match &self.place {
            Place::Here { .. } => Err(TerminalError("there is no terminal session host".into())),
            Place::Host(host) => Ok(host),
        }
    }

    pub fn ask_host_of(&self, id: u64, request: Value) -> Result<Value, TerminalError> {
        self.hosts()?
            .slot_of(id)
            .ok_or_else(|| TerminalError(format!("terminal {id} has no session host")))?
            .client
            .ask(&Request::Service { request })
    }

    pub fn ask_every_host(&self, request: &Value) -> Result<Vec<Value>, TerminalError> {
        let clients = match &self.place {
            Place::Here { .. } => Vec::new(),
            Place::Host(host) => host.clients(),
        };
        let request = Request::Service {
            request: request.clone(),
        };
        clients.iter().map(|client| client.ask(&request)).collect()
    }

    pub fn adopt(&self) -> Result<Adopted, TerminalError> {
        let found = match &self.place {
            Place::Here { .. } => Default::default(),
            Place::Host(host) => host.adopt()?,
        };
        let mut terminals = Vec::new();
        for (slot, Listed { id, note, heading }) in found.terminals {
            let backing = Backing::Hosted(Arc::new(HostedTerminal::new(id, slot, heading)));
            terminals.push((Terminal { id, backing }, note));
        }
        if let Some(last) = terminals.iter().map(|(terminal, _)| terminal.id).max() {
            NEXT_ID.fetch_max(last + 1, Ordering::Relaxed);
        }
        self.terminals.lock().map_err(lock_error)?.extend(
            terminals
                .iter()
                .map(|(terminal, _)| (terminal.id, terminal.clone())),
        );
        Ok(Adopted {
            terminals,
            held_by_others: found.held_by_others,
            failures: found.failures,
            ended: found.ended,
        })
    }

    pub fn leave(&self) -> Result<(), TerminalError> {
        let Place::Host(host) = &self.place else {
            return self.close_all();
        };
        self.terminals.lock().map_err(lock_error)?.clear();
        host.leave();
        Ok(())
    }

    pub fn note(&self, id: u64, note: Value) -> Result<(), TerminalError> {
        match &self.terminal(id)?.backing {
            Backing::Here(_) => Ok(()),
            Backing::Hosted(terminal) => terminal.ask(&Request::Note { id, note }),
        }
    }

    pub fn host_process(&self) -> Option<u32> {
        match &self.place {
            Place::Here { .. } => None,
            Place::Host(host) => host.clients().first().map(|client| client.process()),
        }
    }

    pub fn terminal(&self, id: u64) -> Result<Terminal, TerminalError> {
        self.terminals
            .lock()
            .map_err(lock_error)?
            .get(&id)
            .cloned()
            .ok_or_else(|| TerminalError(format!("terminal {id} is not open")))
    }

    pub fn close(&self, id: u64) -> Result<(), TerminalError> {
        let terminal = self.terminals.lock().map_err(lock_error)?.remove(&id);
        terminal.map_or(Ok(()), |terminal| self.stop(&terminal))
    }

    pub fn close_all(&self) -> Result<(), TerminalError> {
        let terminals = std::mem::take(&mut *self.terminals.lock().map_err(lock_error)?);
        let mut failure = None;
        thread::scope(|scope| {
            let stopping = terminals
                .values()
                .map(|terminal| scope.spawn(|| self.stop(terminal)))
                .collect::<Vec<_>>();
            for stop in stopping {
                let result = stop
                    .join()
                    .unwrap_or_else(|_| Err(TerminalError("could not stop a terminal".into())));
                retain_first_error(&mut failure, result);
            }
        });
        failure.map_or(Ok(()), |message| Err(TerminalError(message)))
    }

    fn stop(&self, terminal: &Terminal) -> Result<(), TerminalError> {
        match (&terminal.backing, &self.place) {
            (Backing::Hosted(terminal), _) => terminal.close(),
            (Backing::Here(session), Place::Here { guard, .. }) => {
                session.stop()?;
                match guard {
                    Some(guard) => guard.release(session.process_group()),
                    None => Ok(()),
                }
            }
            (Backing::Here(session), Place::Host(_)) => session.stop(),
        }
    }

    pub fn open(&self, config: TerminalConfig) -> Result<Terminal, TerminalError> {
        if !config.directory.is_dir() {
            return Err(TerminalError(format!(
                "terminal directory does not exist: {}",
                config.directory.display()
            )));
        }
        let id = config.id.unwrap_or_else(reserve_id);
        let config = config.reserved(id).with_shell();
        let backing = match &self.place {
            Place::Here { capacity, guard } => {
                Backing::Here(open_here(config, id, *capacity, guard.as_ref())?)
            }
            Place::Host(host) => {
                let slot = host.slot_for(id)?;
                let environment = write_environment(std::env::vars_os());
                let heading = config.heading.clone();
                slot.client
                    .exchange::<u64>(&Request::Open { config }, &environment)
                    .inspect_err(|_| slot.free())?;
                Backing::Hosted(Arc::new(HostedTerminal::new(id, slot, heading)))
            }
        };
        let terminal = Terminal { id, backing };
        self.terminals
            .lock()
            .map_err(lock_error)?
            .insert(id, terminal.clone());
        Ok(terminal)
    }
}

fn open_here(
    config: TerminalConfig,
    id: u64,
    capacity: usize,
    guard: Option<&Guard>,
) -> Result<Arc<Session>, TerminalError> {
    let token = format!("{}-{id}", std::process::id());
    let system = native_pty_system();
    let pair = {
        let _opening = OPENING_PTY.lock().unwrap_or_else(PoisonError::into_inner);
        system.openpty(PtySize {
            rows: config.rows,
            cols: config.columns,
            pixel_width: 0,
            pixel_height: 0,
        })?
    };
    let mut command = CommandBuilder::new(config.shell.unwrap_or_else(default_shell));
    command.args(&config.arguments);
    if let Some(base) = config.base {
        command.env_clear();
        for (name, value) in base {
            command.env(name, value);
        }
    }
    for (name, value) in &config.environment {
        command.env(name, value);
    }
    command.env(SESSION_VARIABLE, &token);
    command.cwd(&config.directory);
    let child = pair.slave.spawn_command(command)?;
    drop(pair.slave);
    let process_group = child
        .process_id()
        .ok_or_else(|| TerminalError("terminal process group is unavailable".into()))?;
    let reader = pair.master.try_clone_reader()?;
    let writer = pair.master.take_writer()?;
    let session = Arc::new(Session::new(
        pair.master,
        child,
        writer,
        OutputBuffer::new(config.heading.into_bytes(), config.copy_limit.min(capacity)),
        capacity,
        process_group,
        token.clone(),
        reader,
    ));
    if let Some(guard) = guard {
        guard.watch(process_group, &token)?;
    }
    Ok(session)
}

fn default_shell() -> PathBuf {
    std::env::var_os("SHELL")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/bin/zsh"))
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        let _ = self.close_all();
        if let Place::Host(host) = &self.place {
            host.leave();
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OutputCopy {
    pub bytes: Vec<u8>,
    pub discarded: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct OutputActivity {
    pub quiet_for: Duration,
    pub closed: bool,
}

fn retain_first_error(failure: &mut Option<String>, result: Result<(), TerminalError>) {
    if let Err(error) = result
        && failure.is_none()
    {
        *failure = Some(error.to_string());
    }
}

fn lock_error<T>(_: T) -> TerminalError {
    TerminalError("terminal state lock was poisoned".into())
}
