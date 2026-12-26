use std::fmt;
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

pub(crate) const DIAGNOSTICS_LIMIT: usize = 4096;
const DIAGNOSTICS_WAIT: Duration = Duration::from_millis(300);
const EXIT_POLL: Duration = Duration::from_millis(20);

#[derive(Clone, Copy)]
pub struct ProbeLimits {
    pub time: Duration,
    pub bytes: usize,
    pub grace: Duration,
}

#[derive(Debug)]
pub enum ProbeError {
    Start(io::Error),
    Write(io::Error),
    Timeout(Duration),
    Closed,
    TooLarge(usize),
}

impl fmt::Display for ProbeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(error) => write!(formatter, "cannot start: {error}"),
            Self::Write(error) => write!(formatter, "cannot send the request: {error}"),
            Self::Timeout(limit) => {
                write!(formatter, "timed out after {} seconds", limit.as_secs())
            }
            Self::Closed => formatter.write_str("closed stdout before a complete response"),
            Self::TooLarge(bytes) => write!(formatter, "output exceeded {} KiB", bytes / 1024),
        }
    }
}

pub struct Probed<T> {
    pub result: Result<T, ProbeError>,
    pub diagnostics: String,
    pub status: Option<ExitStatus>,
}

pub struct Exchange {
    input: Option<ChildStdin>,
    output: Receiver<Vec<u8>>,
    pending: Vec<u8>,
    bytes_read: usize,
    deadline: Instant,
    limits: ProbeLimits,
}

impl Exchange {
    pub fn send(&mut self, text: &str) -> Result<(), ProbeError> {
        let input = self.input.as_mut().ok_or(ProbeError::Closed)?;
        input
            .write_all(text.as_bytes())
            .and_then(|()| input.flush())
            .map_err(ProbeError::Write)
    }

    pub fn finish_input(&mut self) {
        self.input = None;
    }

    pub fn next_line(&mut self) -> Result<Vec<u8>, ProbeError> {
        loop {
            if let Some(end) = self.pending.iter().position(|byte| *byte == b'\n') {
                return Ok(self.pending.drain(..=end).collect());
            }
            let left = self.deadline.saturating_duration_since(Instant::now());
            let chunk = self
                .output
                .recv_timeout(left)
                .map_err(|error| match error {
                    RecvTimeoutError::Timeout => ProbeError::Timeout(self.limits.time),
                    RecvTimeoutError::Disconnected => ProbeError::Closed,
                })?;
            self.bytes_read += chunk.len();
            if self.bytes_read > self.limits.bytes {
                return Err(ProbeError::TooLarge(self.limits.bytes));
            }
            self.pending.extend(chunk);
        }
    }

    pub(crate) fn read_to_end(
        &mut self,
        cancelled: impl Fn() -> bool,
    ) -> Result<Vec<u8>, ProbeError> {
        self.finish_input();
        let mut bytes = self.unfinished_line();
        while !cancelled() {
            let left = self.deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ProbeError::Timeout(self.limits.time));
            }
            match self
                .output
                .recv_timeout(left.min(Duration::from_millis(50)))
            {
                Ok(chunk) => {
                    self.bytes_read += chunk.len();
                    if self.bytes_read > self.limits.bytes {
                        return Err(ProbeError::TooLarge(self.limits.bytes));
                    }
                    bytes.extend(chunk);
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Ok(bytes),
            }
        }
        Err(ProbeError::Closed)
    }

    pub fn unfinished_line(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.pending)
    }
}

pub fn run<T>(
    command: &mut Command,
    limits: ProbeLimits,
    exchange: impl FnOnce(&mut Exchange) -> Result<T, ProbeError>,
) -> Probed<T> {
    let deadline = Instant::now() + limits.time;
    let failed = |error| Probed {
        result: Err(ProbeError::Start(error)),
        diagnostics: String::new(),
        status: None,
    };
    let mut child = match command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return failed(error),
    };
    let (Some(input), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        stop(&mut child, Duration::ZERO);
        return failed(io::Error::other("a pipe is missing"));
    };
    let output = read_chunks(stdout);
    let diagnostics = read_tail(stderr);
    let mut exchanged = Exchange {
        input: Some(input),
        output,
        pending: Vec::new(),
        bytes_read: 0,
        deadline,
        limits,
    };
    let result = exchange(&mut exchanged);
    drop(exchanged);
    let status = stop(&mut child, limits.grace);
    let tail = diagnostics
        .recv_timeout(DIAGNOSTICS_WAIT)
        .unwrap_or_default();
    Probed {
        result,
        diagnostics: String::from_utf8_lossy(&tail).into_owned(),
        status,
    }
}

fn read_chunks(mut stdout: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(length) = stdout.read(&mut buffer) {
            if length == 0 || sender.send(buffer[..length].to_vec()).is_err() {
                break;
            }
        }
    });
    receiver
}

pub(crate) fn read_tail(mut stderr: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut tail = Vec::new();
        let mut buffer = [0; 1024];
        while let Ok(length) = stderr.read(&mut buffer) {
            if length == 0 {
                break;
            }
            tail.extend_from_slice(&buffer[..length]);
            let excess = tail.len().saturating_sub(DIAGNOSTICS_LIMIT);
            tail.drain(..excess);
        }
        let _ = sender.send(tail);
    });
    receiver
}

fn stop(child: &mut Child, grace: Duration) -> Option<ExitStatus> {
    let status = ended_within(child, grace);
    let group = i32::try_from(child.id()).ok().map(Pid::from_raw);
    if let Some(group) = group {
        if status.is_none() && !grace.is_zero() {
            let _ = killpg(group, Signal::SIGTERM);
            ended_within(child, grace);
        }
        let _ = killpg(group, Signal::SIGKILL);
    }
    let _ = child.wait();
    status
}

fn ended_within(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + limit;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(EXIT_POLL);
    }
}
