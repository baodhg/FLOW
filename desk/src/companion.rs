use std::ffi::OsString;
use std::fmt::Display;
use std::io::{BufReader, Read, stdin};
use std::path::Path;
use std::process::ExitCode;

use flow_local::mcp_protocol::{serve_denied, serve_desk};
use flow_terminal::guard_sessions;

use crate::agent_hooks::record_from_environment;
use crate::codex_stdio;
use crate::session_host::{HOST_ARGUMENT, host};
use crate::terminals::GUARD_ARGUMENT;

const LARGEST_PROGRESS: u64 = 1024 * 1024;

pub fn run(arguments: &[OsString]) -> Option<ExitCode> {
    let (flag, rest) = arguments.split_first()?;
    let ended = match (flag.to_str()?, rest) {
        ("--flow-codex-stdio", [program, options @ ..]) => {
            finish(codex_stdio::run(program, options))
        }
        ("--flow-codex-shared", [program, options @ ..]) => {
            finish(codex_stdio::shared(program, options))
        }
        ("--flow-mcp-denied", [reason]) => finish(serve_denied(denial(reason.to_str()))),
        ("--flow-mcp", [root, session]) => finish(serve_desk(Path::new(root), Path::new(session))),
        ("--flow-mcp", _) => finish(Err("FLOW MCP expects a repository and a session worktree")),
        ("--flow-agent-hook", rest) => record_hook(rest.first().and_then(|event| event.to_str())),
        (GUARD_ARGUMENT, _) => finish(guard_sessions(BufReader::new(stdin()))),
        (HOST_ARGUMENT, _) => finish(host()),
        _ => return None,
    };
    Some(ended)
}

pub fn finish(result: Result<(), impl Display>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn denial(reason: Option<&str>) -> &'static str {
    match reason {
        Some("unset") => "FLOW MCP unavailable. Please choose a worktree directory in Desk.",
        Some("outside") => {
            "FLOW MCP unavailable. This session is outside the chosen worktree directory."
        }
        _ => "FLOW MCP unavailable. Cannot resolve the session inside its worktree.",
    }
}

fn record_hook(event: Option<&str>) -> ExitCode {
    let event = event.unwrap_or("working");
    let mut payload = String::new();
    let limit = if event == "tool_progress" {
        LARGEST_PROGRESS
    } else {
        u64::MAX - 1
    };
    if let Err(error) = stdin().lock().take(limit + 1).read_to_string(&mut payload) {
        eprintln!("cannot read agent hook input: {error}");
        return ExitCode::FAILURE;
    }
    if payload.len() as u64 > limit {
        eprintln!("agent hook input too large");
        payload.clear();
    }
    finish(record_from_environment(&payload, event))
}
