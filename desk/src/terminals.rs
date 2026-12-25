use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_terminal::{Supervisor, Terminal, TerminalConfig, TerminalError, TerminalExitStatus};
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::worktree_command::WorktreeCommand;

pub const GUARD_ARGUMENT: &str = "--guard-terminals";
const DEFAULT_SHELL: &str = "/bin/zsh";
const BUFFERED_BYTES: usize = 2 * 1024 * 1024;
const UNREAD_BYTES: usize = 512 * 1024;
const MAX_SIDE: u16 = 1000;
const WAIT_FOR_OUTPUT: Duration = Duration::from_millis(300);
const WAIT_FOR_EXIT: Duration = Duration::from_secs(2);

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Event {
    Foreground {
        process: String,
    },
    Discarded {
        bytes: u64,
    },
    Exited {
        code: Option<u32>,
        signal: Option<String>,
    },
}

impl Event {
    fn exited(status: Option<TerminalExitStatus>) -> Self {
        Self::Exited {
            code: status.as_ref().map(TerminalExitStatus::exit_code),
            signal: status.and_then(|status| status.signal().map(str::to_owned)),
        }
    }
}

pub struct Terminals {
    shell: PathBuf,
    supervisor: Arc<Supervisor>,
    views: Arc<Mutex<HashMap<u64, Arc<View>>>>,
}

impl Terminals {
    pub fn new(shell: Option<PathBuf>, guard: Option<Command>) -> Self {
        let supervisor = Supervisor::new(BUFFERED_BYTES);
        Self {
            shell: shell.unwrap_or_else(|| PathBuf::from(DEFAULT_SHELL)),
            supervisor: Arc::new(match guard {
                Some(command) => supervisor.guarded_by(command),
                None => supervisor,
            }),
            views: Arc::default(),
        }
    }

    pub fn supervisor(&self) -> Arc<Supervisor> {
        Arc::clone(&self.supervisor)
    }

    pub fn from_user() -> std::io::Result<Self> {
        let mut guard = Command::new(std::env::current_exe()?);
        guard.arg(GUARD_ARGUMENT);
        Ok(Self::new(Some(user_shell()), Some(guard)))
    }

    pub fn open(
        &self,
        directory: PathBuf,
        rows: u16,
        columns: u16,
        page: Channel<InvokeResponseBody>,
    ) -> Result<u64> {
        check_size(rows, columns)?;
        require(
            self.shell.is_absolute() && self.shell.is_file(),
            ErrorCode::Internal,
            || format!("the shell {} cannot be started", self.shell.display()),
        )?;
        let config = described(TerminalConfig::new(directory))
            .shell(&self.shell)
            .argument("-l")
            .size(rows, columns);
        let terminal = self
            .supervisor
            .open(config)
            .map_err(|error| failed("cannot open a terminal", error))?;
        let id = terminal.id();
        self.show(terminal, page)?;
        Ok(id)
    }

    pub fn attach(&self, id: u64, page: Channel<InvokeResponseBody>) -> Result<()> {
        self.show(self.terminal(id)?, page)
    }

    pub fn attach_command(
        &self,
        command: &WorktreeCommand,
        page: Channel<InvokeResponseBody>,
    ) -> Result<()> {
        let id = command.terminal().id();
        if self.supervisor.terminal(id).is_ok() {
            return self.attach(id, page);
        }
        let copy = command.terminal().output_copy();
        if copy.discarded > 0 {
            send(
                &page,
                &Event::Discarded {
                    bytes: copy.discarded,
                },
            );
        }
        let shown = [command.heading().as_bytes(), &copy.bytes].concat();
        page.send(InvokeResponseBody::Raw(shown)).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot show the kept output").caused_by(error)
        })?;
        send(&page, &Event::exited(wait_for_exit(command.terminal())));
        Ok(())
    }

    fn show(&self, terminal: Terminal, page: Channel<InvokeResponseBody>) -> Result<()> {
        let id = terminal.id();
        let view = Arc::new(View::default());
        {
            let mut views = lock(&self.views);
            require(!views.contains_key(&id), ErrorCode::InvalidArgument, || {
                format!("terminal {id} is already shown")
            })?;
            views.insert(id, Arc::clone(&view));
        }
        let supervisor = Arc::downgrade(&self.supervisor);
        let views = Arc::downgrade(&self.views);
        thread::spawn(move || {
            deliver(&terminal, &view, &page);
            forget(id, &supervisor, &views);
        });
        Ok(())
    }

    pub fn write(&self, id: u64, input: &str) -> Result<()> {
        self.terminal(id)?
            .write_all(input.as_bytes())
            .map_err(|error| failed("cannot write to the terminal", error))
    }

    pub fn resize(&self, id: u64, rows: u16, columns: u16) -> Result<()> {
        check_size(rows, columns)?;
        self.terminal(id)?
            .resize(rows, columns)
            .map_err(|error| failed("cannot resize the terminal", error))
    }

    pub fn acknowledge(&self, id: u64, bytes: usize) {
        if let Some(view) = lock(&self.views).get(&id) {
            view.acknowledge(bytes);
        }
    }

    pub fn close(&self, id: u64) -> Result<()> {
        if let Some(view) = lock(&self.views).remove(&id) {
            view.close();
        }
        self.supervisor
            .close(id)
            .map_err(|error| failed("cannot stop every process of the terminal", error))
    }

    pub fn close_all(&self) -> Result<()> {
        for (_, view) in lock(&self.views).drain() {
            view.close();
        }
        self.supervisor
            .close_all()
            .map_err(|error| failed("cannot stop every terminal", error))
    }

    fn terminal(&self, id: u64) -> Result<Terminal> {
        self.supervisor.terminal(id).map_err(|error| {
            Error::new(
                ErrorCode::InvalidArgument,
                format!("terminal {id} is not open"),
            )
            .caused_by(error)
        })
    }
}

pub fn user_shell() -> PathBuf {
    std::env::var_os("SHELL").map_or_else(|| PathBuf::from(DEFAULT_SHELL), PathBuf::from)
}

pub fn described(mut config: TerminalConfig) -> TerminalConfig {
    config = config
        .environment("TERM", "xterm-256color")
        .environment("COLORTERM", "truecolor")
        .environment("TERM_PROGRAM", "FLOW");
    if ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .all(|name| std::env::var_os(name).is_none())
    {
        config = config.environment("LC_CTYPE", "UTF-8");
    }
    config
}

#[derive(Default)]
struct View {
    state: Mutex<Delivery>,
    changed: Condvar,
}

#[derive(Default)]
struct Delivery {
    unread: usize,
    closed: bool,
}

impl View {
    fn wait_for_room(&self) -> bool {
        let state = self
            .changed
            .wait_while(lock(&self.state), |state| {
                !state.closed && state.unread >= UNREAD_BYTES
            })
            .unwrap_or_else(PoisonError::into_inner);
        !state.closed
    }

    fn sent(&self, bytes: usize) {
        lock(&self.state).unread += bytes;
    }

    fn acknowledge(&self, bytes: usize) {
        let mut state = lock(&self.state);
        state.unread = state.unread.saturating_sub(bytes);
        self.changed.notify_all();
    }

    fn close(&self) {
        lock(&self.state).closed = true;
        self.changed.notify_all();
    }
}

struct Foreground {
    group: Option<u32>,
    seen: Option<String>,
    told: Option<String>,
    is_settled: bool,
    checked: Instant,
}

impl Foreground {
    fn new() -> Self {
        Self {
            group: None,
            seen: None,
            told: None,
            is_settled: false,
            checked: Instant::now(),
        }
    }

    fn change(&mut self, terminal: &Terminal, has_output: bool) -> Option<String> {
        self.is_settled &= !has_output;
        if self.checked.elapsed() < WAIT_FOR_OUTPUT {
            return None;
        }
        self.checked = Instant::now();
        let group = terminal.foreground_group().ok()?;
        if self.is_settled && group == self.group {
            return None;
        }
        let process = terminal.foreground_process().ok()?;
        self.is_settled = group == self.group && process == self.seen;
        self.group = group;
        self.seen = process;
        if !self.is_settled || self.seen == self.told {
            return None;
        }
        self.told.clone_from(&self.seen);
        self.told.clone()
    }
}

fn deliver(terminal: &Terminal, view: &View, page: &Channel<InvokeResponseBody>) {
    let mut discarded = 0;
    let mut foreground = Foreground::new();
    while view.wait_for_room() {
        let Ok(Some(bytes)) = terminal.next_output(WAIT_FOR_OUTPUT) else {
            break;
        };
        let total = terminal.discarded_bytes();
        if total > discarded {
            send(page, &Event::Discarded { bytes: total });
            discarded = total;
        }
        if let Some(process) = foreground.change(terminal, !bytes.is_empty()) {
            send(page, &Event::Foreground { process });
        }
        if !bytes.is_empty() {
            view.sent(bytes.len());
            if page.send(InvokeResponseBody::Raw(bytes)).is_err() {
                return;
            }
        }
    }
    send(page, &Event::exited(wait_for_exit(terminal)));
}

fn send(page: &Channel<InvokeResponseBody>, event: &Event) {
    if let Ok(body) = serde_json::to_string(event)
        && let Err(error) = page.send(InvokeResponseBody::Json(body))
    {
        eprintln!("cannot tell the page about a terminal: {error}");
    }
}

fn wait_for_exit(terminal: &Terminal) -> Option<TerminalExitStatus> {
    let started = Instant::now();
    loop {
        match terminal.try_exit_status() {
            Ok(None) if started.elapsed() < WAIT_FOR_EXIT => {
                thread::sleep(Duration::from_millis(20));
            }
            Ok(status) => return status,
            Err(_) => return None,
        }
    }
}

fn forget(id: u64, supervisor: &Weak<Supervisor>, views: &Weak<Mutex<HashMap<u64, Arc<View>>>>) {
    if let Some(views) = views.upgrade() {
        lock(&views).remove(&id);
    }
    if let Some(supervisor) = supervisor.upgrade()
        && let Err(error) = supervisor.close(id)
    {
        eprintln!("cannot stop every process of terminal {id}: {error}");
    }
}

fn check_size(rows: u16, columns: u16) -> Result<()> {
    let is_usable = |side| (1..=MAX_SIDE).contains(&side);
    require(
        is_usable(rows) && is_usable(columns),
        ErrorCode::InvalidArgument,
        || format!("terminal rows and columns must be between 1 and {MAX_SIDE}"),
    )
}

fn failed(what: &str, error: TerminalError) -> Error {
    Error::new(ErrorCode::Internal, format!("{what}: {error}"))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
