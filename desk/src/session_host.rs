use std::process::Command;

use flow_terminal::{Supervisor, TerminalError, host_sessions};

use crate::agent_hooks::claude_hook_installed;
use crate::session_impact::ImpactService;
use crate::terminals::{BUFFERED_BYTES, GUARD_ARGUMENT};

pub fn host() -> Result<(), TerminalError> {
    let mut guard = Command::new(std::env::current_exe()?);
    guard.arg(GUARD_ARGUMENT);
    host_over(Supervisor::new(BUFFERED_BYTES).guarded_by(guard))
}

pub fn host_over(terminals: Supervisor) -> Result<(), TerminalError> {
    let impacts = ImpactService::new(claude_hook_installed);
    host_sessions(terminals, move |terminals, request| {
        impacts.answer(terminals, request)
    })
}
