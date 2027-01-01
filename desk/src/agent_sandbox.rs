use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::{LinkedGit, linked_git};
use flow_terminal::{OutputCopy, TerminalConfig, TerminalError};

use crate::agent_launch::AgentDefinition;
use crate::agent_launch::{Family, Network, StateFolder, home};
use crate::closed_paths::ClosedPaths;

pub const SANDBOX_PROGRAM: &str = "/usr/bin/sandbox-exec";
const REPORT_START: &str = "sandbox-exec: ";
const FAILED_EXIT_CODES: [u32; 2] = [65, 71];
const OWNER_ONLY_FOLDER: u32 = 0o700;
const ZSH_TEMPORARY_PREFIX: &str = "TMPPREFIX";
const GIT_FOLDERS: [&str; 3] = ["objects", "refs", "logs"];
const GIT_FILES: [&str; 3] = ["packed-refs", "packed-refs.lock", "packed-refs.new"];
const SSH_FOLDER: &str = ".ssh";
const SSH_READABLE: [&str; 2] = ["config", "known_hosts"];
const GIT_POINTERS: [&str; 3] = ["commondir", "gitdir", "config.worktree"];
const TERMINAL_DEVICES: &str = r#"(allow file-write*
  (literal "/dev/null")
  (literal "/dev/tty")
  (literal "/dev/ptmx")
  (literal "/dev/dtracehelper")
  (regex #"^/dev/ttys[0-9]+$"))"#;

static NEXT_FOLDER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub(crate) struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn kept_at(path: PathBuf) -> Self {
        Self(path)
    }

    fn create() -> Result<Self> {
        let parent = resolved(&std::env::temp_dir())?;
        loop {
            let number = NEXT_FOLDER.fetch_add(1, Ordering::Relaxed);
            let folder = parent.join(format!("flow-agent-{}-{number}", std::process::id()));
            match fs::DirBuilder::new()
                .mode(OWNER_ONLY_FOLDER)
                .create(&folder)
            {
                Ok(()) => return Ok(Self(folder)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(
                        unavailable(format!("cannot create {}", folder.display())).caused_by(error)
                    );
                }
            }
        }
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0)
            && error.kind() != io::ErrorKind::NotFound
        {
            eprintln!("cannot remove {}: {error}", self.0.display());
        }
    }
}

#[derive(Default)]
struct WritableArea {
    folders: Vec<PathBuf>,
    prefixes: Vec<PathBuf>,
    files: Vec<PathBuf>,
    read_only: Vec<PathBuf>,
    closed: Option<PathBuf>,
    unread: BTreeSet<PathBuf>,
    ssh: BTreeSet<PathBuf>,
}

pub(crate) struct Shut<'a> {
    pub(crate) host_folder: Option<&'a Path>,
    pub(crate) paths: &'a ClosedPaths,
}

pub(crate) struct AgentSandbox {
    program: PathBuf,
    profile: String,
    environment: Vec<(&'static str, String)>,
    temporary: TemporaryFolder,
}

impl AgentSandbox {
    pub(crate) fn new(
        program: &Path,
        definition: &AgentDefinition,
        environment: &BTreeMap<String, String>,
        worktree: &Path,
        run_in: &Path,
        hook_state: &Path,
        shut: &Shut<'_>,
    ) -> Result<Self> {
        require(program.is_file(), ErrorCode::Internal, || {
            format!(
                "cannot sandbox the agent: {} is missing, so the agent was not started",
                program.display()
            )
        })?;
        let home = resolved(&home(environment)?)?;
        let worktree = resolved(worktree)?;
        require(
            resolved(run_in)?.starts_with(&worktree),
            ErrorCode::InvalidArgument,
            || {
                format!(
                    "cannot sandbox the agent: {} is outside the worktree {}",
                    run_in.display(),
                    worktree.display()
                )
            },
        )?;
        let mut area = WritableArea::default();
        let states = Family::of(definition).map_or(&[][..], Family::state);
        for state in states {
            area.add_state(state, environment, &home)?;
        }
        area.add_linked_git(&worktree);
        area.folders.push(worktree);
        area.files.push(sibling(hook_state)?);
        area.closed = shut.host_folder.map(resolved).transpose()?;
        area.close(&home, shut.paths)?;
        for folder in &area.folders {
            require(
                !home.starts_with(folder),
                ErrorCode::InvalidArgument,
                || {
                    format!(
                        "cannot sandbox the agent: {} contains the home folder",
                        folder.display()
                    )
                },
            )?;
        }
        let temporary = TemporaryFolder::create()?;
        let shown = text(&temporary.0)?;
        let mut variables = vec![
            ("TMPDIR", shown.to_owned()),
            (ZSH_TEMPORARY_PREFIX, format!("{shown}/zsh")),
        ];
        variables.extend(
            states
                .iter()
                .filter_map(|state| state.temporary_variable)
                .map(|name| (name, shown.to_owned())),
        );
        area.folders.push(temporary.0.clone());
        Ok(Self {
            program: program.to_path_buf(),
            profile: profile(&area, Network::of(definition))?,
            environment: variables,
            temporary,
        })
    }

    pub(crate) fn confine(
        self,
        config: TerminalConfig,
        program: &Path,
        arguments: &[String],
    ) -> Result<(TerminalConfig, TemporaryFolder)> {
        let mut words = vec!["-p".to_owned(), self.profile, text(program)?.to_owned()];
        words.extend(arguments.iter().cloned());
        let config = self.environment.into_iter().fold(
            config.program(self.program, &words),
            |config, (name, value)| config.environment(name, value),
        );
        Ok((config, self.temporary))
    }
}

pub(crate) fn failure(
    exit_code: u32,
    output: impl FnOnce() -> std::result::Result<OutputCopy, TerminalError>,
) -> Option<String> {
    if !FAILED_EXIT_CODES.contains(&exit_code) {
        return None;
    }
    let output = match output() {
        Ok(output) => output,
        Err(error) => {
            return Some(format!(
                "the agent ended with exit code {exit_code} and its output could not be read: {error}"
            ));
        }
    };
    if output.discarded > 0 {
        return None;
    }
    let printed = String::from_utf8_lossy(&output.bytes);
    let reason = printed.trim().strip_prefix(REPORT_START)?;
    let reason = reason.lines().next().unwrap_or_default().trim();
    Some(format!(
        "the sandbox refused to start the agent, so it did not run: {reason}"
    ))
}

impl WritableArea {
    fn close(&mut self, home: &Path, paths: &ClosedPaths) -> Result<()> {
        let own = std::env::var_os("HOME").and_then(|home| PathBuf::from(home).canonicalize().ok());
        let homes: BTreeSet<_> = own.into_iter().chain([home.to_owned()]).collect();
        for closed in &paths.closed {
            for home in &homes {
                let path = home.join(&closed.path);
                let places = path.canonicalize().into_iter().chain([path]);
                for place in places {
                    if let Some(needed) = self
                        .folders
                        .iter()
                        .find(|folder| folder.starts_with(&place))
                    {
                        return Err(Error::new(
                            ErrorCode::InvalidArgument,
                            format!(
                                "cannot sandbox the agent: it needs {}, but ~/{} is closed to agents in Settings",
                                needed.display(),
                                closed.path
                            ),
                        ));
                    }
                    if closed.path == SSH_FOLDER {
                        self.ssh.insert(place.clone());
                    }
                    self.unread.insert(place);
                }
            }
        }
        Ok(())
    }

    fn add_linked_git(&mut self, worktree: &Path) {
        let marker = worktree.join(".git");
        if !marker.is_file() {
            return;
        }
        match linked_git(worktree) {
            Ok(LinkedGit { common, admin }) => {
                self.folders
                    .extend(GIT_FOLDERS.map(|name| common.join(name)));
                self.files.extend(GIT_FILES.map(|name| common.join(name)));
                self.read_only
                    .extend(GIT_POINTERS.map(|name| admin.join(name)));
                self.folders.push(admin);
            }
            Err(error) => eprintln!(
                "the agent cannot write Git data of {}: {error:#}",
                worktree.display()
            ),
        }
        self.read_only.push(marker);
    }

    fn add_state(
        &mut self,
        state: &StateFolder,
        environment: &BTreeMap<String, String>,
        home: &Path,
    ) -> Result<()> {
        let default = home.join(state.folder);
        let value = environment
            .get(state.variable)
            .map(PathBuf::from)
            .or_else(|| std::env::var_os(state.variable).map(PathBuf::from));
        let chosen = state.chosen(value, home);
        require(chosen.is_absolute(), ErrorCode::InvalidArgument, || {
            format!(
                "cannot sandbox the agent: {} is not a full path",
                state.variable
            )
        })?;
        fs::create_dir_all(&chosen).map_err(|error| {
            unavailable(format!("cannot create {}", chosen.display())).caused_by(error)
        })?;
        if !state.is_writable {
            return Ok(());
        }
        let mut folders = vec![resolved(&chosen)?];
        if default.is_dir() {
            let default = resolved(&default)?;
            if !folders.contains(&default) {
                folders.push(default);
            }
        }
        for folder in &folders {
            self.read_only
                .extend(state.read_only.iter().map(|name| folder.join(name)));
        }
        self.prefixes
            .extend(state.home_prefixes.iter().map(|name| home.join(name)));
        self.folders.extend(folders);
        Ok(())
    }
}

fn profile(area: &WritableArea, network: Network) -> Result<String> {
    let folders = filters("subpath", &area.folders)?;
    let roots = filters("literal", &area.folders)?;
    let mut rules = vec![
        "(version 1)".to_owned(),
        "(allow default)".to_owned(),
        "(deny appleevent-send)".to_owned(),
        "(deny lsopen)".to_owned(),
        "(deny file-write*)".to_owned(),
        TERMINAL_DEVICES.to_owned(),
        format!(
            "(allow file-write* {folders} {} {})",
            filters("prefix", &area.prefixes)?,
            filters("literal", &area.files)?
        ),
        format!("(deny file-write-unlink {roots})"),
    ];
    if !area.read_only.is_empty() {
        rules.push(format!(
            "(deny file-write* {})",
            filters("subpath", &area.read_only)?
        ));
    }
    if network == Network::Local {
        rules.extend([
            "(deny network*)".to_owned(),
            r#"(deny mach-lookup (global-name-prefix "com.apple.nsurlsessiond"))"#.to_owned(),
            r#"(allow network-bind network-inbound (local ip "localhost:*"))"#.to_owned(),
            r#"(allow network-outbound (remote ip "localhost:*"))"#.to_owned(),
            format!("(allow network* {folders})"),
        ]);
    }
    if !area.unread.is_empty() {
        rules.push(format!(
            "(deny file-read* {})",
            filters("subpath", &area.unread)?
        ));
    }
    for ssh in &area.ssh {
        let readable: Vec<_> = SSH_READABLE.iter().map(|name| ssh.join(name)).collect();
        rules.push(format!(
            "(allow file-read* {} (require-all (subpath {}) (regex #\"[.]pub$\")))",
            filters("literal", &readable)?,
            quoted(ssh)?
        ));
    }
    if let Some(closed) = &area.closed {
        let closed = format!("(subpath {})", quoted(closed)?);
        rules.extend([
            format!("(deny network* {closed})"),
            format!("(deny file-read* file-write* {closed})"),
        ]);
    }
    Ok(rules.join("\n"))
}

fn filters<'a>(kind: &str, paths: impl IntoIterator<Item = &'a PathBuf>) -> Result<String> {
    let filters = paths
        .into_iter()
        .map(|path| Ok(format!("({kind} {})", quoted(path)?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(filters.join(" "))
}

fn quoted(path: &Path) -> Result<String> {
    let escaped = text(path)?.replace('\\', r"\\").replace('"', r#"\""#);
    Ok(format!("\"{escaped}\""))
}

fn text(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| unavailable(format!("the path {} is not UTF-8", path.display())))
}

fn resolved(path: &Path) -> Result<PathBuf> {
    path.canonicalize()
        .map_err(|error| unavailable(format!("cannot open {}", path.display())).caused_by(error))
}

fn sibling(file: &Path) -> Result<PathBuf> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Err(unavailable(format!("{} is not a file", file.display())));
    };
    Ok(resolved(folder)?.join(name))
}

fn unavailable(reason: String) -> Error {
    Error::new(
        ErrorCode::Internal,
        format!("cannot sandbox the agent: {reason}"),
    )
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{WritableArea, profile};
    use crate::agent_launch::AgentDefinition;
    use crate::agent_launch::{Family, Network};

    #[test]
    fn chỉ_agent_tại_máy_bị_giới_hạn_mạng() {
        let area = WritableArea {
            folders: vec![PathBuf::from("/work")],
            ..WritableArea::default()
        };
        let of = |network| profile(&area, network).unwrap();
        assert!(!of(Network::Cloud).contains("network"));
        assert!(of(Network::Local).contains("(deny network*)"));
    }

    #[test]
    fn nơi_chạy_mạng_lấy_từ_adapter_và_nhãn_tại_máy_luôn_bị_giới_hạn() {
        let of = |program: &str, provider| {
            Network::of(&AgentDefinition::new("alias", Path::new(program), provider))
        };
        assert_eq!(of("claude", "Anthropic"), Network::Cloud);
        assert_eq!(of("codex", "OpenAI"), Network::Cloud);
        assert_eq!(of("claude", "local"), Network::Local);
        assert_eq!(of("other", "Example"), Network::Cloud);
        assert_eq!(of("other", " Tại Máy "), Network::Local);
        assert_eq!(of(Family::Sample.name(), "Example"), Network::Local);
    }
}
