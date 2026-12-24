use nix::sys::signal::{Signal, kill, killpg};
use nix::unistd::Pid;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::collections::{HashMap, VecDeque};
use std::fmt::{Display, Formatter};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const SIGNAL_GRACE: Duration = Duration::from_millis(250);

#[derive(Debug)]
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
    rows: u16,
    columns: u16,
}

impl TerminalConfig {
    pub fn new(directory: impl AsRef<Path>) -> Self {
        Self {
            directory: directory.as_ref().to_path_buf(),
            shell: None,
            rows: 24,
            columns: 80,
        }
    }

    pub fn shell(mut self, shell: impl Into<PathBuf>) -> Self {
        self.shell = Some(shell.into());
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
        self.session.read_output(timeout)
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

    pub fn discarded_bytes(&self) -> u64 {
        self.session.discarded_bytes()
    }

    pub fn try_exit_status(&self) -> Result<Option<TerminalExitStatus>, TerminalError> {
        self.session.try_exit_status()
    }
}

pub struct Supervisor {
    capacity: usize,
    terminals: Mutex<HashMap<u64, Arc<Session>>>,
}

impl Supervisor {
    pub fn new(scrollback_capacity: usize) -> Self {
        Self {
            capacity: scrollback_capacity.max(1),
            terminals: Mutex::new(HashMap::new()),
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
        let system = native_pty_system();
        let pair = system.openpty(PtySize {
            rows: config.rows,
            cols: config.columns,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        let mut command = CommandBuilder::new(shell);
        command.cwd(&config.directory);
        let child = pair.slave.spawn_command(command)?;
        drop(pair.slave);
        let process_group = pair
            .master
            .process_group_leader()
            .and_then(|pid| u32::try_from(pid).ok())
            .ok_or_else(|| TerminalError("terminal process group is unavailable".into()))?;
        let reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let session = Arc::new(Session::new(
            pair.master,
            child,
            writer,
            self.capacity,
            process_group,
            reader,
        ));
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        self.terminals
            .lock()
            .map_err(lock_error)?
            .insert(id, Arc::clone(&session));
        Ok(Terminal { id, session })
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        if let Ok(terminals) = self.terminals.get_mut() {
            for session in terminals.values() {
                let _ = session.stop();
            }
            terminals.clear();
        }
    }
}

struct OutputBuffer {
    bytes: VecDeque<u8>,
    discarded: u64,
    closed: bool,
}

struct Session {
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    process_group: u32,
    reader_thread: Mutex<Option<JoinHandle<()>>>,
    stopped: Mutex<bool>,
    exit_status: Mutex<Option<TerminalExitStatus>>,
    output_state: Option<Arc<OutputState>>,
}

impl Session {
    fn new(
        master: Box<dyn MasterPty + Send>,
        child: Box<dyn Child + Send + Sync>,
        writer: Box<dyn Write + Send>,
        capacity: usize,
        process_group: u32,
        mut reader: Box<dyn Read + Send>,
    ) -> Self {
        let session = Self {
            master: Mutex::new(Some(master)),
            child: Mutex::new(child),
            writer: Mutex::new(Some(writer)),
            process_group,
            reader_thread: Mutex::new(None),
            stopped: Mutex::new(false),
            exit_status: Mutex::new(None),
            output_state: None,
        };
        let output = Arc::new(OutputState {
            output: Mutex::new(OutputBuffer {
                bytes: VecDeque::new(),
                discarded: 0,
                closed: false,
            }),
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

    fn read_output(&self, timeout: Duration) -> Result<Vec<u8>, TerminalError> {
        let output = self
            .output_state
            .as_ref()
            .ok_or_else(|| TerminalError("terminal output is unavailable".into()))?;
        let mut state = output.output.lock().map_err(lock_error)?;
        if state.bytes.is_empty() && !state.closed {
            let (next, _) = output
                .ready
                .wait_timeout(state, timeout)
                .map_err(lock_error)?;
            state = next;
        }
        Ok(state.bytes.drain(..).collect())
    }

    fn discarded_bytes(&self) -> u64 {
        self.output_state
            .as_ref()
            .and_then(|state| state.output.lock().ok().map(|buffer| buffer.discarded))
            .unwrap_or(0)
    }

    fn stop(&self) -> Result<(), TerminalError> {
        let mut stopped = self.stopped.lock().map_err(lock_error)?;
        if *stopped {
            return Ok(());
        }
        *stopped = true;
        let mut failure = None;
        let mut detached = match detached_descendants(self.process_group) {
            Ok(processes) => processes,
            Err(error) => {
                failure = Some(error.to_string());
                Vec::new()
            }
        };
        retain_first_error(
            &mut failure,
            signal_process_group(self.process_group, Signal::SIGHUP),
        );
        retain_first_error(
            &mut failure,
            signal_detached_processes(&detached, Signal::SIGHUP),
        );
        thread::sleep(SIGNAL_GRACE);
        match detached_descendants(self.process_group) {
            Ok(processes) => merge_detached_processes(&mut detached, processes),
            Err(error) => retain_first_error(&mut failure, Err(error)),
        }
        retain_first_error(
            &mut failure,
            signal_process_group(self.process_group, Signal::SIGTERM),
        );
        retain_first_error(
            &mut failure,
            signal_detached_processes(&detached, Signal::SIGTERM),
        );
        thread::sleep(SIGNAL_GRACE);
        match detached_descendants(self.process_group) {
            Ok(processes) => merge_detached_processes(&mut detached, processes),
            Err(error) => retain_first_error(&mut failure, Err(error)),
        }
        retain_first_error(
            &mut failure,
            signal_process_group(self.process_group, Signal::SIGKILL),
        );
        retain_first_error(
            &mut failure,
            signal_detached_processes(&detached, Signal::SIGKILL),
        );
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
        failure.map_or(Ok(()), |message| Err(TerminalError(message)))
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
            if bytes.len() >= self.capacity {
                output.discarded += (output.bytes.len() + bytes.len() - self.capacity) as u64;
                output.bytes.clear();
                output.bytes.extend(&bytes[bytes.len() - self.capacity..]);
            } else {
                let overflow = output
                    .bytes
                    .len()
                    .saturating_add(bytes.len())
                    .saturating_sub(self.capacity);
                output.bytes.drain(..overflow);
                output.discarded += overflow as u64;
                output.bytes.extend(bytes);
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

#[derive(Clone, Debug, Eq, PartialEq)]
struct ProcessIdentity {
    pid: u32,
    parent_pid: u32,
    process_group: u32,
    start_time: String,
}

fn process_snapshot() -> Result<Vec<ProcessIdentity>, TerminalError> {
    let output = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,pgid=,lstart="])
        .output()?;
    if !output.status.success() {
        return Err(TerminalError(
            "could not inspect terminal process tree".into(),
        ));
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| {
            let mut fields = line.split_whitespace();
            let pid = parse_process_field(fields.next(), "pid")?;
            let parent_pid = parse_process_field(fields.next(), "parent pid")?;
            let process_group = parse_process_field(fields.next(), "process group")?;
            let start_time = fields.collect::<Vec<_>>().join(" ");
            if start_time.is_empty() {
                return Err(TerminalError("could not inspect process start time".into()));
            }
            Ok(ProcessIdentity {
                pid,
                parent_pid,
                process_group,
                start_time,
            })
        })
        .collect()
}

fn parse_process_field(value: Option<&str>, name: &str) -> Result<u32, TerminalError> {
    value
        .ok_or_else(|| TerminalError(format!("could not inspect process {name}")))?
        .parse()
        .map_err(|_| TerminalError(format!("could not parse process {name}")))
}

fn detached_descendants(group: u32) -> Result<Vec<ProcessIdentity>, TerminalError> {
    let processes = process_snapshot()?;
    let mut known = processes
        .iter()
        .filter(|process| process.process_group == group)
        .map(|process| process.pid)
        .collect::<Vec<_>>();
    let mut detached = Vec::new();
    loop {
        let children = processes
            .iter()
            .filter(|process| known.contains(&process.parent_pid) && !known.contains(&process.pid))
            .cloned()
            .collect::<Vec<_>>();
        if children.is_empty() {
            return Ok(detached);
        }
        for process in children {
            known.push(process.pid);
            if process.process_group != group {
                detached.push(process);
            }
        }
    }
}

fn signal_process_group(group: u32, signal: Signal) -> Result<(), TerminalError> {
    match killpg(Pid::from_raw(group as i32), signal) {
        Ok(()) | Err(nix::errno::Errno::ESRCH) => Ok(()),
        Err(nix::errno::Errno::EPERM) => signal_group_members_after_permission_error(group, signal),
        Err(error) => Err(TerminalError(format!(
            "could not signal terminal process group: {error}"
        ))),
    }
}

fn signal_group_members_after_permission_error(
    group: u32,
    signal: Signal,
) -> Result<(), TerminalError> {
    let members = process_snapshot()?
        .into_iter()
        .filter(|process| process.process_group == group)
        .collect::<Vec<_>>();
    for expected in members {
        let still_same_process = process_snapshot()?.into_iter().any(|current| {
            current.pid == expected.pid && current.start_time == expected.start_time
        });
        if still_same_process {
            match kill(Pid::from_raw(expected.pid as i32), signal) {
                Ok(()) | Err(nix::errno::Errno::ESRCH) => {}
                Err(error) => {
                    return Err(TerminalError(format!(
                        "could not signal terminal process after group signal was denied: {error}"
                    )));
                }
            }
        }
    }
    Ok(())
}

fn signal_detached_processes(
    processes: &[ProcessIdentity],
    signal: Signal,
) -> Result<(), TerminalError> {
    for process in processes {
        if process_snapshot()?
            .iter()
            .any(|current| current.pid == process.pid && current.start_time == process.start_time)
        {
            match kill(Pid::from_raw(process.pid as i32), signal) {
                Ok(()) | Err(nix::errno::Errno::ESRCH) => {}
                Err(error) => {
                    return Err(TerminalError(format!(
                        "could not signal detached terminal process: {error}"
                    )));
                }
            }
        }
    }
    Ok(())
}

fn merge_detached_processes(
    processes: &mut Vec<ProcessIdentity>,
    discovered: Vec<ProcessIdentity>,
) {
    for process in discovered {
        if !processes
            .iter()
            .any(|known| known.pid == process.pid && known.start_time == process.start_time)
        {
            processes.push(process);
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
    use std::collections::VecDeque;
    use std::sync::{Condvar, Mutex};

    #[test]
    fn scrollback_xử_lý_tám_mib_và_đếm_chính_xác_byte_bị_loại() {
        let capacity = 2 * 1024 * 1024;
        let input = vec![b'x'; 8 * 1024 * 1024];
        let state = OutputState {
            output: Mutex::new(super::OutputBuffer {
                bytes: VecDeque::new(),
                discarded: 0,
                closed: false,
            }),
            ready: Condvar::new(),
            capacity,
        };
        state.push(&input);
        match state.output.lock() {
            Ok(output) => {
                assert_eq!(output.bytes.len(), capacity);
                assert_eq!(output.discarded, input.len() as u64 - capacity as u64);
            }
            Err(_) => panic!("scrollback state lock was poisoned"),
        }
    }
}
