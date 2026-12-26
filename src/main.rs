mod commands;
mod handoff_cli;
use flow_local::mcp_access;
use flow_local::mcp_protocol;

use std::path::PathBuf;

use std::io::{ErrorKind, Write as _, stdout};
use std::process::ExitCode;

use clap::{ArgAction, CommandFactory, Parser};
use commands::{Answer, Command, internal};
use flow_local::error::{Error, ErrorCode, Result};
use flow_local::output::{Failure, Request, SearchSuccess, Success};
use serde::Serialize;
use tracing::level_filters::LevelFilter;

#[derive(Parser)]
#[command(name = "flow-local", version, about)]
struct Cli {
    #[arg(short, long, global = true, action = ArgAction::Count, help = "Log more to stderr; repeat for detail")]
    verbose: u8,
    #[command(subcommand)]
    command: Entry,
}

#[derive(clap::Subcommand)]
enum Entry {
    #[command(flatten)]
    Core(Command),
    #[command(about = "Review and keep private task handoffs on this machine")]
    Handoff(handoff_cli::Options),
    #[command(about = "Confirm or revoke MCP access for one repository")]
    McpAccess(Change),
    #[command(about = "Serve read-only MCP tools over stdio for one approved repository")]
    Mcp {
        #[arg(long)]
        repo: PathBuf,
    },
}

#[derive(clap::Args)]
struct Change {
    level: mcp_access::Level,
    #[arg(
        long,
        help = "Include Desk worktrees and enable FLOW MCP for supported Desk agents"
    )]
    desk_worktrees: bool,
    #[arg(long)]
    repo: PathBuf,
    #[arg(
        long,
        help = "Trusted absolute path to FLOW Harness outside this repository"
    )]
    harness: Option<PathBuf>,
}

fn change(change: Change) -> anyhow::Result<()> {
    use anyhow::ensure;
    use mcp_access::{Grant, Level, Repository, trusted_program};
    use std::io::{self, IsTerminal};
    ensure!(
        !change.desk_worktrees || matches!(change.level, Level::Standard | Level::Extended),
        "Desk worktrees require standard or extended access"
    );
    let repo = Repository::open(&change.repo)?;
    let harness = change
        .harness
        .as_deref()
        .map(|p| trusted_program(p, &repo.root))
        .transpose()?;
    ensure!(
        change.level != Level::Revoke || harness.is_none(),
        "revoke does not accept a Harness program"
    );
    ensure!(
        io::stdin().is_terminal() && io::stderr().is_terminal(),
        "confirm MCP access in an interactive terminal"
    );
    let scope = match change.level {
        Level::Local => {
            "Local Only. Only use with trusted offline clients. Includes code, rules, memory and plans."
        }
        Level::Standard => {
            "Standard. Clients can forward code and rules to the cloud. Excludes memory and plans."
        }
        Level::Extended => {
            "Extended. Clients can forward code, rules, memory and plans to the cloud."
        }
        Level::Revoke => "Revoke MCP access for all clients of this repository.",
    };
    eprintln!("Repository {:?}\nHarness {:?}\n{scope}", repo.root, harness);
    if change.desk_worktrees {
        eprintln!(
            "Enable FLOW MCP for Desk agents in this repository and all linked worktrees under the selected Desk worktree folder, including manually created worktrees. Uncommitted code may be forwarded to cloud providers."
        );
    } else {
        eprintln!("Desk worktree sharing is off.");
    }
    eprintln!("Secret detection may miss data. Already delivered copies cannot be recalled.");
    eprint!("Type yes to confirm: ");
    io::stderr().flush()?;
    let mut confirmation = String::new();
    io::stdin().read_line(&mut confirmation)?;
    ensure!(
        confirmation.trim() == "yes",
        "cancelled, permissions unchanged"
    );
    let local_key = if change.level == Level::Local {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes)
            .map_err(|_| anyhow::anyhow!("cannot generate a local MCP key"))?;
        Some(format!("floc_{:032x}", u128::from_le_bytes(bytes)))
    } else {
        None
    };
    repo.save(&Grant {
        desk_worktrees: change.desk_worktrees,
        local_key: local_key.clone(),
        root: repo.root.clone(),
        level: change.level,
        harness,
    })?;
    if let Some(key) = local_key {
        eprintln!(
            "Set FLOW_MCP_LOCAL_KEY={key} only in the trusted offline client configuration. Do not export it globally."
        );
    }
    eprintln!("MCP permissions updated.");
    Ok(())
}

fn finish(result: anyhow::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => return reject(&error),
    };
    let command = match cli.command {
        Entry::Core(command) => command,
        Entry::Handoff(options) => return finish(options.run()),
        Entry::McpAccess(change_request) => return finish(change(change_request)),
        Entry::Mcp { repo } => {
            return finish(mcp_access::Repository::open(&repo).and_then(|repository| {
                mcp_protocol::serve(repository, std::io::stdin().lock(), stdout().lock())
                    .map_err(Into::into)
            }));
        }
    };
    start_log(cli.verbose);
    let request = Request::start(command.name());
    let _span = tracing::error_span!("run", request_id = request.id).entered();
    let json = command.wants_json();
    let printed = match command.run() {
        Ok(answer) => succeed(&request, answer, json),
        Err(error) => return fail(&request, &error, json),
    };
    match printed {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&request, &error, false),
    }
}

fn reject(error: &clap::Error) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args
        .iter()
        .find(|arg| Cli::command().find_subcommand(arg).is_some())
        .is_some_and(|name| matches!(name.as_str(), "mcp" | "mcp-access" | "handoff"))
        || !error.use_stderr()
        || !args.iter().any(|arg| arg == "--json")
    {
        error.exit();
    }
    let command = args
        .iter()
        .find(|arg| Cli::command().find_subcommand(arg).is_some())
        .map_or("flow-local", String::as_str);
    let rendered = error.to_string();
    let summary = rendered.split("\n\n").next().unwrap_or(&rendered);
    let message = summary.trim_start_matches("error: ");
    let failure = Error::new(ErrorCode::InvalidArgument, message);
    fail(&Request::start(command), &failure, true)
}

fn start_log(verbose: u8) {
    let level = match verbose {
        0 => LevelFilter::WARN,
        1 => LevelFilter::INFO,
        _ => LevelFilter::DEBUG,
    };
    tracing_subscriber::fmt()
        .with_max_level(level)
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .without_time()
        .init();
}

fn succeed(request: &Request, answer: Answer, json: bool) -> Result<()> {
    if json {
        let result = Success {
            data: answer.data,
            meta: request.meta(Some(answer.workspace), answer.page),
            warnings: answer.warnings,
        };
        return if answer.model_terms.is_some() {
            print_json(&SearchSuccess {
                result,
                model_terms: answer.model_terms,
            })
        } else {
            print_json(&result)
        };
    }
    print(&answer.text)?;
    for warning in answer.warnings {
        eprintln!("warning: {}", warning.message);
    }
    Ok(())
}

fn fail(request: &Request, error: &Error, json: bool) -> ExitCode {
    let code = ExitCode::from(error.code.exit_code());
    if json {
        let failure = Failure {
            error: error.into(),
            meta: request.meta(None, None),
        };
        if print_json(&failure).is_ok() {
            return code;
        }
    }
    eprintln!("error[{}]: {error}", error.code);
    for cause in error.causes() {
        eprintln!("  caused by: {cause}");
    }
    if let Some(hint) = error.code.hint() {
        eprintln!("  hint: {hint}");
    }
    code
}

fn print_json(value: &impl Serialize) -> Result<()> {
    let text = serde_json::to_string_pretty(value).map_err(internal)?;
    print(&format!("{text}\n"))
}

fn print(text: &str) -> Result<()> {
    let mut out = stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => {
            Err(Error::new(ErrorCode::Internal, "cannot write the result").caused_by(error))
        }
        _ => Ok(()),
    }
}
