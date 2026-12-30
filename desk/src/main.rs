#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

use flow_desk::companion;

fn main() -> ExitCode {
    let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
    companion::run(&arguments)
        .unwrap_or_else(|| companion::finish(flow_desk::run(arguments.first().map(PathBuf::from))))
}
