use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use flow_local::error::{Error, ErrorCode, Result};
use flow_terminal::{Supervisor, Terminal, TerminalConfig};
use serde::Serialize;
use serde_json::{Value, json};

use crate::terminal_config::described;

const COPIED_OUTPUT: usize = 64 * 1024;
const SHELL: &str = "/bin/sh";
const NAME: &str = "command";
const CHECK_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandState {
    Running,
    Done,
    Failed,
    Stopped,
    TimedOut,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WorktreeCommandInfo {
    pub terminal: u64,
    pub state: CommandState,
    pub exit_code: Option<u32>,
}

impl WorktreeCommandInfo {
    pub fn is_running(&self) -> bool {
        self.state == CommandState::Running
    }

    pub fn outcome(&self) -> String {
        match (self.state, self.exit_code) {
            (CommandState::Running, _) => "is still running".to_owned(),
            (CommandState::Stopped, _) => "was stopped".to_owned(),
            (CommandState::TimedOut, _) => "ran out of time".to_owned(),
            (_, Some(code)) => format!("ended with exit code {code}"),
            (_, None) => "ended without an exit code".to_owned(),
        }
    }
}

#[derive(Clone)]
pub struct WorktreeCommand {
    terminal: Terminal,
    cut_short: Arc<Mutex<Option<CommandState>>>,
}

impl WorktreeCommand {
    pub fn open(
        supervisor: &Supervisor,
        folder: &Path,
        command: Option<&str>,
        notes: &[String],
        path: Option<&str>,
    ) -> Result<Self> {
        let heading = heading(command, notes);
        let mut config = described(TerminalConfig::new(folder))
            .program(SHELL, &["-c".to_owned(), command.unwrap_or(":").to_owned()])
            .copying_last(COPIED_OUTPUT)
            .note(json!({ NAME: {} }))
            .outliving_its_end()
            .heading(&heading);
        if let Some(path) = path {
            config = config.environment("PATH", path);
        }
        let terminal = supervisor.open(config).map_err(|error| {
            Error::new(
                ErrorCode::Internal,
                "cannot open the worktree command terminal",
            )
            .caused_by(error)
        })?;
        Ok(Self {
            terminal,
            cut_short: Arc::default(),
        })
    }

    pub(crate) fn is_noted(note: &Value) -> bool {
        note.get(NAME).is_some()
    }

    pub(crate) fn resumed(terminal: Terminal) -> Self {
        Self {
            terminal,
            cut_short: Arc::default(),
        }
    }

    pub fn info(&self) -> WorktreeCommandInfo {
        let (state, exit_code) = match self.terminal.try_exit_status() {
            Ok(None) => (CommandState::Running, None),
            Ok(Some(status)) => {
                let exit_code = status.signal().is_none().then_some(status.exit_code());
                let own = if exit_code == Some(0) {
                    CommandState::Done
                } else {
                    CommandState::Failed
                };
                (self.cut_short().unwrap_or(own), exit_code)
            }
            Err(_) => (CommandState::Failed, None),
        };
        WorktreeCommandInfo {
            terminal: self.terminal.id(),
            state,
            exit_code,
        }
    }

    pub fn terminal(&self) -> &Terminal {
        &self.terminal
    }

    pub fn copied_output(&self) -> String {
        let copy = match self.terminal.output_copy() {
            Ok(copy) => copy,
            Err(error) => return format!("[the output could not be read: {error}]"),
        };
        let text: String = String::from_utf8_lossy(&copy.bytes)
            .chars()
            .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
            .collect();
        match copy.discarded {
            0 => text,
            bytes => format!("[the first {bytes} bytes were left out]\n{text}"),
        }
    }

    pub fn stop(&self) -> Result<()> {
        self.end(CommandState::Stopped)
    }

    pub fn finish(&self, limit: Option<Duration>) -> WorktreeCommandInfo {
        let started = Instant::now();
        while self.info().is_running() {
            if limit.is_some_and(|limit| started.elapsed() >= limit) {
                self.report(self.end(CommandState::TimedOut));
                return self.info();
            }
            thread::sleep(CHECK_INTERVAL);
        }
        self.report(self.close());
        self.info()
    }

    fn end(&self, state: CommandState) -> Result<()> {
        {
            let mut cut_short = self.cut_short();
            if !matches!(self.terminal.try_exit_status(), Ok(None)) {
                return Ok(());
            }
            cut_short.get_or_insert(state);
        }
        self.close()
    }

    fn close(&self) -> Result<()> {
        self.terminal.close().map_err(|error| {
            Error::new(
                ErrorCode::Internal,
                "cannot stop every process of the worktree command",
            )
            .caused_by(error)
        })
    }

    fn report(&self, result: Result<()>) {
        if let Err(error) = result {
            eprintln!("worktree command {}: {error}", self.terminal.id());
        }
    }

    fn cut_short(&self) -> MutexGuard<'_, Option<CommandState>> {
        self.cut_short
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn heading(command: Option<&str>, notes: &[String]) -> String {
    let command = command.map(|command| format!("$ {command}"));
    notes
        .iter()
        .chain(&command)
        .flat_map(|text| text.lines())
        .map(|line| {
            let shown: String = line
                .chars()
                .map(|character| {
                    if character.is_control() {
                        ' '
                    } else {
                        character
                    }
                })
                .collect();
            format!("{shown}\r\n")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::heading;

    #[test]
    fn dòng_đầu_nêu_ghi_chú_rồi_lệnh_và_bỏ_ký_tự_điều_khiển() {
        let notes = ["Missing copy files: a\u{1b}[2J".to_owned()];
        assert_eq!(
            heading(Some("npm ci\nnpm test"), &notes),
            "Missing copy files: a [2J\r\n$ npm ci\r\nnpm test\r\n"
        );
        assert_eq!(heading(None, &[]), "");
    }
}
