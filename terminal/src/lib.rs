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
        let mut members = process_group_members(self.process_group);
        signal_processes(&members, "HUP");
        thread::sleep(SIGNAL_GRACE);
        merge_process_group_members(&mut members, process_group_members(self.process_group));
        signal_processes(&members, "TERM");
        thread::sleep(SIGNAL_GRACE);
        merge_process_group_members(&mut members, process_group_members(self.process_group));
        signal_processes(&members, "KILL");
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
        Ok(())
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
            for byte in bytes {
                if output.bytes.len() == self.capacity {
                    output.bytes.pop_front();
                    output.discarded += 1;
                }
                output.bytes.push_back(*byte);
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

fn process_group_members(group: u32) -> Vec<u32> {
    let processes = Command::new("/bin/ps")
        .args(["-axo", "pid=,pgid="])
        .output()
        .ok()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| {
                    let mut fields = line.split_whitespace();
                    let pid = fields.next()?.parse::<u32>().ok()?;
                    let process_group = fields.next()?.parse::<u32>().ok()?;
                    Some((pid, process_group))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let mut members = processes
        .iter()
        .filter_map(|(pid, process_group)| (*process_group == group).then_some(*pid))
        .collect::<Vec<_>>();
    let mut parents = members.clone();
    if let Ok(output) = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid="])
        .output()
    {
        let descendants = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let mut fields = line.split_whitespace();
                Some((
                    fields.next()?.parse::<u32>().ok()?,
                    fields.next()?.parse::<u32>().ok()?,
                ))
            })
            .collect::<Vec<_>>();
        loop {
            let children = descendants
                .iter()
                .filter_map(|(pid, parent)| parents.contains(parent).then_some(*pid))
                .filter(|pid| !members.contains(pid))
                .collect::<Vec<_>>();
            if children.is_empty() {
                break;
            }
            parents.extend(children.iter().copied());
            members.extend(children);
        }
    }
    members
}

fn signal_processes(members: &[u32], signal: &str) {
    for pid in members {
        let _ = Command::new("/bin/kill")
            .arg(format!("-{signal}"))
            .arg(pid.to_string())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

fn merge_process_group_members(members: &mut Vec<u32>, discovered: Vec<u32>) {
    for pid in discovered {
        if !members.contains(&pid) {
            members.push(pid);
        }
    }
}

fn lock_error<T>(_: T) -> TerminalError {
    TerminalError("terminal state lock was poisoned".into())
}
