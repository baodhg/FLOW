use crate::process_tree::{ProcessTree, parse_process_field, process_snapshot};
use crate::{TerminalError, lock_error, retain_first_error};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, BufRead, Write};
use std::os::fd::RawFd;
use std::os::unix::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const OBSERVE_EVERY: Duration = Duration::from_secs(1);
const STANDARD_ERROR: RawFd = 2;

pub(crate) struct Guard {
    state: Mutex<GuardState>,
}

struct GuardState {
    command: Command,
    input: Option<ChildStdin>,
    watched: BTreeMap<u32, String>,
}

impl Guard {
    pub(crate) fn new(command: Command) -> Self {
        Self {
            state: Mutex::new(GuardState {
                command,
                input: None,
                watched: BTreeMap::new(),
            }),
        }
    }

    pub(crate) fn watch(&self, session: u32, token: &str) -> Result<(), TerminalError> {
        let mut state = self.state.lock().map_err(lock_error)?;
        state.watched.insert(session, token.to_owned());
        state.report(&format!("+{session} {token}\n"))
    }

    pub(crate) fn release(&self, session: u32) -> Result<(), TerminalError> {
        let mut state = self.state.lock().map_err(lock_error)?;
        state.watched.remove(&session);
        state.report(&format!("-{session}\n"))
    }
}

impl GuardState {
    fn report(&mut self, change: &str) -> Result<(), TerminalError> {
        if let Some(input) = &mut self.input
            && input.write_all(change.as_bytes()).is_ok()
        {
            return Ok(());
        }
        self.start()
            .map_err(|error| TerminalError(format!("could not start the terminal guard: {error}")))
    }

    fn start(&mut self) -> io::Result<()> {
        let mut child = self
            .command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .process_group(0)
            .spawn()?;
        let mut input = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("the guard has no input"))?;
        thread::spawn(move || child.wait());
        for (session, token) in &self.watched {
            input.write_all(format!("+{session} {token}\n").as_bytes())?;
        }
        self.input = Some(input);
        Ok(())
    }
}

type Stopping = JoinHandle<Result<(), TerminalError>>;

fn close_inherited() -> io::Result<()> {
    let open = fs::read_dir("/dev/fd")?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().parse().ok()))
        .collect::<io::Result<Vec<Option<RawFd>>>>()?;
    for descriptor in open.into_iter().flatten().filter(|fd| *fd > STANDARD_ERROR) {
        let _ = nix::unistd::close(descriptor);
    }
    Ok(())
}

pub fn guard_sessions(input: impl BufRead + Send + 'static) -> Result<(), TerminalError> {
    close_inherited()?;
    let changes = read_changes(input);
    let mut watched = HashMap::new();
    let mut stopping = Vec::new();
    let mut failure = None;
    loop {
        let change = if watched.is_empty() {
            changes.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            changes.recv_timeout(OBSERVE_EVERY)
        };
        let result = match change {
            Ok(line) => follow(&mut watched, &mut stopping, &line),
            Err(RecvTimeoutError::Timeout) => observe(&mut watched),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        retain_first_error(&mut failure, result);
    }
    stopping.extend(watched.into_values().map(stop));
    for stopped in stopping {
        let result = stopped.join().unwrap_or_else(|_| {
            Err(TerminalError(
                "could not stop the remaining processes".into(),
            ))
        });
        retain_first_error(&mut failure, result);
    }
    failure.map_or(Ok(()), |message| Err(TerminalError(message)))
}

fn read_changes(input: impl BufRead + Send + 'static) -> Receiver<String> {
    let (sender, changes) = mpsc::channel();
    thread::spawn(move || {
        for line in input.lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    changes
}

fn follow(
    watched: &mut HashMap<u32, ProcessTree>,
    stopping: &mut Vec<Stopping>,
    line: &str,
) -> Result<(), TerminalError> {
    let (change, subject) = line
        .split_at_checked(1)
        .ok_or_else(|| TerminalError("the guard received an empty line".into()))?;
    let (session, token) = subject.split_once(' ').unwrap_or((subject, ""));
    let session = parse_process_field(Some(session), "session")?;
    stopping.retain(|stopped| !stopped.is_finished());
    match change {
        "+" => {
            watched.insert(session, ProcessTree::new(session, token));
        }
        "-" => stopping.extend(watched.remove(&session).map(stop)),
        _ => return Err(TerminalError(format!("the guard cannot follow {line:?}"))),
    }
    Ok(())
}

fn stop(mut tree: ProcessTree) -> Stopping {
    thread::spawn(move || tree.stop())
}

fn observe(watched: &mut HashMap<u32, ProcessTree>) -> Result<(), TerminalError> {
    let processes = process_snapshot()?;
    for tree in watched.values_mut() {
        tree.observe(&processes);
    }
    Ok(())
}
