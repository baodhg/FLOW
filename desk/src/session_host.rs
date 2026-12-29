use std::io;
use std::path::Path;
use std::process::Command;

use flow_terminal::{Supervisor, TerminalError, host_sessions};

use crate::agent_hooks::claude_hook_installed;
use crate::session_impact::ImpactService;
use crate::terminals::{BUFFERED_BYTES, GUARD_ARGUMENT};

#[cfg(target_os = "macos")]
mod app;

pub const HOST_ARGUMENT: &str = "--flow-session-host";
const HOSTS: &str = "hosts";

pub fn from_user(data: &Path) -> io::Result<Supervisor> {
    Ok(started_by(&std::env::current_exe()?, data))
}

pub fn started_by(desk: &Path, data: &Path) -> Supervisor {
    let hosts = data.join(HOSTS);
    #[cfg(target_os = "macos")]
    if let Some(app) = app::AgentsApp::of(desk, data) {
        return Supervisor::hosted_by(hosts, move |socket| app.launch(socket));
    }
    let mut host = Command::new(desk);
    host.arg(HOST_ARGUMENT);
    Supervisor::hosted(hosts, host)
}

pub fn host() -> Result<(), TerminalError> {
    let mut guard = Command::new(std::env::current_exe()?);
    guard.arg(GUARD_ARGUMENT);
    let ended = host_over(Supervisor::new(BUFFERED_BYTES).guarded_by(guard));
    #[cfg(target_os = "macos")]
    if ended.is_ok() {
        app::leave_job();
    }
    ended
}

pub fn host_over(terminals: Supervisor) -> Result<(), TerminalError> {
    let impacts = ImpactService::new(claude_hook_installed);
    host_sessions(terminals, move |terminals, request| {
        impacts.answer(terminals, request)
    })
}
