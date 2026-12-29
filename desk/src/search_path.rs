use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::output::ErrorBody;
use flow_terminal::{Supervisor, TerminalConfig};

use crate::command_words::is_bare_name;
use crate::terminal_config::described;

pub const LOGIN_SHELL_LIMIT: Duration = Duration::from_secs(3);
const OUTPUT_LIMIT: usize = 256 * 1024;
const PROBE_VARIABLE: &str = "FLOW_SHELL_PATH_PROBE";
const BEGIN: &str = "flow-path-begin";
const END: &str = "flow-path-end";

#[derive(Clone)]
pub struct SearchPath {
    login: Option<LoginShell>,
}

#[derive(Clone)]
struct LoginShell {
    program: PathBuf,
    limit: Duration,
    answer: Arc<OnceLock<std::result::Result<String, ErrorBody>>>,
}

impl LoginShell {
    fn answer(&self) -> &std::result::Result<String, ErrorBody> {
        self.answer.get_or_init(|| {
            read_login_path(&self.program, self.limit).map_err(|error| (&error).into())
        })
    }
}

impl SearchPath {
    pub fn inherited() -> Self {
        Self { login: None }
    }

    pub fn of_login_shell(program: PathBuf, limit: Duration) -> Self {
        let shell = LoginShell {
            program,
            limit,
            answer: Arc::default(),
        };
        let early = shell.clone();
        thread::spawn(move || {
            early.answer();
        });
        Self { login: Some(shell) }
    }

    pub fn login(&self) -> Option<&str> {
        self.login.as_ref()?.answer().as_deref().ok()
    }

    pub fn problem(&self) -> Option<&ErrorBody> {
        self.login.as_ref()?.answer().as_ref().err()
    }

    pub fn locate(&self, program: &Path) -> Option<PathBuf> {
        self.locate_file(program).map(|(path, _)| path)
    }

    pub(crate) fn locate_file(&self, program: &Path) -> Option<(PathBuf, Metadata)> {
        if program.is_absolute() {
            return file_metadata(program).map(|metadata| (program.to_owned(), metadata));
        }
        is_bare_name(program)
            .then(|| self.find_file(program.to_str()?))
            .flatten()
    }

    pub fn find(&self, name: &str) -> Option<PathBuf> {
        self.find_file(name).map(|(path, _)| path)
    }

    fn find_file(&self, name: &str) -> Option<(PathBuf, Metadata)> {
        let path = match self.login() {
            Some(path) => path.into(),
            None => std::env::var_os("PATH")?,
        };
        std::env::split_paths(&path)
            .filter(|folder| folder.is_absolute())
            .map(|folder| folder.join(name))
            .find_map(|file| file_metadata(&file).map(|metadata| (file, metadata)))
    }
}

fn file_metadata(path: &Path) -> Option<Metadata> {
    path.metadata().ok().filter(Metadata::is_file)
}

fn read_login_path(shell: &Path, limit: Duration) -> Result<String> {
    require(
        shell.is_absolute() && shell.is_file(),
        ErrorCode::Internal,
        || format!("the login shell {} cannot be started", shell.display()),
    )?;
    let folder = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_dir())
        .unwrap_or_else(|| PathBuf::from("/"));
    let command = format!("echo {BEGIN}; /usr/bin/printenv PATH; echo {END}");
    let deadline = Instant::now() + limit;
    let supervisor = Supervisor::new(OUTPUT_LIMIT);
    let output = supervisor
        .open(
            described(TerminalConfig::new(folder))
                .program(shell, &["-ilc".to_owned(), command])
                .environment(PROBE_VARIABLE, "1"),
        )
        .and_then(|terminal| {
            let mut output = Vec::new();
            while !holds(&output, END) {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Ok(None);
                }
                match terminal.next_output(left)? {
                    Some(bytes) if output.len() < OUTPUT_LIMIT => output.extend(bytes),
                    _ => break,
                }
            }
            Ok(Some(output))
        });
    thread::spawn(move || drop(supervisor));
    let output = output
        .map_err(|error| {
            Error::new(
                ErrorCode::Internal,
                format!("cannot ask the login shell {} for PATH", shell.display()),
            )
            .caused_by(error)
        })?
        .ok_or_else(|| {
            Error::new(
                ErrorCode::Internal,
                format!(
                    "the login shell {} did not print PATH within {limit:?}",
                    shell.display()
                ),
            )
        })?;
    printed_path(&output).ok_or_else(|| {
        Error::new(
            ErrorCode::Internal,
            format!("the login shell {} did not print PATH", shell.display()),
        )
    })
}

fn holds(output: &[u8], line: &str) -> bool {
    output
        .windows(line.len())
        .any(|window| window == line.as_bytes())
}

fn printed_path(output: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(output).ok()?;
    let (_, after) = text.split_once(BEGIN)?;
    let (path, _) = after.split_once(END)?;
    let path = path.trim_matches(['\r', '\n']);
    (!path.is_empty() && !path.contains(char::is_control)).then(|| path.to_owned())
}
