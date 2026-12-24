use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_terminal::{Supervisor, Terminal, TerminalConfig};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const IDLE_AFTER: Duration = Duration::from_secs(8);
const OUTPUT_LIMIT: usize = 16 * 1024;

#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct AgentDefinition {
    pub name: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub provider: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema, Serialize)]
pub struct AgentSettings {
    #[serde(default)]
    pub worktree_directory: Option<PathBuf>,
    #[serde(default)]
    pub agents: Vec<AgentDefinition>,
    #[serde(flatten)]
    pub other: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentInfo {
    pub name: String,
    pub provider: String,
    pub enabled: bool,
    pub program_found: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentSessionInfo {
    pub id: u64,
    pub name: String,
    pub provider: String,
    pub branch: String,
    pub worktree: String,
    pub state: String,
    pub exit_code: Option<u32>,
    pub last_output: String,
    pub discarded_output_bytes: u64,
    pub error: Option<String>,
}

pub struct WorktreeManager;

#[derive(Clone)]
pub struct AgentRegistry {
    settings_path: PathBuf,
}

impl AgentRegistry {
    pub fn new(settings_path: PathBuf) -> Self {
        Self { settings_path }
    }

    pub fn settings(&self) -> Result<AgentSettings> {
        if self.settings_path.exists() {
            load_settings(&self.settings_path)
        } else {
            Ok(AgentSettings::default())
        }
    }

    pub fn set_worktree_directory(&self, directory: &Path) -> Result<AgentSettings> {
        let directory = directory.canonicalize().map_err(|error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot open worktree directory",
            )
            .caused_by(error)
        })?;
        require(directory.is_dir(), ErrorCode::WorkspaceUnreadable, || {
            "worktree path is not a directory".to_owned()
        })?;
        let mut settings = self.settings()?;
        settings.worktree_directory = Some(directory);
        self.write_settings(&settings)?;
        Ok(settings)
    }

    pub fn set_agent_enabled(&self, name: &str, enabled: bool) -> Result<AgentSettings> {
        let mut settings = self.settings()?;
        let mut definitions = settings.definitions();
        let definition = definitions
            .iter_mut()
            .find(|agent| agent.name == name)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    "agent is not configured or was not found in PATH",
                )
            })?;
        definition.enabled = enabled;
        settings.agents = definitions;
        self.write_settings(&settings)?;
        Ok(settings)
    }

    fn write_settings(&self, settings: &AgentSettings) -> Result<()> {
        let parent = self.settings_path.parent().ok_or_else(|| {
            Error::new(ErrorCode::Internal, "settings path has no parent directory")
        })?;
        fs::create_dir_all(parent).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot create settings directory").caused_by(error)
        })?;
        let temporary = self.settings_path.with_extension("json.tmp");
        let contents = serde_json::to_vec_pretty(settings).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot encode user settings").caused_by(error)
        })?;
        fs::write(&temporary, contents).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot write temporary settings file").caused_by(error)
        })?;
        fs::rename(&temporary, &self.settings_path).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot replace user settings file").caused_by(error)
        })?;
        Ok(())
    }
}

impl WorktreeManager {
    pub fn new() -> Self {
        Self
    }

    pub fn create(
        &self,
        repository: &Path,
        directory: &Path,
        name: &str,
        base: &str,
    ) -> Result<PathBuf> {
        let repository = canonical_repository(repository)?;
        validate_name(name)?;
        validate_branch(base)?;
        let directory = directory.canonicalize().map_err(|error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot open worktree directory",
            )
            .caused_by(error)
        })?;
        require(directory.is_dir(), ErrorCode::WorkspaceUnreadable, || {
            "worktree path is not a directory".to_owned()
        })?;
        let branch = format!("agent/{name}");
        let path = directory.join(name);
        require(!path.exists(), ErrorCode::InvalidArgument, || {
            "agent worktree path already exists".to_owned()
        })?;
        safe_git(
            &repository,
            &[
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/{base}"),
            ],
        )?;
        safe_git(
            &repository,
            &[
                "worktree",
                "add",
                "-b",
                &branch,
                path.to_string_lossy().as_ref(),
                base,
            ],
        )?;
        Ok(path)
    }

    pub fn remove(&self, repository: &Path, worktree: &Path, confirmed: bool) -> Result<()> {
        let repository = canonical_repository(repository)?;
        let worktree = worktree.canonicalize().map_err(|error| {
            Error::new(ErrorCode::WorkspaceUnreadable, "cannot open agent worktree")
                .caused_by(error)
        })?;
        let records = safe_git(&repository, &["worktree", "list", "--porcelain"])?;
        let paths = records.split("\n\n").filter_map(|record| {
            record
                .lines()
                .find_map(|line| line.strip_prefix("worktree "))
        });
        let mut is_registered = false;
        let mut is_main = false;
        for path in paths {
            if Path::new(path).canonicalize().ok().as_deref() == Some(worktree.as_path()) {
                is_registered = true;
                is_main = Path::new(path).canonicalize().ok() == repository.canonicalize().ok();
                break;
            }
        }
        require(is_registered, ErrorCode::InvalidArgument, || {
            "path is not a worktree of the selected repository".to_owned()
        })?;
        require(!is_main, ErrorCode::InvalidArgument, || {
            "the primary worktree cannot be removed".to_owned()
        })?;
        let status = safe_git(
            &worktree,
            &["status", "--porcelain=v1", "--untracked-files=all"],
        )?;
        let changed = status.lines().filter(|line| !line.is_empty()).count();
        require(
            changed == 0 || confirmed,
            ErrorCode::InvalidArgument,
            || format!("worktree has {changed} changed files; confirmation is required"),
        )?;
        if changed == 0 {
            safe_git(
                &repository,
                &["worktree", "remove", worktree.to_string_lossy().as_ref()],
            )?;
        } else {
            safe_git(
                &repository,
                &[
                    "worktree",
                    "remove",
                    "--force",
                    worktree.to_string_lossy().as_ref(),
                ],
            )?;
        }
        Ok(())
    }
}

impl Default for WorktreeManager {
    fn default() -> Self {
        Self::new()
    }
}

pub struct AgentSupervisor {
    pty: Arc<Supervisor>,
    sessions: Mutex<HashMap<u64, RunningAgent>>,
}

struct RunningAgent {
    terminal: Terminal,
    name: String,
    provider: String,
    branch: String,
    worktree: PathBuf,
    output: String,
    discarded_output_bytes: u64,
    last_output: Instant,
    exit_code: Option<u32>,
    error: Option<String>,
}

impl Default for AgentSupervisor {
    fn default() -> Self {
        Self {
            pty: Arc::new(Supervisor::new(OUTPUT_LIMIT)),
            sessions: Mutex::new(HashMap::new()),
        }
    }
}

impl AgentSupervisor {
    pub fn with_pty(pty: Arc<Supervisor>) -> Self {
        Self {
            pty,
            sessions: Mutex::new(HashMap::new()),
        }
    }
}

impl AgentSupervisor {
    pub fn start(
        &self,
        definition: &AgentDefinition,
        branch: String,
        worktree: &Path,
    ) -> Result<u64> {
        require(definition.enabled, ErrorCode::InvalidArgument, || {
            "agent is disabled in settings".to_owned()
        })?;
        require(
            definition.program.is_file(),
            ErrorCode::InvalidArgument,
            || "configured agent program is unavailable".to_owned(),
        )?;
        let terminal = self
            .pty
            .open(TerminalConfig::new(worktree).program(&definition.program, &definition.arguments))
            .map_err(|error| {
                Error::new(ErrorCode::Internal, "cannot start configured agent").caused_by(error)
            })?;
        let id = terminal.id();
        self.sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                id,
                RunningAgent {
                    terminal,
                    name: definition.name.clone(),
                    provider: definition.provider.clone(),
                    branch,
                    worktree: worktree.to_path_buf(),
                    output: String::new(),
                    discarded_output_bytes: 0,
                    last_output: Instant::now(),
                    exit_code: None,
                    error: None,
                },
            );
        Ok(id)
    }

    pub fn list(&self) -> Vec<AgentSessionInfo> {
        let mut sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        sessions
            .values_mut()
            .map(|session| {
                match session.terminal.read_output(Duration::ZERO) {
                    Ok(bytes) if !bytes.is_empty() => {
                        session.last_output = Instant::now();
                        session.output.push_str(&String::from_utf8_lossy(&bytes));
                        if session.output.len() > OUTPUT_LIMIT {
                            let trim_to = session.output.len() - OUTPUT_LIMIT;
                            let boundary = session
                                .output
                                .char_indices()
                                .find_map(|(index, _)| (index >= trim_to).then_some(index))
                                .unwrap_or(session.output.len());
                            session.output.drain(..boundary);
                            session.discarded_output_bytes += boundary as u64;
                        }
                    }
                    Err(error) => session.error = Some(error.to_string()),
                    _ => {}
                }
                match session.terminal.try_exit_status() {
                    Ok(Some(status)) => session.exit_code = Some(status.exit_code()),
                    Err(error) => session.error = Some(error.to_string()),
                    _ => {}
                }
                let state = if session.error.is_some() {
                    "failed"
                } else if let Some(code) = session.exit_code {
                    if code == 0 { "exited" } else { "failed" }
                } else if session.last_output.elapsed() >= IDLE_AFTER {
                    "waiting"
                } else {
                    "running"
                };
                AgentSessionInfo {
                    id: session.terminal.id(),
                    name: session.name.clone(),
                    provider: session.provider.clone(),
                    branch: session.branch.clone(),
                    worktree: session.worktree.to_string_lossy().into_owned(),
                    state: state.to_owned(),
                    exit_code: session.exit_code,
                    last_output: session.output.clone(),
                    discarded_output_bytes: session.discarded_output_bytes
                        + session.terminal.discarded_bytes(),
                    error: session.error.clone(),
                }
            })
            .collect()
    }

    pub fn stop(&self, id: u64) -> Result<()> {
        let sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        let session = sessions.get(&id).ok_or_else(|| {
            Error::new(ErrorCode::InvalidArgument, "agent session does not exist")
        })?;
        session.terminal.close().map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot stop agent session").caused_by(error)
        })
    }

    pub fn has_running(&self) -> bool {
        self.list()
            .iter()
            .any(|session| session.state == "running" || session.state == "waiting")
    }
    pub fn stop_all(&self) {
        let ids: Vec<u64> = self
            .list()
            .into_iter()
            .filter(|session| session.state == "running" || session.state == "waiting")
            .map(|session| session.id)
            .collect();
        for id in ids {
            let _ = self.stop(id);
        }
    }

    pub fn session(&self, id: u64) -> Option<AgentSessionInfo> {
        self.list().into_iter().find(|session| session.id == id)
    }
}

pub struct AgentRuntime {
    pub registry: AgentRegistry,
    pub supervisor: AgentSupervisor,
    worktrees: WorktreeManager,
}

impl AgentRuntime {
    pub fn new(registry: AgentRegistry) -> Self {
        Self::with_pty(registry, Arc::new(Supervisor::new(OUTPUT_LIMIT)))
    }

    pub fn with_pty(registry: AgentRegistry, pty: Arc<Supervisor>) -> Self {
        Self {
            registry,
            supervisor: AgentSupervisor::with_pty(pty),
            worktrees: WorktreeManager::new(),
        }
    }

    pub fn create_and_start(
        &self,
        repository: &Path,
        agent: &str,
        name: &str,
        base: &str,
    ) -> Result<AgentSessionInfo> {
        let settings = self.registry.settings()?;
        let worktree_directory = settings.worktree_directory.as_deref().ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "choose a worktree directory in settings first",
            )
        })?;
        let definition = settings
            .definitions()
            .into_iter()
            .find(|item| item.name == agent)
            .ok_or_else(|| Error::new(ErrorCode::InvalidArgument, "agent is not configured"))?;
        let path = self
            .worktrees
            .create(repository, worktree_directory, name, base)?;
        match self
            .supervisor
            .start(&definition, format!("agent/{name}"), &path)
        {
            Ok(id) => self
                .supervisor
                .session(id)
                .ok_or_else(|| Error::new(ErrorCode::Internal, "started agent session is missing")),
            Err(error) => {
                let _ = self.worktrees.remove(repository, &path, true);
                Err(error)
            }
        }
    }

    pub fn remove_worktree(&self, repository: &Path, id: u64, confirmed: bool) -> Result<()> {
        let session = self.supervisor.session(id).ok_or_else(|| {
            Error::new(ErrorCode::InvalidArgument, "agent session does not exist")
        })?;
        if session.state == "running" || session.state == "waiting" {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "stop the agent before removing its worktree",
            ));
        }
        self.worktrees
            .remove(repository, Path::new(&session.worktree), confirmed)
    }
}

pub fn load_settings(path: &Path) -> Result<AgentSettings> {
    let contents = fs::read_to_string(path).map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot read user settings").caused_by(error)
    })?;
    serde_json::from_str(&contents).map_err(|error| {
        Error::new(ErrorCode::InvalidArgument, "user settings file is invalid").caused_by(error)
    })
}

pub fn allowed_roots(
    opened_folder: Option<&Path>,
    settings: &AgentSettings,
) -> Result<Vec<PathBuf>> {
    let mut roots = Vec::new();
    if let Some(folder) = opened_folder {
        roots.push(folder.canonicalize().map_err(|error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot open selected folder",
            )
            .caused_by(error)
        })?);
    }
    let Some(worktree_directory) = settings.worktree_directory.as_deref() else {
        return Ok(roots);
    };
    let worktrees = worktree_directory.canonicalize().map_err(|error| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot open configured worktree directory",
        )
        .caused_by(error)
    })?;
    require(worktrees.is_dir(), ErrorCode::WorkspaceUnreadable, || {
        "configured worktree path is not a directory".to_owned()
    })?;
    if !roots.contains(&worktrees) {
        roots.push(worktrees);
    }
    Ok(roots)
}

pub fn configured_agents(settings: &AgentSettings) -> Vec<AgentInfo> {
    let mut agents = settings.agents.clone();
    for (name, provider) in [("claude", "Anthropic"), ("codex", "OpenAI")] {
        if !agents.iter().any(|agent| agent.name == name)
            && let Some(program) = find_program(name)
        {
            agents.push(AgentDefinition {
                name: name.to_owned(),
                program,
                arguments: Vec::new(),
                provider: provider.to_owned(),
                enabled: false,
            });
        }
    }
    agents
        .into_iter()
        .map(|agent| AgentInfo {
            name: agent.name,
            provider: agent.provider,
            enabled: agent.enabled,
            program_found: agent.program.is_file(),
        })
        .collect()
}

impl AgentSettings {
    pub fn definitions(&self) -> Vec<AgentDefinition> {
        let mut agents = self.agents.clone();
        for (name, provider) in [("claude", "Anthropic"), ("codex", "OpenAI")] {
            if !agents.iter().any(|agent| agent.name == name)
                && let Some(program) = find_program(name)
            {
                agents.push(AgentDefinition {
                    name: name.to_owned(),
                    program,
                    arguments: Vec::new(),
                    provider: provider.to_owned(),
                    enabled: false,
                });
            }
        }
        agents
    }
}

fn find_program(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|directory| directory.join(name))
        .find(|path| path.is_file())
}

fn canonical_repository(path: &Path) -> Result<PathBuf> {
    let root = path.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open repository").caused_by(error)
    })?;
    require(
        root.join(".git").exists(),
        ErrorCode::WorkspaceUnreadable,
        || "selected folder is not a git worktree".to_owned(),
    )?;
    Ok(root)
}

fn validate_name(name: &str) -> Result<()> {
    require(
        !name.is_empty()
            && name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "-_".contains(character)),
        ErrorCode::InvalidArgument,
        || "agent name may contain only letters, numbers, hyphens, and underscores".to_owned(),
    )
}

fn validate_branch(branch: &str) -> Result<()> {
    require(
        !branch.is_empty()
            && !branch.starts_with('-')
            && !branch.ends_with('/')
            && !branch.ends_with('.')
            && !branch.chars().any(|character| {
                matches!(character, ' ' | '~' | '^' | ':' | '?' | '*' | '[' | '\\')
            })
            && !branch.contains("..")
            && !branch.contains("//")
            && !branch.ends_with(".lock"),
        ErrorCode::InvalidArgument,
        || "base branch name is invalid".to_owned(),
    )
}

fn safe_git(directory: &Path, args: &[&str]) -> Result<String> {
    let mut command = Command::new("git");
    command.args([
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.attributesFile=/dev/null",
        "-c",
        "diff.external=",
    ]);
    for setting in driver_overrides(directory)? {
        command.arg("-c").arg(setting);
    }
    let output = command
        .args(["--attr-source=4b825dc642cb6eb9a060e54bf8d69288fbee4904"])
        .args(args)
        .current_dir(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|error| Error::new(ErrorCode::Internal, "cannot start git").caused_by(error))?;
    checked_output(output)
}

fn driver_overrides(directory: &Path) -> Result<Vec<String>> {
    let output = Command::new("git")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "config",
            "--local",
            "--includes",
            "--null",
            "--name-only",
            "--list",
        ])
        .current_dir(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot inspect git configuration").caused_by(error)
        })?;
    let output = checked_output(output)?;
    Ok(output
        .split('\0')
        .filter(|key| {
            let key = key.to_ascii_lowercase();
            (key.starts_with("filter.")
                && [".process", ".clean", ".smudge"]
                    .iter()
                    .any(|suffix| key.ends_with(suffix)))
                || (key.starts_with("diff.")
                    && [".textconv", ".command"]
                        .iter()
                        .any(|suffix| key.ends_with(suffix)))
        })
        .map(|key| format!("{key}="))
        .collect())
}

fn checked_output(output: Output) -> Result<String> {
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            if message.is_empty() {
                "git command failed"
            } else {
                &message
            },
        ))
    }
}
