use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, IsTerminal, Read, Write};
use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use clap::{Args, Subcommand};
use flow_local::handoff::Handoff;
use flow_local::handoff_store::HandoffStore;

#[derive(Args)]
pub struct Options {
    #[arg(
        long,
        global = true,
        default_value = ".",
        help = "Stable project directory shared by these tasks"
    )]
    repo: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    #[command(about = "Validate one v1 JSON handoff from stdin without saving")]
    Check,
    #[command(about = "Review v1 JSON from stdin and confirm on the terminal")]
    Save,
    #[command(about = "List saved task IDs and reported status")]
    List,
    #[command(about = "Show a checkpoint and its reported verification history")]
    Show { task: String },
    #[command(about = "Write the unwrapped v1 JSON to stdout")]
    Export { task: String },
    #[command(about = "Review and confirm removal of a checkpoint")]
    Delete { task: String },
}

fn input() -> Result<Handoff> {
    ensure!(!io::stdin().is_terminal(), "pipe one JSON handoff to stdin");
    Handoff::read(io::stdin().lock())
}

impl Options {
    pub fn run(self) -> Result<()> {
        let store = || HandoffStore::for_repo(&self.repo);
        let load = |store: &HandoffStore, task: &str| {
            store
                .load(task)?
                .context("no saved handoff for this repository and task")
        };
        match self.action {
            Action::Check => {
                input()?;
                writeln!(
                    io::stdout(),
                    "Valid handoff v1. Verify all claims before use."
                )?;
            }
            Action::Save => {
                let next = input()?;
                let store = store()?;
                let previous = store.load(next.task_id())?;
                confirm(&store, previous.as_ref(), Some(&next))?;
            }
            Action::List => {
                let entries = store()?.list()?;
                let mut output = io::stdout().lock();
                if entries.is_empty() {
                    writeln!(output, "No handoffs for this repository.")?;
                }
                for (id, status) in entries {
                    writeln!(output, "{id:?}  {status}")?;
                }
            }
            Action::Show { task } => {
                let record = load(&store()?, &task)?;
                let mut output = io::stdout().lock();
                writeln!(
                    output,
                    "Reported history only. Verify the current worktree and tests."
                )?;
                writeln!(output, "{}", preview(&record)?)?;
            }
            Action::Export { task } => {
                let record = load(&store()?, &task)?;
                let mut output = io::stdout().lock();
                serde_json::to_writer(&mut output, &record)?;
                output.flush()?;
            }
            Action::Delete { task } => {
                let store = store()?;
                let record = load(&store, &task)?;
                confirm(&store, Some(&record), None)?;
            }
        }
        Ok(())
    }
}

fn preview(record: &Handoff) -> Result<String> {
    let json = serde_json::to_string_pretty(record)?;
    let mut display = String::new();
    for ch in json.chars() {
        if ch == '\n' || ch.is_ascii_graphic() || ch == ' ' {
            display.push(ch);
        } else {
            display.extend(ch.escape_debug());
        }
    }
    Ok(display)
}

fn confirm(store: &HandoffStore, previous: Option<&Handoff>, next: Option<&Handoff>) -> Result<()> {
    ensure!(
        io::stderr().is_terminal(),
        "confirm changes in an interactive terminal"
    );
    let mut tty = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .context("cannot open interactive terminal")?;
    ensure!(tty.is_terminal(), "expected an interactive terminal");
    if let Some(record) = previous {
        writeln!(tty, "Current handoff\n{}", preview(record)?)?;
    }
    if let Some(record) = next {
        writeln!(tty, "New handoff\n{}", preview(record)?)?;
    }
    let action = match (previous, next) {
        (_, None) => "Delete",
        (Some(_), _) => "Replace",
        _ => "Save",
    };
    let id = next.or(previous).context("missing task")?.task_id();
    writeln!(
        tty,
        "{action} task {id:?} for {:?} in ~/.flow-local/handoffs?",
        store.root()
    )?;
    writeln!(
        tty,
        "Only one copy is kept until replaced or deleted. Check for sensitive content."
    )?;
    write!(tty, "Type yes to confirm: ")?;
    tty.flush()?;
    let mut answer = String::new();
    BufReader::new(&tty).take(16).read_line(&mut answer)?;
    ensure!(
        matches!(answer.as_str(), "yes\n" | "yes\r\n"),
        "cancelled, no changes made"
    );
    store.change(previous, next)?;
    writeln!(
        tty,
        "Handoff {}.",
        if next.is_some() { "saved" } else { "deleted" }
    )?;
    Ok(())
}
