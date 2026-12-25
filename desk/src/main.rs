#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fmt::Display;
use std::io::{BufReader, stdin};
use std::path::PathBuf;
use std::process::ExitCode;

use flow_desk::terminals;
use flow_terminal::guard_sessions;

fn main() -> ExitCode {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == terminals::GUARD_ARGUMENT)
    {
        return finish(guard_sessions(BufReader::new(stdin())));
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
