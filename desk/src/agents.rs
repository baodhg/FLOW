use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flow_local::branch_trail::StartPoint;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::output::ErrorBody;
use flow_local::past_sessions::PastSession;
use flow_terminal::{Supervisor, Terminal, TerminalConfig, reserve_id};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::agent_hooks::{HookConfiguration, HookEvent, HookReport, HookStore};
use crate::agent_launch::{
    AddedArguments, AgentChange, AgentChoices, Choice, Family, Launch, LaunchReview, Permission,
    Review, changed_definition, choices_of,
};
use crate::branches::BranchWatch;
use crate::file_changes::AgentRun;
use crate::inbox::Inbox;
use crate::mcp_delivery::SessionFile;
use crate::mcp_servers::McpServers;
use crate::model_catalog;
use crate::search_path::SearchPath;
use crate::settings::SettingsFile;
use crate::terminals::described;
use crate::worktree_command::{CommandState, WorktreeCommand, WorktreeCommandInfo};
use crate::worktree_setup::{self, ResolvedWorktreeSetup};

const IDLE_AFTER: Duration = Duration::from_secs(8);
const OUTPUT_LIMIT: usize = 16 * 1024;
const ARCHIVE_LIMIT: Duration = Duration::from_secs(5 * 60);
const SETTING_UP: &str = "setup";
const DEFAULT_AGENTS: [(&str, &str); 2] = [("claude", "Anthropic"), ("codex", "OpenAI")];
static NEXT_HOOK_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Deserialize, JsonSchema, PartialEq, Serialize)]
pub struct AgentDefinition {
    pub name: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub provider: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<Permission>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, String>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl fmt::Debug for AgentDefinition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AgentDefinition")
            .field("name", &self.name)
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

impl AgentDefinition {
    pub fn new(name: &str, program: &Path, provider: &str) -> Self {
        Self {
            name: name.to_owned(),
            program: program.to_path_buf(),
            arguments: Vec::new(),
            provider: provider.to_owned(),
            enabled: false,
            model: None,
            effort: None,
            permission: None,
            environment: BTreeMap::new(),
            other: BTreeMap::new(),
        }
    }

    pub fn default_program(&self) -> Option<PathBuf> {
        DEFAULT_AGENTS
            .contains(&(&self.name, &self.provider))
            .then(|| PathBuf::from(&self.name))
    }
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema, Serialize)]
pub struct AgentSettings {
    #[serde(default)]
    pub worktree_directory: Option<PathBuf>,
    #[serde(default)]
    pub agents: Vec<AgentDefinition>,
    #[serde(default)]
    pub agent_permission: Permission,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentInfo {
    pub name: String,
    pub provider: String,
    pub family: Option<Family>,
    pub enabled: bool,
    pub program_found: bool,
    pub program: String,
    pub default_program: Option<String>,
    pub command_line: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub permission: Option<Permission>,
    pub arguments: Vec<String>,
    pub environment: Vec<String>,
    pub choices: Option<AgentChoices>,
    pub model_catalog_source: String,
    pub model_catalog_refreshed_at_ms: Option<u64>,
    pub model_catalog_error: Option<String>,
    pub added: Vec<AddedArguments>,
    pub set_by_arguments: Vec<Choice>,
    pub is_unrestricted: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentList {
    pub agents: Vec<AgentInfo>,
    pub permission: Permission,
    pub path_error: Option<ErrorBody>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentSessionInfo {
    pub id: u64,
    pub name: String,
    pub provider: String,
    pub family: Option<Family>,
    pub branch: String,
    pub worktree: String,
    pub owns_worktree: bool,
    pub state: String,
    pub exit_code: Option<u32>,
    pub running_seconds: u64,
    pub error: Option<String>,
    pub source: String,
    pub source_reason: Option<String>,
    pub source_error: Option<String>,
    pub question: Option<String>,
    pub invalid_hook_lines: usize,
    pub has_started: bool,
    pub setup: Option<WorktreeCommandInfo>,
    pub archive: Option<WorktreeCommandInfo>,
    pub resumed_from: Option<String>,
    pub resumed_title: Option<String>,
}

impl AgentSessionInfo {
    pub fn is_active(&self) -> bool {
        matches!(
            self.state.as_str(),
            SETTING_UP | "running" | "waiting" | "done"
        )
    }

    fn running_command(&self) -> Option<&'static str> {
        [("setup", &self.setup), ("archive", &self.archive)]
            .into_iter()
            .find(|(_, command)| {
                command
                    .as_ref()
                    .is_some_and(WorktreeCommandInfo::is_running)
            })
            .map(|(name, _)| name)
    }

    fn is_busy(&self) -> bool {
        self.is_active() || self.running_command().is_some()
    }
}

pub struct WorktreeManager;

#[derive(Clone)]
pub struct AgentRegistry {
    file: SettingsFile,
    path: SearchPath,
    model_catalogs: Arc<Mutex<HashMap<String, ModelCatalog>>>,
}

#[derive(Clone, Debug)]
struct ModelCatalog {
    models: Vec<String>,
    source: String,
    refreshed_at_ms: Option<u64>,
    error: Option<String>,
}

impl AgentRegistry {
    pub fn over(file: SettingsFile, path: SearchPath) -> Self {
        Self {
            file,
            path,
            model_catalogs: Arc::default(),
        }
    }

    pub fn settings_file(&self) -> &SettingsFile {
        &self.file
    }

    pub fn list(&self) -> Result<AgentList> {
        let mut listed = configured_agents(&self.settings()?, &self.path);
        let catalogs = self
            .model_catalogs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for agent in &mut listed.agents {
            let Some(catalog) = catalogs.get(&agent.name) else {
                continue;
            };
            if let Some(choices) = &mut agent.choices {
                choices.models.clone_from(&catalog.models);
            }
            agent.model_catalog_source.clone_from(&catalog.source);
            agent.model_catalog_refreshed_at_ms = catalog.refreshed_at_ms;
            agent.model_catalog_error.clone_from(&catalog.error);
        }
        Ok(listed)
    }

    pub fn refresh_model_catalog(&self, name: &str) -> Result<AgentList> {
        let definition = self
            .settings()?
            .definitions()
            .into_iter()
            .find(|agent| agent.name == name)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    format!("agent {name} does not exist"),
                )
            })?;
        let family = if definition
            .program
            .file_name()
            .is_some_and(|file| file == "claude")
        {
            Some("claude")
        } else if definition
            .program
            .file_name()
            .is_some_and(|file| file == "codex")
        {
            Some("codex")
        } else {
            None
        };
        let result = family
            .ok_or_else(|| "model discovery is not supported for this agent".to_owned())
            .and_then(|family| {
                let program = self.path.locate(&definition.program).ok_or_else(|| {
                    format!(
                        "the saved agent program {} was not found in PATH",
                        definition.program.display()
                    )
                })?;
                match family {
                    "claude" => model_catalog::run_claude(&program),
                    "codex" => model_catalog::run_codex(&program),
                    _ => unreachable!(),
                }
            });
        let mut catalogs = self
            .model_catalogs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match result {
            Ok(models) => {
                let refreshed_at_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |duration| {
                        duration.as_millis().min(u128::from(u64::MAX)) as u64
                    });
                catalogs.insert(
                    name.to_owned(),
                    ModelCatalog {
                        models,
                        source: format!("{} CLI", family.unwrap_or("agent")),
                        refreshed_at_ms: Some(refreshed_at_ms),
                        error: None,
                    },
                );
            }
            Err(error) => {
                let catalog = catalogs
                    .entry(name.to_owned())
                    .or_insert_with(|| ModelCatalog {
                        models: choices_of(&definition)
                            .map_or_else(Vec::new, |choices| choices.models),
                        source: "FLOW built-in".to_owned(),
                        refreshed_at_ms: None,
                        error: None,
                    });
                catalog.error = Some(error);
            }
        }
        drop(catalogs);
        self.list()
    }

    pub fn settings(&self) -> Result<AgentSettings> {
        agent_settings(self.file.read()?)
    }

    fn change(&self, edit: impl FnOnce(&mut AgentSettings) -> Result<()>) -> Result<AgentSettings> {
        let mut changed = AgentSettings::default();
        self.file.change(|settings| {
            changed = agent_settings(settings.clone())?;
            edit(&mut changed)?;
            put(settings, "worktree_directory", &changed.worktree_directory)?;
            put(
                settings,
                "agents",
                &(!changed.agents.is_empty()).then_some(&changed.agents),
            )?;
            let permission = changed.agent_permission;
            put(
                settings,
                "agent_permission",
                &(permission != Permission::default()).then_some(permission),
            )
        })?;
        Ok(changed)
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
        self.change(|settings| {
            settings.worktree_directory = Some(directory);
            Ok(())
        })
    }

    pub fn set_agent_enabled(&self, name: &str, enabled: bool) -> Result<AgentSettings> {
        self.change(|settings| {
            let definition = settings.definition(name)?;
            require(
                !enabled || self.path.locate(&definition.program).is_some(),
                ErrorCode::InvalidArgument,
                || "the agent program was not found in PATH".to_owned(),
            )?;
            settings.replace(AgentDefinition {
                enabled,
                ..definition
            });
            Ok(())
        })
    }

    pub fn save_launch(
        &self,
        change: &AgentChange,
        confirm: impl FnOnce(&LaunchReview) -> bool,
    ) -> Result<()> {
        let before = self.settings()?;
        let mut after = before.clone();
        let review = match change {
            AgentChange::Agent { name, .. } => {
                let current = before.definition(name)?;
                let changed = changed_definition(&current, change, &self.path)?;
                if changed == current {
                    return Ok(());
                }
                let review = LaunchReview::new([&changed], before.agent_permission, &self.path);
                after.replace(changed);
                review
            }
            AgentChange::AllAgents { permission } => {
                if before.agent_permission == *permission {
                    return Ok(());
                }
                after.agent_permission = *permission;
                let definitions = after.definitions();
                let moved = definitions.iter().filter(|definition| {
                    Launch::of(definition, before.agent_permission).command_line()
                        != Launch::of(definition, *permission).command_line()
                });
                LaunchReview::new(moved, *permission, &self.path)
            }
        };
        review.check_length()?;
        require(confirm(&review), ErrorCode::InvalidArgument, || {
            "the change was not confirmed, so nothing was saved".to_owned()
        })?;
        self.change(|settings| {
            require(
                settings.agents == before.agents
                    && settings.agent_permission == before.agent_permission,
                ErrorCode::InvalidArgument,
                || "the agent settings changed while this change was being confirmed".to_owned(),
            )?;
            settings.agents = after.agents;
            settings.agent_permission = after.agent_permission;
            Ok(())
        })?;
        Ok(())
    }
}

fn agent_settings(settings: Map<String, Value>) -> Result<AgentSettings> {
    serde_json::from_value(Value::Object(settings)).map_err(|error| {
        Error::new(ErrorCode::InvalidArgument, "the agent settings are invalid").caused_by(error)
    })
}

fn put(settings: &mut Map<String, Value>, name: &str, value: &impl Serialize) -> Result<()> {
    let value = serde_json::to_value(value).map_err(|error| {
        Error::new(ErrorCode::Internal, "cannot encode the agent settings").caused_by(error)
    })?;
    if value.is_null() {
        settings.remove(name);
    } else {
        settings.insert(name.to_owned(), value);
    }
    Ok(())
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
        flow_local::git::add_worktree(&repository, &path, &branch, base)?;
        Ok(path)
    }

    pub fn remove(&self, repository: &Path, worktree: &Path, confirmed: bool) -> Result<()> {
        let removal = self.check_removal(repository, worktree, confirmed)?;
        flow_local::git::remove_worktree(&removal.repository, &removal.worktree, removal.is_changed)
    }

    fn check_removal(
        &self,
        repository: &Path,
        worktree: &Path,
        confirmed: bool,
    ) -> Result<Removal> {
        let repository = canonical_repository(repository)?;
        let worktree = worktree.canonicalize().map_err(|error| {
            Error::new(ErrorCode::WorkspaceUnreadable, "cannot open agent worktree")
                .caused_by(error)
        })?;
        let listing = flow_local::git::list_repositories(&repository, 0)?;
        let selected = listing
            .repos
            .iter()
            .find(|repo| {
                repo.readable
                    && Path::new(&repo.path).canonicalize().ok().as_deref()
                        == Some(repository.as_path())
            })
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::WorkspaceUnreadable,
                    "cannot inspect repository worktrees",
                )
            })?;
        let record = selected
            .worktrees
            .iter()
            .find(|item| {
                Path::new(&item.path).canonicalize().ok().as_deref() == Some(worktree.as_path())
            })
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    "path is not a worktree of the selected repository",
                )
            })?;
        require(worktree != repository, ErrorCode::InvalidArgument, || {
            "the primary worktree cannot be removed".to_owned()
        })?;
        let changed = record.changed + record.untracked;
        require(
            changed == 0 || confirmed,
            ErrorCode::InvalidArgument,
            || format!("worktree has {changed} changed files; confirmation is required"),
        )?;
        Ok(Removal {
            repository,
            worktree,
            is_changed: changed > 0,
        })
    }
}

struct Removal {
    repository: PathBuf,
    worktree: PathBuf,
    is_changed: bool,
}

impl Default for WorktreeManager {
    fn default() -> Self {
        Self::new()
    }
}

pub struct AgentSupervisor {
    pty: Arc<Supervisor>,
    hook_state: PathBuf,
    hook_cache: Mutex<HookCache>,
    sessions: Mutex<HashMap<u64, RunningAgent>>,
}

#[derive(Default)]
struct HookCache {
    offset: u64,
    events: HashMap<String, HookEvent>,
    invalid_lines: usize,
    error: Option<String>,
}

struct RunningAgent {
    terminal: Option<Terminal>,
    name: String,
    provider: String,
    family: Option<Family>,
    branch: String,
    worktree: PathBuf,
    owned_by: Option<PathBuf>,
    started: Instant,
    ran_for: Option<Duration>,
    run: Option<AgentRun>,
    was_stopped: bool,
    exit_code: Option<u32>,
    error: Option<String>,
    setup: Option<WorktreeCommand>,
    archive: Option<WorktreeCommand>,
    is_archive_settled: bool,
    hook_session: String,
    mcp_file: Option<SessionFile>,
    resumed: Option<Resumed>,
}

struct Start<'a> {
    definition: &'a AgentDefinition,
    launch: Launch,
    place: Workplace,
    mcp_file: Option<SessionFile>,
    resumed: Option<Resumed>,
    setup: Option<WorktreeCommand>,
    hook_session: String,
}

fn new_hook_session() -> String {
    let number = NEXT_HOOK_SESSION.fetch_add(1, Ordering::Relaxed);
    format!("{}-{number}", std::process::id())
}

impl Start<'_> {
    fn config(&self, hook_state: &Path) -> Result<TerminalConfig> {
        require(self.definition.enabled, ErrorCode::InvalidArgument, || {
            "agent is disabled in settings".to_owned()
        })?;
        require(
            self.launch.program.is_file(),
            ErrorCode::InvalidArgument,
            || "configured agent program is unavailable".to_owned(),
        )?;
        let config = described(TerminalConfig::new(&self.place.run_in))
            .program(&self.launch.program, &self.launch.arguments);
        let config = self
            .launch
            .environment
            .iter()
            .fold(config, |config, (name, value)| {
                config.environment(name, value)
            });
        Ok(config
            .environment("FLOW_AGENT_HOOK_STATE", hook_state.to_string_lossy())
            .environment("FLOW_AGENT_HOOK_SESSION", &self.hook_session))
    }

    fn session(self) -> RunningAgent {
        RunningAgent {
            terminal: None,
            name: self.definition.name.clone(),
            provider: self.definition.provider.clone(),
            family: Family::of(self.definition),
            branch: self.place.branch,
            worktree: self.place.folder,
            owned_by: self.place.repository,
            started: Instant::now(),
            ran_for: None,
            run: None,
            was_stopped: false,
            exit_code: None,
            error: None,
            setup: self.setup,
            archive: None,
            is_archive_settled: false,
            hook_session: self.hook_session,
            mcp_file: self.mcp_file,
            resumed: self.resumed,
        }
    }
}

#[derive(Clone)]
struct Resumed {
    from: String,
    title: String,
}

impl Default for AgentSupervisor {
    fn default() -> Self {
        Self::with_hook_state(
            Arc::new(Supervisor::new(OUTPUT_LIMIT)),
            std::env::temp_dir().join("flow-agent-hooks.jsonl"),
        )
    }
}

impl AgentSupervisor {
    pub fn with_pty(pty: Arc<Supervisor>) -> Self {
        Self::with_hook_state(pty, std::env::temp_dir().join("flow-agent-hooks.jsonl"))
    }

    pub fn with_hook_state(pty: Arc<Supervisor>, hook_state: PathBuf) -> Self {
        let mut hook_cache = HookCache::default();
        if let Err(error) = HookStore::new(hook_state.clone()).reset() {
            hook_cache.error = Some(format!("cannot reset {}: {error}", hook_state.display()));
        }
        Self {
            pty,
            hook_state,
            hook_cache: Mutex::new(hook_cache),
            sessions: Mutex::new(HashMap::new()),
        }
    }
}

impl AgentSupervisor {}

impl AgentSupervisor {
    pub fn start(
        &self,
        definition: &AgentDefinition,
        branch: String,
        worktree: &Path,
    ) -> Result<u64> {
        self.start_at(Start {
            definition,
            launch: Launch::of(definition, Permission::default()),
            place: Workplace {
                repository: None,
                folder: worktree.to_path_buf(),
                run_in: worktree.to_path_buf(),
                branch,
            },
            mcp_file: None,
            resumed: None,
            setup: None,
            hook_session: new_hook_session(),
        })
    }

    fn start_at(&self, start: Start<'_>) -> Result<u64> {
        let config = start.config(&self.hook_state)?;
        let from = SystemTime::now();
        let terminal = self.open_agent(config)?;
        let id = terminal.id();
        let mut session = start.session();
        session.terminal = Some(terminal);
        session.run = Some(AgentRun::new(id, from));
        self.sessions().insert(id, session);
        Ok(id)
    }

    fn hold(&self, start: Start<'_>) -> Result<(u64, TerminalConfig)> {
        let id = reserve_id();
        let config = start.config(&self.hook_state)?.reserved(id);
        self.sessions().insert(id, start.session());
        Ok((id, config))
    }

    fn release(&self, id: u64, config: TerminalConfig) -> Result<bool> {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(&id) else {
            return Ok(false);
        };
        if session.was_stopped {
            return Ok(false);
        }
        let from = SystemTime::now();
        session.terminal = Some(self.open_agent(config)?);
        session.run = Some(AgentRun::new(id, from));
        Ok(true)
    }

    fn give_up(&self, id: u64, reason: Option<String>) {
        if let Some(session) = self.sessions().get_mut(&id) {
            session.was_stopped |= reason.is_none();
            session.error = reason;
        }
    }

    fn open_agent(&self, config: TerminalConfig) -> Result<Terminal> {
        self.pty.open(config).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot start configured agent").caused_by(error)
        })
    }

    fn sessions(&self) -> MutexGuard<'_, HashMap<u64, RunningAgent>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read_hooks(&self) -> HookReading {
        let mut cache = self
            .hook_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut report = HookReport::default();
        if let Err(error) =
            HookStore::new(self.hook_state.clone()).read_new(&mut cache.offset, &mut report)
        {
            cache.error = Some(format!(
                "cannot read {}: {error}",
                self.hook_state.display()
            ));
        } else {
            cache.invalid_lines += report.invalid_lines;
            for event in report.events {
                cache.events.insert(event.session.clone(), event);
            }
            cache.error = None;
        }
        HookReading {
            events: cache.events.clone(),
            invalid_lines: cache.invalid_lines,
            error: cache.error.clone(),
        }
    }

    pub fn list(&self) -> Vec<AgentSessionInfo> {
        let hooks = self.read_hooks();
        let mut sessions = self.sessions();
        let mut listed: Vec<AgentSessionInfo> = sessions
            .iter_mut()
            .map(|(id, session)| session.info(*id, &hooks))
            .collect();
        listed.sort_by_key(|session| session.id);
        listed
    }

    pub fn forget(&self, id: u64) -> Result<()> {
        self.ended(id, "stop the agent before closing its session")?;
        let closed = self.sessions().remove(&id);
        for command in closed.iter().flat_map(RunningAgent::commands) {
            let terminal = command.terminal().id();
            self.pty.close(terminal).map_err(|error| {
                Error::new(
                    ErrorCode::Internal,
                    format!("cannot close worktree command terminal {terminal}"),
                )
                .caused_by(error)
            })?;
        }
        Ok(())
    }

    fn ended(&self, id: u64, refusal: &str) -> Result<AgentSessionInfo> {
        let session = self.session(id).ok_or_else(|| {
            Error::new(ErrorCode::InvalidArgument, "agent session does not exist")
        })?;
        require(!session.is_active(), ErrorCode::InvalidArgument, || {
            refusal.to_owned()
        })?;
        match session.running_command() {
            Some(command) => Err(Error::new(
                ErrorCode::InvalidArgument,
                format!("the worktree {command} is still running; stop it or let it finish first"),
            )),
            None => Ok(session),
        }
    }

    fn owner_of(&self, id: u64) -> Option<PathBuf> {
        let sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        sessions.get(&id)?.owned_by.clone()
    }

    pub fn stop(&self, id: u64) -> Result<()> {
        let (terminal, setup) = {
            let mut sessions = self.sessions();
            let session = sessions.get_mut(&id).ok_or_else(|| {
                Error::new(ErrorCode::InvalidArgument, "agent session does not exist")
            })?;
            let is_running = match &session.terminal {
                Some(terminal) => matches!(terminal.try_exit_status(), Ok(None)),
                None => session.error.is_none(),
            };
            session.was_stopped |= is_running;
            (session.terminal.clone(), session.setup.clone())
        };
        match (terminal, setup) {
            (Some(terminal), _) => terminal.close().map_err(|error| {
                Error::new(ErrorCode::Internal, "cannot stop agent session").caused_by(error)
            })?,
            (None, Some(setup)) => setup.stop()?,
            (None, None) => {}
        }
        if let Some(session) = self.sessions().get_mut(&id) {
            session.mcp_file = None;
        }
        Ok(())
    }

    pub fn command(&self, terminal: u64) -> Option<WorktreeCommand> {
        self.sessions()
            .values()
            .flat_map(RunningAgent::commands)
            .find(|command| command.terminal().id() == terminal)
            .cloned()
    }

    pub fn stop_command(&self, terminal: u64) -> Result<()> {
        self.command(terminal)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    format!("terminal {terminal} does not run a worktree command"),
                )
            })?
            .stop()
    }

    fn begin_archive(
        &self,
        id: u64,
        open: impl FnOnce() -> Result<WorktreeCommand>,
    ) -> Result<WorktreeCommand> {
        let mut sessions = self.sessions();
        let session = sessions.get_mut(&id).ok_or_else(|| {
            Error::new(ErrorCode::InvalidArgument, "agent session does not exist")
        })?;
        let is_running = session
            .archive
            .as_ref()
            .is_some_and(|archive| archive.info().is_running());
        require(!is_running, ErrorCode::InvalidArgument, || {
            "the worktree archive is already running".to_owned()
        })?;
        let archive = open()?;
        if let Some(previous) = session.archive.replace(archive.clone()) {
            let previous = previous.terminal().id();
            if let Err(error) = self.pty.close(previous) {
                eprintln!("cannot close worktree command terminal {previous}: {error}");
            }
        }
        Ok(archive)
    }

    fn settle_archive(&self, id: u64) {
        if let Some(session) = self.sessions().get_mut(&id) {
            session.is_archive_settled = true;
        }
    }

    fn is_archive_settled(&self, id: u64) -> bool {
        self.sessions()
            .get(&id)
            .is_some_and(|session| session.is_archive_settled)
    }

    pub fn has_running(&self) -> bool {
        self.list().iter().any(AgentSessionInfo::is_busy)
    }

    pub fn is_active_in(&self, worktree: &Path, except: Option<u64>) -> bool {
        let sessions = self.sessions_in(worktree);
        let mut others = sessions.iter().filter(|session| Some(session.id) != except);
        others.any(AgentSessionInfo::is_active)
    }

    pub fn sessions_in(&self, worktree: &Path) -> Vec<AgentSessionInfo> {
        let mut sessions = self.list();
        sessions.retain(|session| Path::new(&session.worktree) == worktree);
        sessions
    }

    pub fn runs_in(&self, worktree: &Path) -> Vec<AgentRun> {
        let listed = self.sessions_in(worktree);
        let sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        let runs = listed.iter().filter_map(|session| {
            let session = sessions.get(&session.id)?;
            session.run.clone()
        });
        runs.collect()
    }

    pub fn stop_all(&self) {
        let sessions = self.list();
        thread::scope(|scope| {
            for session in &sessions {
                if session.is_active() {
                    scope.spawn(|| {
                        if let Err(error) = self.stop(session.id) {
                            eprintln!("cannot stop agent session {}: {error}", session.id);
                        }
                    });
                }
                for command in [&session.setup, &session.archive].into_iter().flatten() {
                    if command.is_running() {
                        scope.spawn(|| {
                            if let Err(error) = self.stop_command(command.terminal) {
                                eprintln!(
                                    "cannot stop worktree command {}: {error}",
                                    command.terminal
                                );
                            }
                        });
                    }
                }
            }
        });
    }

    pub fn session(&self, id: u64) -> Option<AgentSessionInfo> {
        self.list().into_iter().find(|session| session.id == id)
    }
}

struct HookReading {
    events: HashMap<String, HookEvent>,
    invalid_lines: usize,
    error: Option<String>,
}

impl RunningAgent {
    fn commands(&self) -> impl Iterator<Item = &WorktreeCommand> {
        self.setup.iter().chain(&self.archive)
    }

    fn state(&self) -> &'static str {
        if self.error.is_some() {
            return "failed";
        }
        let Some(terminal) = &self.terminal else {
            return if self.was_stopped {
                "stopped"
            } else {
                SETTING_UP
            };
        };
        match self.exit_code {
            Some(_) if self.was_stopped => "stopped",
            Some(0) => "exited",
            Some(_) => "failed",
            None if terminal.quiet_for() >= IDLE_AFTER => "waiting",
            None => "running",
        }
    }

    fn info(&mut self, id: u64, hooks: &HookReading) -> AgentSessionInfo {
        if let Some(terminal) = &self.terminal {
            match terminal.try_exit_status() {
                Ok(Some(status)) => self.exit_code = Some(status.exit_code()),
                Err(error) => self.error = Some(error.to_string()),
                _ => {}
            }
        }
        let state = self.state();
        let ran_for = self.started.elapsed();
        let now = SystemTime::now();
        if let (Some(terminal), Some(run)) = (&self.terminal, &mut self.run) {
            run.hear(now, terminal.quiet_for(), IDLE_AFTER);
        }
        if matches!(state, "failed" | "stopped" | "exited") {
            self.ran_for.get_or_insert(ran_for);
            if let Some(run) = &mut self.run {
                run.end(now);
            }
            self.mcp_file = None;
        }
        let hook = hooks.events.get(&self.hook_session);
        let state = match hook.map(|hook| hook.event.as_str()) {
            _ if self.exit_code.is_some() || self.error.is_some() || self.was_stopped => state,
            Some("waiting") => "waiting",
            Some("done") => "done",
            Some("working") => "running",
            _ => state,
        };
        let guess_reason = if hooks.error.is_some() {
            "hook_unreadable"
        } else {
            "no_hook"
        };
        AgentSessionInfo {
            id,
            name: self.name.clone(),
            provider: self.provider.clone(),
            family: self.family,
            branch: self.branch.clone(),
            worktree: self.worktree.to_string_lossy().into_owned(),
            owns_worktree: self.owned_by.is_some(),
            state: state.to_owned(),
            exit_code: self.exit_code,
            running_seconds: self.ran_for.unwrap_or(ran_for).as_secs(),
            error: self.error.clone(),
            source: if hook.is_some() { "hook" } else { "guess" }.to_owned(),
            source_reason: hook.is_none().then(|| guess_reason.to_owned()),
            source_error: hooks.error.clone(),
            question: hook.and_then(|event| event.question.clone()),
            invalid_hook_lines: hooks.invalid_lines,
            has_started: self.terminal.is_some(),
            setup: self.setup.as_ref().map(WorktreeCommand::info),
            archive: self.archive.as_ref().map(WorktreeCommand::info),
            resumed_from: self.resumed.as_ref().map(|past| past.from.clone()),
            resumed_title: self.resumed.as_ref().map(|past| past.title.clone()),
        }
    }
}

pub struct AgentRuntime {
    pub registry: AgentRegistry,
    pub supervisor: Arc<AgentSupervisor>,
    pub branches: BranchWatch,
    pub inbox: Inbox,
    worktrees: WorktreeManager,
    archive_limit: Duration,
    pub hooks: HookConfiguration,
    mcp: Option<McpServers>,
}

pub struct AgentRequest<'a> {
    pub agent: &'a str,
    pub from: &'a Path,
    pub place: &'a AgentPlace,
    pub run_setup: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AgentPlace {
    NewWorktree { name: String, base: String },
    Here,
}

#[derive(Clone)]
struct Workplace {
    repository: Option<PathBuf>,
    folder: PathBuf,
    run_in: PathBuf,
    branch: String,
}

struct OpenedSetup {
    command: WorktreeCommand,
    is_awaited: bool,
}

impl AgentRuntime {
    pub fn new(registry: AgentRegistry) -> Self {
        Self::with_pty(registry, Arc::new(Supervisor::new(OUTPUT_LIMIT)))
    }

    pub fn with_pty(registry: AgentRegistry, pty: Arc<Supervisor>) -> Self {
        let data_directory = registry
            .file
            .path()
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let hook_state = data_directory.join("agent-hooks.jsonl");
        let supervisor = Arc::new(AgentSupervisor::with_hook_state(pty, hook_state.clone()));
        let hooks = HookConfiguration::user(std::env::current_exe().unwrap_or_default());
        Self {
            inbox: Inbox::over(registry.file.clone(), Arc::clone(&supervisor)),
            registry,
            branches: BranchWatch::new(Arc::clone(&supervisor)),
            supervisor,
            worktrees: WorktreeManager::new(),
            archive_limit: ARCHIVE_LIMIT,
            hooks,
            mcp: None,
        }
    }

    pub fn sharing(mut self, mcp: McpServers) -> Self {
        self.mcp = Some(mcp);
        self
    }

    pub fn archiving_within(mut self, limit: Duration) -> Self {
        self.archive_limit = limit;
        self
    }

    pub fn create_and_start(&self, request: &AgentRequest<'_>) -> Result<AgentSessionInfo> {
        let settings = self.registry.settings()?;
        let definition = settings.definition(request.agent)?;
        require(definition.enabled, ErrorCode::InvalidArgument, || {
            "agent is disabled in settings".to_owned()
        })?;
        let setup = self.setup_for(request)?;
        let launch = self.located(Launch::of(&definition, settings.agent_permission))?;
        let workplace = self.workplace(request, &settings)?;
        let opened = match (&setup, &workplace.repository) {
            (Some(setup), Some(repository)) => {
                match self.open_setup(repository, &workplace.folder, setup) {
                    Ok(opened) => Some(opened),
                    Err(error) => {
                        self.discard(&workplace);
                        return Err(error);
                    }
                }
            }
            _ => None,
        };
        self.start(&definition, launch, workplace, None, opened)
    }

    fn setup_for(&self, request: &AgentRequest<'_>) -> Result<Option<ResolvedWorktreeSetup>> {
        if !request.run_setup {
            return Ok(None);
        }
        require(
            matches!(request.place, AgentPlace::NewWorktree { .. })
                && request.from.join(".git").exists(),
            ErrorCode::InvalidArgument,
            || "worktree setup runs only in a new worktree".to_owned(),
        )?;
        let repository = main_worktree(request.from)?;
        let setup = worktree_setup::resolve(&repository, self.registry.settings_file())?
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    "the repository has no worktree setup configuration",
                )
            })?;
        setup.check_approved()?;
        Ok(Some(setup))
    }

    fn open_setup(
        &self,
        repository: &Path,
        worktree: &Path,
        setup: &ResolvedWorktreeSetup,
    ) -> Result<OpenedSetup> {
        let notes = worktree_setup::prepare(repository, worktree, setup)?;
        Ok(OpenedSetup {
            command: self.open_command(worktree, setup.setup.as_deref(), &notes)?,
            is_awaited: setup.startup == "wait",
        })
    }

    fn open_command(
        &self,
        worktree: &Path,
        command: Option<&str>,
        notes: &[String],
    ) -> Result<WorktreeCommand> {
        WorktreeCommand::open(
            &self.supervisor.pty,
            worktree,
            command,
            notes,
            self.registry.path.login(),
        )
    }

    fn discard(&self, workplace: &Workplace) {
        if let Some(repository) = &workplace.repository
            && let Err(error) = self.worktrees.remove(repository, &workplace.folder, true)
        {
            eprintln!(
                "cannot remove the unused worktree {}: {error}",
                workplace.folder.display()
            );
        }
    }

    pub fn resume(&self, past: &PastSession) -> Result<AgentSessionInfo> {
        require(past.folder_exists, ErrorCode::InvalidArgument, || {
            format!("the folder of this session is gone: {}", past.folder)
        })?;
        let worktree = past.worktree.as_deref().ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                format!("{} is not inside a git worktree", past.folder),
            )
        })?;
        let is_running =
            self.supervisor.list().iter().any(|session| {
                session.is_active() && session.resumed_from.as_ref() == Some(&past.id)
            });
        require(!is_running, ErrorCode::InvalidArgument, || {
            "this session is already running in Desk".to_owned()
        })?;
        let settings = self.registry.settings()?;
        let definition = settings.definition(&past.agent)?;
        let launch = Launch::resuming(&definition, settings.agent_permission, &past.id)?;
        let workplace = Workplace {
            run_in: PathBuf::from(&past.folder),
            ..existing_worktree(Path::new(worktree))?
        };
        let resumed = Resumed {
            from: past.id.clone(),
            title: past.title.clone(),
        };
        self.start(&definition, launch, workplace, Some(resumed), None)
    }

    fn start(
        &self,
        definition: &AgentDefinition,
        launch: Launch,
        workplace: Workplace,
        resumed: Option<Resumed>,
        setup: Option<OpenedSetup>,
    ) -> Result<AgentSessionInfo> {
        let command = setup.as_ref().map(|setup| setup.command.clone());
        let is_awaited = setup.is_some_and(|setup| setup.is_awaited);
        let started = self.located(launch).and_then(|mut launch| {
            let mcp_file = self.deliver_mcp(&mut launch, definition, &workplace)?;
            let start = Start {
                definition,
                launch,
                place: workplace.clone(),
                mcp_file,
                resumed,
                setup: command.clone(),
                hook_session: new_hook_session(),
            };
            match &command {
                Some(command) if is_awaited => {
                    let (id, config) = self.supervisor.hold(start)?;
                    self.start_after(command.clone(), id, config, &workplace.folder);
                    Ok(id)
                }
                _ => {
                    let captured = StartPoint::capture(&workplace.folder);
                    let id = self.supervisor.start_at(start)?;
                    self.branches.begin(id, &workplace.folder, captured);
                    if let Some(command) = command.clone() {
                        thread::spawn(move || command.finish(None));
                    }
                    Ok(id)
                }
            }
        });
        match started {
            Ok(id) => {
                self.inbox.follow();
                self.supervisor.session(id).ok_or_else(|| {
                    Error::new(ErrorCode::Internal, "started agent session is missing")
                })
            }
            Err(error) => {
                if let Some(command) = command
                    && let Err(error) = self.supervisor.pty.close(command.terminal().id())
                {
                    eprintln!("cannot stop the unused worktree setup: {error}");
                }
                self.discard(&workplace);
                Err(error)
            }
        }
    }

    fn start_after(
        &self,
        setup: WorktreeCommand,
        id: u64,
        config: TerminalConfig,
        worktree: &Path,
    ) {
        let supervisor = Arc::clone(&self.supervisor);
        let branches = self.branches.clone();
        let worktree = worktree.to_owned();
        thread::spawn(move || {
            let ended = setup.finish(None);
            match ended.state {
                CommandState::Done => {
                    let captured = StartPoint::capture(&worktree);
                    match supervisor.release(id, config) {
                        Ok(true) => branches.begin(id, &worktree, captured),
                        Ok(false) => {}
                        Err(error) => supervisor.give_up(id, Some(error.to_string())),
                    }
                }
                CommandState::Stopped => supervisor.give_up(id, None),
                _ => supervisor.give_up(id, Some(format!("worktree setup {}", ended.outcome()))),
            }
        });
    }

    fn located(&self, mut launch: Launch) -> Result<Launch> {
        let path = &self.registry.path;
        launch.program = path.locate(&launch.program).ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "configured agent program is unavailable",
            )
        })?;
        if let Some(login) = path.login() {
            launch
                .environment
                .entry("PATH".to_owned())
                .or_insert_with(|| login.to_owned());
        }
        Ok(launch)
    }

    fn deliver_mcp(
        &self,
        launch: &mut Launch,
        definition: &AgentDefinition,
        workplace: &Workplace,
    ) -> Result<Option<SessionFile>> {
        let Some(mcp) = &self.mcp else {
            return Ok(None);
        };
        mcp.deliver(launch, definition, || match &workplace.repository {
            Some(repository) => Ok(repository.clone()),
            None => main_worktree(&workplace.folder),
        })
    }

    fn workplace(&self, request: &AgentRequest<'_>, settings: &AgentSettings) -> Result<Workplace> {
        if !request.from.join(".git").exists() {
            let folder = canonical_folder(request.from)?;
            return Ok(Workplace {
                repository: None,
                branch: "".to_owned(),
                run_in: folder.clone(),
                folder,
            });
        }
        let AgentPlace::NewWorktree { name, base } = request.place else {
            return existing_worktree(request.from);
        };
        let directory = settings.worktree_directory.as_deref().ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "choose a worktree directory in settings first",
            )
        })?;
        let repository = main_worktree(request.from)?;
        let folder = self.worktrees.create(&repository, directory, name, base)?;
        Ok(Workplace {
            repository: Some(repository),
            run_in: folder.clone(),
            folder,
            branch: format!("agent/{name}"),
        })
    }

    pub fn remove_worktree(
        &self,
        id: u64,
        confirmed: bool,
        archive_failed_confirmed: bool,
    ) -> Result<()> {
        let session = self
            .supervisor
            .ended(id, "stop the agent before removing its worktree")?;
        let worktree = Path::new(&session.worktree);
        let repository = self.supervisor.owner_of(id).ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "FLOW did not create this worktree, so it cannot remove it",
            )
        })?;
        self.check_unshared(worktree)?;
        self.worktrees
            .check_removal(&repository, worktree, confirmed)?;
        if archive_failed_confirmed {
            self.supervisor.settle_archive(id);
        }
        if !self.supervisor.is_archive_settled(id) {
            self.archive(id, &repository, worktree)?;
            self.supervisor.settle_archive(id);
        }
        self.check_unshared(worktree)?;
        self.worktrees.remove(&repository, worktree, confirmed)?;
        self.forget(id)
    }

    fn check_unshared(&self, worktree: &Path) -> Result<()> {
        let is_shared = self.supervisor.is_active_in(worktree, None);
        require(!is_shared, ErrorCode::InvalidArgument, || {
            "another agent is still running in this worktree".to_owned()
        })
    }

    fn archive(&self, id: u64, repository: &Path, worktree: &Path) -> Result<()> {
        let blocked = |error: Error| {
            Error::new(
                error.code,
                "worktree archive failed before running; confirm removal to continue",
            )
            .caused_by(error)
        };
        let setup =
            worktree_setup::resolve(repository, self.registry.settings_file()).map_err(blocked)?;
        let Some((setup, command)) =
            setup.and_then(|setup| setup.archive.clone().map(|command| (setup, command)))
        else {
            return Ok(());
        };
        setup.check_approved().map_err(blocked)?;
        let archive = self.supervisor.begin_archive(id, || {
            self.open_command(worktree, Some(&command), &[])
                .map_err(blocked)
        })?;
        let ended = archive.finish(Some(self.archive_limit));
        require(
            ended.state == CommandState::Done,
            ErrorCode::InvalidArgument,
            || {
                format!(
                    "worktree archive failed: it {}; confirm removal to continue\n{}",
                    ended.outcome(),
                    archive.copied_output().trim()
                )
            },
        )
    }

    pub fn forget(&self, id: u64) -> Result<()> {
        self.inbox.refresh();
        self.supervisor.forget(id)?;
        self.branches.forget(id);
        Ok(())
    }
}

fn worktrees_of(place: &Path) -> Result<Vec<flow_local::git::Worktree>> {
    let listing = flow_local::git::list_repositories(place, 0)?;
    Ok(listing
        .repos
        .into_iter()
        .flat_map(|repository| repository.worktrees)
        .collect())
}

fn existing_worktree(place: &Path) -> Result<Workplace> {
    let folder = canonical_repository(place)?;
    let branch = worktrees_of(&folder)?
        .into_iter()
        .find(|worktree| Path::new(&worktree.path) == folder)
        .and_then(|worktree| worktree.branch);
    Ok(Workplace {
        repository: None,
        run_in: folder.clone(),
        folder,
        branch: branch.unwrap_or_else(|| "HEAD".to_owned()),
    })
}

fn main_worktree(place: &Path) -> Result<PathBuf> {
    worktrees_of(place)?
        .into_iter()
        .next()
        .map(|worktree| PathBuf::from(worktree.path))
        .ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "the chosen folder is not a readable git worktree",
            )
        })
}

pub fn configured_agents(settings: &AgentSettings, path: &SearchPath) -> AgentList {
    let agents = settings
        .definitions()
        .into_iter()
        .map(|agent| {
            let launch = Launch::of(&agent, settings.agent_permission);
            AgentInfo {
                program_found: path.locate(&agent.program).is_some(),
                program: agent.program.to_string_lossy().into_owned(),
                default_program: agent
                    .default_program()
                    .map(|program| program.to_string_lossy().into_owned()),
                command_line: launch.command_line(),
                family: Family::of(&agent),
                choices: choices_of(&agent),
                model_catalog_source: "FLOW built-in".to_owned(),
                model_catalog_refreshed_at_ms: None,
                model_catalog_error: None,
                name: agent.name,
                provider: agent.provider,
                enabled: agent.enabled,
                model: agent.model,
                effort: agent.effort,
                permission: agent.permission,
                arguments: agent.arguments,
                environment: agent.environment.into_keys().collect(),
                added: launch.added,
                set_by_arguments: launch.set_by_arguments,
                is_unrestricted: launch.is_unrestricted,
            }
        })
        .collect();
    AgentList {
        agents,
        permission: settings.agent_permission,
        path_error: path.problem().cloned(),
    }
}

impl AgentSettings {
    pub fn definitions(&self) -> Vec<AgentDefinition> {
        let missing = DEFAULT_AGENTS
            .into_iter()
            .filter(|(name, _)| !self.agents.iter().any(|agent| agent.name == *name))
            .map(|(name, provider)| AgentDefinition::new(name, Path::new(name), provider));
        self.agents.iter().cloned().chain(missing).collect()
    }

    fn definition(&self, name: &str) -> Result<AgentDefinition> {
        self.definitions()
            .into_iter()
            .find(|agent| agent.name == name)
            .ok_or_else(|| Error::new(ErrorCode::InvalidArgument, "agent is not configured"))
    }

    fn replace(&mut self, definition: AgentDefinition) {
        let is_untouched = definition.default_program().is_some_and(|program| {
            definition == AgentDefinition::new(&definition.name, &program, &definition.provider)
        });
        let index = self
            .agents
            .iter()
            .position(|agent| agent.name == definition.name);
        match index {
            Some(index) if is_untouched => {
                self.agents.remove(index);
            }
            Some(index) => self.agents[index] = definition,
            None if is_untouched => {}
            None => self.agents.push(definition),
        }
    }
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

fn canonical_folder(path: &Path) -> Result<PathBuf> {
    path.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open folder").caused_by(error)
    })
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
