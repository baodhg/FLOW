#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fmt::Display;
use std::io::{BufReader, Read, stdin};
use std::path::PathBuf;
use std::process::ExitCode;

use flow_desk::{session_host, terminals};
use flow_terminal::guard_sessions;

fn main() -> ExitCode {
    let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
    if let [flag, program, options @ ..] = arguments.as_slice()
        && flag == "--flow-codex-stdio"
    {
        return finish(flow_desk::codex_stdio::run(program, options));
    }
    if let [flag, program, options @ ..] = arguments.as_slice()
        && flag == "--flow-codex-shared"
    {
        return finish(flow_desk::codex_stdio::shared(program, options));
    }
    if let [flag, reason] = arguments.as_slice()
        && flag == "--flow-mcp-denied"
    {
        let message = match reason.to_str() {
            Some("unset") => "FLOW MCP unavailable. Please choose a worktree directory in Desk.",
            Some("outside") => {
                "FLOW MCP unavailable. This session is outside the chosen worktree directory."
            }
            _ => "FLOW MCP unavailable. Cannot resolve the session inside its worktree.",
        };
        return finish(flow_local::mcp_protocol::serve_denied(message));
    }
    if arguments
        .first()
        .is_some_and(|argument| argument == "--flow-mcp")
    {
        let [_, root, session] = arguments.as_slice() else {
            return finish(Err("FLOW MCP expects a repository and a session worktree"));
        };
        return finish(flow_local::mcp_protocol::serve_desk(
            std::path::Path::new(root),
            std::path::Path::new(session),
        ));
    }
    if arguments
        .first()
        .is_some_and(|argument| argument == "--flow-agent-hook")
    {
        let event = arguments
            .get(1)
            .and_then(|value| value.to_str())
            .unwrap_or("working");
        let mut payload = String::new();
        let limit = if event == "tool_progress" {
            1024 * 1024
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
        return finish(flow_desk::agent_hooks::record_from_environment(
            &payload, event,
        ));
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == terminals::GUARD_ARGUMENT)
    {
        return finish(guard_sessions(BufReader::new(stdin())));
    }
    if arguments
        .first()
        .is_some_and(|argument| argument == session_host::HOST_ARGUMENT)
    {
        return finish(session_host::host());
    }
    let folder = std::env::args_os().nth(1).map(PathBuf::from);
    finish(flow_desk::run(folder))
}

fn finish(result: Result<(), impl Display>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
