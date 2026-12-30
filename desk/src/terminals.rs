use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_terminal::{Supervisor, Terminal, TerminalConfig, TerminalError, TerminalExitStatus};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::paste_echo;
use crate::terminal_config::described;

pub const GUARD_ARGUMENT: &str = "--guard-terminals";
const NAME: &str = "shell";
const DEFAULT_SHELL: &str = "/bin/zsh";
pub(crate) const BUFFERED_BYTES: usize = 2 * 1024 * 1024;
const UNREAD_BYTES: usize = 512 * 1024;
const MAX_SIDE: u16 = 1000;
const WAIT_FOR_OUTPUT: Duration = Duration::from_millis(300);
const HIDDEN_REST: Duration = Duration::from_millis(500);
const HIDDEN_BURST_BYTES: usize = 64 * 1024;
const WAIT_FOR_EXIT: Duration = Duration::from_secs(2);
const WAIT_FOR_ECHO: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ShellTab {
    #[serde(default)]
    pub root: String,
    #[serde(default)]
    pub path: String,
    pub pane: String,
}

#[derive(Debug, Serialize)]
pub struct RunningShell {
    pub path: String,
    pub pane: String,
}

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
    shown: Arc<Mutex<Shown>>,
    opening: Mutex<()>,
}

#[derive(Default)]
struct Shown {
    views: HashMap<u64, Arc<View>>,
    tabs: HashMap<u64, ShellTab>,
    page_loads: u64,
}

impl Shown {
    fn forget(&mut self, id: u64) -> Option<Arc<View>> {
        self.tabs.remove(&id);
        self.views.remove(&id)
    }
}

impl Terminals {
    pub fn new(shell: Option<PathBuf>, guard: Option<Command>) -> Self {
        Self::over(
            shell,
            match guard {
                Some(command) => Supervisor::new(BUFFERED_BYTES).guarded_by(command),
                None => Supervisor::new(BUFFERED_BYTES),
            },
        )
    }

    pub fn over(shell: Option<PathBuf>, supervisor: Supervisor) -> Self {
        Self {
            shell: shell.unwrap_or_else(|| PathBuf::from(DEFAULT_SHELL)),
            supervisor: Arc::new(supervisor),
            shown: Arc::default(),
            opening: Mutex::default(),
        }
    }

    pub fn supervisor(&self) -> Arc<Supervisor> {
        Arc::clone(&self.supervisor)
    }

    pub fn open(
        &self,
        directory: PathBuf,
        tab: Option<ShellTab>,
        rows: u16,
        columns: u16,
        page: Channel<InvokeResponseBody>,
    ) -> Result<u64> {
        check_size(rows, columns)?;
        let page_load = lock(&self.shown).page_loads;
        let terminal = self.running_or_new(directory, tab, rows, columns)?;
        self.attach_to(&terminal, page, page_load)?;
        Ok(terminal.id())
    }

    fn running_or_new(
        &self,
        directory: PathBuf,
        tab: Option<ShellTab>,
        rows: u16,
        columns: u16,
    ) -> Result<Terminal> {
        let _turn = tab.is_some().then(|| lock(&self.opening));
        let running = tab.as_ref().and_then(|tab| self.running_in(&tab.pane));
        if let Some(terminal) = running {
            return Ok(terminal);
        }
        require(
            self.shell.is_absolute() && self.shell.is_file(),
            ErrorCode::Internal,
            || format!("the shell {} cannot be started", self.shell.display()),
        )?;
        let config = described(TerminalConfig::new(directory))
            .shell(&self.shell)
            .argument("-l")
            .size(rows, columns)
            .note(json!({ NAME: tab }));
        let terminal = self
            .supervisor
            .open(config)
            .map_err(|error| failed("cannot open a terminal", error))?;
        if let Some(tab) = tab {
            lock(&self.shown).tabs.insert(terminal.id(), tab);
        }
        Ok(terminal)
    }

    pub fn restore(&self, terminals: &[(Terminal, Value)]) {
        for (terminal, note) in terminals {
            let Some(shell) = note.get(NAME) else {
                continue;
            };
            match ShellTab::deserialize(shell) {
                Ok(tab) => {
                    let tab = self.with_free_pane(terminal.id(), tab);
                    lock(&self.shown).tabs.insert(terminal.id(), tab);
                }
                Err(_) => {
                    if let Err(error) = self.close(terminal.id()) {
                        eprintln!("cannot stop a terminal without a tab: {error}");
                    }
                }
            }
        }
    }

    fn with_free_pane(&self, id: u64, tab: ShellTab) -> ShellTab {
        if self.running_in(&tab.pane).is_none() {
            return tab;
        }
        let tab = ShellTab {
            pane: format!("{}-{id}", tab.pane),
            ..tab
        };
        if let Err(error) = self.supervisor.note(id, json!({ NAME: tab })) {
            eprintln!("cannot keep the new tab of terminal {id}: {error}");
        }
        tab
    }

    pub fn running(&self, root: &Path) -> Vec<RunningShell> {
        let root = root.display().to_string();
        let shown = lock(&self.shown);
        let mut tabs: Vec<_> = shown
            .tabs
            .iter()
            .filter(|(id, tab)| tab.root == root && self.supervisor.terminal(**id).is_ok())
            .collect();
        tabs.sort_unstable_by_key(|(id, _)| **id);
        tabs.into_iter()
            .map(|(_, tab)| RunningShell {
                path: tab.path.clone(),
                pane: tab.pane.clone(),
            })
            .collect()
    }

    fn running_in(&self, pane: &str) -> Option<Terminal> {
        let id = lock(&self.shown)
            .tabs
            .iter()
            .find_map(|(id, tab)| (tab.pane == pane).then_some(*id))?;
        self.supervisor.terminal(id).ok()
    }

    pub fn attach(&self, terminal: &Terminal, page: Channel<InvokeResponseBody>) -> Result<()> {
        let page_load = lock(&self.shown).page_loads;
        self.attach_to(terminal, page, page_load)
    }

    fn attach_to(
        &self,
        terminal: &Terminal,
        page: Channel<InvokeResponseBody>,
        page_load: u64,
    ) -> Result<()> {
        let id = terminal.id();
        let view = Arc::new(View::default());
        loop {
            let shown = {
                let mut shown = lock(&self.shown);
                require(
                    shown.page_loads == page_load,
                    ErrorCode::InvalidArgument,
                    || format!("the page reloaded before terminal {id} was shown"),
                )?;
                match shown.views.get(&id) {
                    None => {
                        shown.views.insert(id, Arc::clone(&view));
                        break;
                    }
                    Some(current) => Arc::clone(current),
                }
            };
            require(shown.is_left(), ErrorCode::InvalidArgument, || {
                format!("terminal {id} is already shown")
            })?;
            shown.wait_until_ended();
        }
        let is_cut = terminal
            .rewind()
            .map_err(|error| failed("cannot show the kept output", error))?;
        if is_cut && let Err(error) = terminal.ask_to_redraw() {
            eprintln!("cannot ask terminal {id} to draw again: {error}");
        }
        let supervisor = Arc::downgrade(&self.supervisor);
        let shown = Arc::downgrade(&self.shown);
        let terminal = terminal.clone();
        thread::spawn(move || {
            let has_ended = deliver(&terminal, &view, &page);
            if let Some(shown) = shown.upgrade() {
                let mut shown = lock(&shown);
                if has_ended {
                    shown.forget(id);
                } else {
                    shown.views.remove(&id);
                }
            }
            view.end();
            if has_ended {
                stop(id, &supervisor);
            }
        });
        Ok(())
    }

    pub fn leave_page(&self) {
        let mut shown = lock(&self.shown);
        shown.page_loads += 1;
        for view in shown.views.values() {
            view.leave();
        }
    }

    pub fn leave(&self) -> Result<()> {
        self.leave_page();
        self.supervisor
            .leave()
            .map_err(|error| failed("cannot leave the terminals running", error))
    }

    pub fn write(&self, id: u64, input: &str) -> Result<()> {
        self.terminal(id)?
            .write_all(input.as_bytes())
            .map_err(|error| failed("cannot write to the terminal", error))
    }

    pub fn paste(&self, id: u64, input: &str) -> Result<bool> {
        let terminal = self.terminal(id)?;
        let copy = || {
            terminal
                .output_copy()
                .map_err(|error| failed("cannot read what the terminal shows", error))
        };
        let before = copy()?;
        let seen = before.discarded + before.bytes.len() as u64;
        self.write(id, input)?;
        let started = Instant::now();
        loop {
            let now = copy()?;
            let known = seen.saturating_sub(now.discarded) as usize;
            let output = now.bytes.get(known..).unwrap_or_default();
            if now.discarded <= seen && paste_echo::complete(output, input) {
                return Ok(true);
            }
            if paste_echo::shows(output, input) {
                return Ok(false);
            }
            require(
                started.elapsed() < WAIT_FOR_ECHO,
                ErrorCode::Internal,
                || {
                    "the agent did not show the pasted text, so Enter was not pressed; it may be asking a question, answer it in its terminal before sending again".to_owned()
                },
            )?;
            thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn resize(&self, id: u64, rows: u16, columns: u16) -> Result<()> {
        check_size(rows, columns)?;
        self.terminal(id)?
            .resize(rows, columns)
            .map_err(|error| failed("cannot resize the terminal", error))
    }

    pub fn acknowledge(&self, id: u64, bytes: usize) {
        if let Some(view) = lock(&self.shown).views.get(&id) {
            view.acknowledge(bytes);
        }
    }

    pub fn set_shown(&self, id: u64, is_shown: bool) {
        if let Some(view) = lock(&self.shown).views.get(&id) {
            view.set_shown(is_shown);
        }
    }

    pub fn close(&self, id: u64) -> Result<()> {
        if let Some(view) = lock(&self.shown).forget(id) {
            view.close();
        }
        self.supervisor
            .close(id)
            .map_err(|error| failed("cannot stop every process of the terminal", error))
    }

    pub fn close_all(&self) -> Result<()> {
        for (_, view) in std::mem::take(&mut *lock(&self.shown)).views {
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

#[derive(Default)]
struct View {
    state: Mutex<Delivery>,
    changed: Condvar,
}

#[derive(Default)]
struct Delivery {
    unread: usize,
    hidden: bool,
    closed: bool,
    left: bool,
    ended: bool,
}

impl View {
    fn wait_for_room(&self) -> bool {
        let state = self
            .changed
            .wait_while(lock(&self.state), |state| {
                !state.closed && !state.left && state.unread >= UNREAD_BYTES
            })
            .unwrap_or_else(PoisonError::into_inner);
        !state.closed && !state.left
    }

    fn sent(&self, bytes: usize) {
        lock(&self.state).unread += bytes;
    }

    fn acknowledge(&self, bytes: usize) {
        let mut state = lock(&self.state);
        state.unread = state.unread.saturating_sub(bytes);
        self.changed.notify_all();
    }

    fn set_shown(&self, is_shown: bool) {
        lock(&self.state).hidden = !is_shown;
        self.changed.notify_all();
    }

    fn rest_while_hidden(&self, longest: Duration) {
        drop(
            self.changed
                .wait_timeout_while(lock(&self.state), longest, |state| {
                    state.hidden && !state.closed && !state.left
                })
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    fn close(&self) {
        lock(&self.state).closed = true;
        self.changed.notify_all();
    }

    fn leave(&self) {
        lock(&self.state).left = true;
        self.changed.notify_all();
    }

    fn is_left(&self) -> bool {
        lock(&self.state).left
    }

    fn end(&self) {
        lock(&self.state).ended = true;
        self.changed.notify_all();
    }

    fn wait_until_ended(&self) {
        drop(
            self.changed
                .wait_while(lock(&self.state), |state| !state.ended)
                .unwrap_or_else(PoisonError::into_inner),
        );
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

fn deliver(terminal: &Terminal, view: &View, page: &Channel<InvokeResponseBody>) -> bool {
    let mut discarded = 0;
    let mut foreground = Foreground::new();
    while view.wait_for_room() {
        let Ok(Some(bytes)) = terminal.next_output(WAIT_FOR_OUTPUT) else {
            break;
        };
        if view.is_left() {
            return false;
        }
        if let Ok(total) = terminal.discarded_bytes()
            && total > discarded
        {
            send(page, &Event::Discarded { bytes: total });
            discarded = total;
        }
        if let Some(process) = foreground.change(terminal, !bytes.is_empty()) {
            send(page, &Event::Foreground { process });
        }
        if !bytes.is_empty() {
            let sent = bytes.len();
            view.sent(sent);
            if page.send(InvokeResponseBody::Raw(bytes)).is_err() {
                return true;
            }
            if sent < HIDDEN_BURST_BYTES {
                view.rest_while_hidden(HIDDEN_REST);
            }
        }
    }
    if view.is_left() {
        return false;
    }
    send(page, &Event::exited(wait_for_exit(terminal)));
    true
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

fn stop(id: u64, supervisor: &Weak<Supervisor>) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_đang_khuất_được_mở_ra_hoặc_đóng_thì_thôi_chờ_ngay() {
        let endings: [fn(&View); 3] = [|view| view.set_shown(true), View::close, View::leave];
        for wake in endings {
            let view = Arc::new(View::default());
            view.set_shown(false);
            let resting = Arc::clone(&view);
            let started = Instant::now();
            let rest = thread::spawn(move || resting.rest_while_hidden(Duration::from_secs(60)));
            thread::sleep(Duration::from_millis(50));
            assert!(!rest.is_finished());
            wake(&view);
            rest.join().unwrap();
            assert!(started.elapsed() < Duration::from_secs(20));
        }
    }

    #[test]
    fn terminal_đang_hiện_không_chờ() {
        let started = Instant::now();
        View::default().rest_while_hidden(Duration::from_secs(60));
        assert!(started.elapsed() < Duration::from_secs(20));
    }
}
