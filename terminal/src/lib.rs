mod guard;
mod process_tree;

pub use guard::guard_sessions;
pub use process_tree::belongs_to_terminal;

use guard::Guard;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use process_tree::{ProcessTree, SESSION_VARIABLE, process_name};
use std::collections::{HashMap, VecDeque};
use std::fmt::{Display, Formatter};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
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

#[derive(Clone, Debug, Eq, PartialEq)]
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

#[derive(Clone, Debug)]
pub struct TerminalConfig {
    directory: PathBuf,
    shell: Option<PathBuf>,
    arguments: Vec<String>,
    environment: Vec<(String, String)>,
    rows: u16,
    columns: u16,
    id: Option<u64>,
    copy_limit: usize,
    heading: Vec<u8>,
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
            heading: Vec::new(),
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
        self.heading = text.as_bytes().to_vec();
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
}

#[derive(Clone)]
pub struct Terminal {
    id: u64,
    session: Arc<Session>,
}

impl Terminal {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn write_all(&self, bytes: &[u8]) -> Result<(), TerminalError> {
        let mut writer = self.session.writer.lock().map_err(lock_error)?;
        let output = writer
            .as_mut()
            .ok_or_else(|| TerminalError("terminal is closed".into()))?;
        output.write_all(bytes)?;
        output.flush()?;
        Ok(())
    }

    pub fn read_output(&self, timeout: Duration) -> Result<Vec<u8>, TerminalError> {
        Ok(self.session.next_output(timeout)?.unwrap_or_default())
    }

    pub fn next_output(&self, timeout: Duration) -> Result<Option<Vec<u8>>, TerminalError> {
        self.session.next_output(timeout)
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
        self.session.resize(rows, columns)
    }

    pub fn close(&self) -> Result<(), TerminalError> {
        self.session.stop()
    }

    pub fn process_id(&self) -> Result<u32, TerminalError> {
        self.session.process_id()
    }

    pub fn foreground_group(&self) -> Result<Option<u32>, TerminalError> {
        self.session.foreground_group()
    }

    pub fn foreground_process(&self) -> Result<Option<String>, TerminalError> {
        self.foreground_group()?.map_or(Ok(None), process_name)
    }

    pub fn discarded_bytes(&self) -> u64 {
        self.session.discarded_bytes()
    }

    pub fn output_copy(&self) -> OutputCopy {
        self.session.output_copy()
    }

    pub fn rewind(&self) -> Result<bool, TerminalError> {
        self.session.rewind()
    }

    pub fn ask_to_redraw(&self) -> Result<(), TerminalError> {
        self.session.shrink_by_one_row()
    }

    pub fn quiet_for(&self) -> Duration {
        self.output_activity()
            .map(|activity| activity.quiet_for)
            .unwrap_or_default()
    }

    pub fn output_activity(&self) -> Option<OutputActivity> {
        self.session.output_activity()
    }

    pub fn try_exit_status(&self) -> Result<Option<TerminalExitStatus>, TerminalError> {
        self.session.try_exit_status()
    }
}

pub struct Supervisor {
    capacity: usize,
    terminals: Mutex<HashMap<u64, Arc<Session>>>,
    guard: Option<Guard>,
}

impl Supervisor {
    pub fn new(scrollback_capacity: usize) -> Self {
        Self {
            capacity: scrollback_capacity.max(1),
            terminals: Mutex::new(HashMap::new()),
            guard: None,
        }
    }

    pub fn guarded_by(mut self, command: Command) -> Self {
        self.guard = Some(Guard::new(command));
        self
    }

    pub fn terminal(&self, id: u64) -> Result<Terminal, TerminalError> {
        self.terminals
            .lock()
            .map_err(lock_error)?
            .get(&id)
            .map(|session| Terminal {
                id,
                session: Arc::clone(session),
            })
            .ok_or_else(|| TerminalError(format!("terminal {id} is not open")))
    }

    pub fn close(&self, id: u64) -> Result<(), TerminalError> {
        let session = self.terminals.lock().map_err(lock_error)?.remove(&id);
        session.map_or(Ok(()), |session| self.stop(&session))
    }

    pub fn close_all(&self) -> Result<(), TerminalError> {
        let sessions = std::mem::take(&mut *self.terminals.lock().map_err(lock_error)?);
        let mut failure = None;
        thread::scope(|scope| {
            let stopping = sessions
                .values()
                .map(|session| scope.spawn(|| self.stop(session)))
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

    fn stop(&self, session: &Session) -> Result<(), TerminalError> {
        session.stop()?;
        match &self.guard {
            Some(guard) => guard.release(session.process_group),
            None => Ok(()),
        }
    }

    pub fn open(&self, config: TerminalConfig) -> Result<Terminal, TerminalError> {
        if !config.directory.is_dir() {
            return Err(TerminalError(format!(
                "terminal directory does not exist: {}",
                config.directory.display()
            )));
        }
        let shell = config.shell.unwrap_or_else(|| {
            std::env::var_os("SHELL")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/bin/zsh"))
        });
        let id = config.id.unwrap_or_else(reserve_id);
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
        let mut command = CommandBuilder::new(shell);
        command.args(&config.arguments);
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
            OutputBuffer::new(config.heading, config.copy_limit.min(self.capacity)),
            self.capacity,
            process_group,
            token.clone(),
            reader,
        ));
        if let Some(guard) = &self.guard {
            guard.watch(process_group, &token)?;
        }
        self.terminals
            .lock()
            .map_err(lock_error)?
            .insert(id, Arc::clone(&session));
        Ok(Terminal { id, session })
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        let _ = self.close_all();
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OutputCopy {
    pub bytes: Vec<u8>,
    pub discarded: u64,
}

#[derive(Default)]
struct Tail {
    bytes: VecDeque<u8>,
    discarded: u64,
}

impl Tail {
    fn take_bytes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.bytes).into()
    }

    fn whole_lines(&self) -> Self {
        let line_end = self.bytes.iter().position(|byte| *byte == b'\n');
        let cut = match line_end {
            Some(end) if self.discarded > 0 => end + 1,
            _ => 0,
        };
        Self {
            bytes: self.bytes.iter().skip(cut).copied().collect(),
            discarded: self.discarded + cut as u64,
        }
    }

    fn push(&mut self, bytes: &[u8], limit: usize) {
        let kept = &bytes[bytes.len().saturating_sub(limit)..];
        let overflow = (self.bytes.len() + kept.len()).saturating_sub(limit);
        self.bytes.drain(..overflow);
        self.bytes.extend(kept);
        self.discarded += (overflow + bytes.len() - kept.len()) as u64;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OutputActivity {
    pub quiet_for: Duration,
    pub closed: bool,
}

struct OutputBuffer {
    heading: Vec<u8>,
    is_heading_read: bool,
    unread: Tail,
    copy: Tail,
    copy_limit: usize,
    was_read: bool,
    closed: bool,
    changed: Instant,
}

impl OutputBuffer {
    fn new(heading: Vec<u8>, copy_limit: usize) -> Self {
        Self {
            is_heading_read: heading.is_empty(),
            heading,
            unread: Tail::default(),
            copy: Tail::default(),
            copy_limit,
            was_read: false,
            closed: false,
            changed: Instant::now(),
        }
    }
}

struct Session {
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    process_group: u32,
    token: String,
    reader_thread: Mutex<Option<JoinHandle<()>>>,
    stopped: Mutex<bool>,
    exit_status: Mutex<Option<TerminalExitStatus>>,
    output_state: Option<Arc<OutputState>>,
}

impl Session {
    #[expect(clippy::too_many_arguments)]
    fn new(
        master: Box<dyn MasterPty + Send>,
        child: Box<dyn Child + Send + Sync>,
        writer: Box<dyn Write + Send>,
        output: OutputBuffer,
        capacity: usize,
        process_group: u32,
        token: String,
        mut reader: Box<dyn Read + Send>,
    ) -> Self {
        let session = Self {
            master: Mutex::new(Some(master)),
            child: Mutex::new(child),
            writer: Mutex::new(Some(writer)),
            process_group,
            token,
            reader_thread: Mutex::new(None),
            stopped: Mutex::new(false),
            exit_status: Mutex::new(None),
            output_state: None,
        };
        let output = Arc::new(OutputState {
            output: Mutex::new(output),
            ready: Condvar::new(),
            capacity,
        });
        let thread_output = Arc::clone(&output);
        let reader_thread = thread::spawn(move || {
            let mut chunk = [0; 8192];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => thread_output.push(&chunk[..count]),
                }
            }
            thread_output.close();
        });
        let mut session = session;
        session.reader_thread = Mutex::new(Some(reader_thread));
        session.output_state = Some(output);
        session
    }

    fn process_id(&self) -> Result<u32, TerminalError> {
        self.child
            .lock()
            .map_err(lock_error)?
            .process_id()
            .ok_or_else(|| TerminalError("terminal process id is unavailable".into()))
    }

    fn foreground_group(&self) -> Result<Option<u32>, TerminalError> {
        Ok(self
            .master
            .lock()
            .map_err(lock_error)?
            .as_ref()
            .and_then(|master| master.process_group_leader())
            .and_then(|group| u32::try_from(group).ok()))
    }

    fn try_exit_status(&self) -> Result<Option<TerminalExitStatus>, TerminalError> {
        let mut stored = self.exit_status.lock().map_err(lock_error)?;
        if stored.is_none()
            && let Some(status) = self.child.lock().map_err(lock_error)?.try_wait()?
        {
            *stored = Some(TerminalExitStatus {
                exit_code: status.exit_code(),
                signal: status.signal().map(str::to_owned),
            });
        }
        Ok(stored.clone())
    }

    fn resize(&self, rows: u16, columns: u16) -> Result<(), TerminalError> {
        let master = self.master.lock().map_err(lock_error)?;
        master
            .as_ref()
            .ok_or_else(|| TerminalError("terminal is closed".into()))?
            .resize(PtySize {
                rows,
                cols: columns,
                pixel_width: 0,
                pixel_height: 0,
            })?;
        Ok(())
    }

    fn next_output(&self, timeout: Duration) -> Result<Option<Vec<u8>>, TerminalError> {
        let output = self
            .output_state
            .as_ref()
            .ok_or_else(|| TerminalError("terminal output is unavailable".into()))?;
        let mut state = output.output.lock().map_err(lock_error)?;
        state.was_read = true;
        if !std::mem::replace(&mut state.is_heading_read, true) {
            return Ok(Some(state.heading.clone()));
        }
        if state.unread.bytes.is_empty() && !state.closed {
            let (next, _) = output
                .ready
                .wait_timeout(state, timeout)
                .map_err(lock_error)?;
            state = next;
        }
        if state.unread.bytes.is_empty() && state.closed {
            return Ok(None);
        }
        Ok(Some(state.unread.take_bytes()))
    }

    fn discarded_bytes(&self) -> u64 {
        self.output_state
            .as_ref()
            .and_then(|state| {
                state
                    .output
                    .lock()
                    .ok()
                    .map(|buffer| buffer.unread.discarded)
            })
            .unwrap_or(0)
    }

    fn output_copy(&self) -> OutputCopy {
        self.output_state
            .as_ref()
            .and_then(|state| state.output.lock().ok())
            .map(|buffer| OutputCopy {
                bytes: buffer.copy.bytes.iter().copied().collect(),
                discarded: buffer.copy.discarded,
            })
            .unwrap_or_default()
    }

    fn rewind(&self) -> Result<bool, TerminalError> {
        let output = self
            .output_state
            .as_ref()
            .ok_or_else(|| TerminalError("terminal output is unavailable".into()))?;
        let mut state = output.output.lock().map_err(lock_error)?;
        if !state.was_read {
            return Ok(false);
        }
        state.is_heading_read = state.heading.is_empty();
        state.unread = state.copy.whole_lines();
        output.ready.notify_all();
        Ok(state.unread.discarded > 0)
    }

    fn shrink_by_one_row(&self) -> Result<(), TerminalError> {
        let size = {
            let master = self.master.lock().map_err(lock_error)?;
            let Some(master) = master.as_ref() else {
                return Ok(());
            };
            master.get_size()?
        };
        self.resize(size.rows.saturating_sub(1).max(1), size.cols)
    }

    fn output_activity(&self) -> Option<OutputActivity> {
        let buffer = self.output_state.as_ref()?.output.lock().ok()?;
        Some(OutputActivity {
            quiet_for: buffer.changed.elapsed(),
            closed: buffer.closed,
        })
    }

    fn stop(&self) -> Result<(), TerminalError> {
        let mut stopped = self.stopped.lock().map_err(lock_error)?;
        if *stopped {
            return Ok(());
        }
        *stopped = true;
        let stopped_tree = ProcessTree::new(self.process_group, self.token.as_str()).stop();
        if let Ok(mut child) = self.child.lock() {
            let _ = child.wait();
        }
        if let Ok(mut writer) = self.writer.lock() {
            writer.take();
        }
        if let Ok(mut master) = self.master.lock() {
            master.take();
        }
        if let Ok(mut reader) = self.reader_thread.lock()
            && let Some(handle) = reader.take()
        {
            let _ = handle.join();
        }
        stopped_tree
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

struct OutputState {
    output: Mutex<OutputBuffer>,
    ready: Condvar,
    capacity: usize,
}

impl OutputState {
    fn push(&self, bytes: &[u8]) {
        if let Ok(mut output) = self.output.lock() {
            output.changed = Instant::now();
            output.unread.push(bytes, self.capacity);
            let copy_limit = output.copy_limit;
            if copy_limit > 0 {
                output.copy.push(bytes, copy_limit);
            }
            self.ready.notify_all();
        }
    }

    fn close(&self) {
        if let Ok(mut output) = self.output.lock() {
            output.closed = true;
            self.ready.notify_all();
        }
    }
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

#[cfg(test)]
mod tests {
    use super::OutputState;
    use std::sync::{Condvar, Mutex};

    #[test]
    fn scrollback_xử_lý_tám_mib_và_đếm_chính_xác_byte_bị_loại() {
        let capacity = 2 * 1024 * 1024;
        let input = vec![b'x'; 8 * 1024 * 1024];
        let state = OutputState {
            output: Mutex::new(super::OutputBuffer::new(Vec::new(), 0)),
            ready: Condvar::new(),
            capacity,
        };
        state.push(&input);
        match state.output.lock() {
            Ok(output) => {
                assert_eq!(output.unread.bytes.len(), capacity);
                assert_eq!(
                    output.unread.discarded,
                    input.len() as u64 - capacity as u64
                );
            }
            Err(_) => panic!("scrollback state lock was poisoned"),
        }
    }

    #[test]
    fn chuyển_bộ_đệm_cho_bên_đọc_và_giữ_số_byte_đã_bỏ() {
        let mut tail = super::Tail::default();
        tail.push(b"abcdef", 6);
        tail.push(b"ghij", 6);
        assert_eq!(tail.take_bytes(), b"efghij");
        assert_eq!(tail.bytes.capacity(), 0);
        tail.push(b"kl", 6);
        assert_eq!(tail.take_bytes(), b"kl");
        assert_eq!(tail.discarded, 4);
    }
}
