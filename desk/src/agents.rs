use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flow_local::branch_trail::StartPoint;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::output::ErrorBody;
use flow_local::past_sessions::PastSession;
use flow_terminal::{Supervisor, Terminal, TerminalConfig};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::agent_launch::{
    AddedArguments, AgentChange, AgentChoices, Choice, Launch, LaunchReview, Permission, Review,
    changed_definition, choices_of,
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

const IDLE_AFTER: Duration = Duration::from_secs(8);
const OUTPUT_LIMIT: usize = 16 * 1024;
const DEFAULT_AGENTS: [(&str, &str); 2] = [("claude", "Anthropic"), ("codex", "OpenAI")];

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
    pub branch: String,
    pub worktree: String,
    pub owns_worktree: bool,
    pub state: String,
    pub exit_code: Option<u32>,
    pub running_seconds: u64,
    pub error: Option<String>,
    pub setup_output: Option<String>,
    pub setup_exit_code: Option<u32>,
    pub setup_state: Option<String>,
    pub resumed_from: Option<String>,
    pub resumed_title: Option<String>,
}

impl AgentSessionInfo {
    pub fn is_active(&self) -> bool {
        self.state == "running" || self.state == "waiting"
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
        flow_local::git::remove_worktree(&repository, &worktree, changed > 0)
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
    owned_by: Option<PathBuf>,
    started: Instant,
    ran_for: Option<Duration>,
    run: AgentRun,
    was_stopped: bool,
    exit_code: Option<u32>,
    error: Option<String>,
    setup_output: Option<String>,
    setup_exit_code: Option<u32>,
    mcp_file: Option<SessionFile>,
    resumed: Option<Resumed>,
}

#[derive(Clone)]
struct Resumed {
    from: String,
    title: String,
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

    pub fn terminal_supervisor(&self) -> Arc<Supervisor> {
        Arc::clone(&self.pty)
    }
}

impl AgentSupervisor {
    pub fn start(
        &self,
        definition: &AgentDefinition,
        branch: String,
        worktree: &Path,
    ) -> Result<u64> {
        self.start_at(
            definition,
            Launch::of(definition, Permission::default()),
            Workplace {
                repository: None,
                folder: worktree.to_path_buf(),
                run_in: worktree.to_path_buf(),
                branch,
                setup_output: None,
                setup_exit_code: None,
                pending_setup: None,
            },
            None,
            None,
        )
    }

    fn start_at(
        &self,
        definition: &AgentDefinition,
        launch: Launch,
        place: Workplace,
        mcp_file: Option<SessionFile>,
        resumed: Option<Resumed>,
    ) -> Result<u64> {
        require(definition.enabled, ErrorCode::InvalidArgument, || {
            "agent is disabled in settings".to_owned()
        })?;
        require(launch.program.is_file(), ErrorCode::InvalidArgument, || {
            "configured agent program is unavailable".to_owned()
        })?;
        let mut config = described(TerminalConfig::new(&place.run_in))
            .program(&launch.program, &launch.arguments);
        for (name, value) in launch.environment {
            config = config.environment(name, value);
        }
        let from = SystemTime::now();
        let terminal = self.pty.open(config).map_err(|error| {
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
                    branch: place.branch,
                    worktree: place.folder,
                    owned_by: place.repository,
                    started: Instant::now(),
                    ran_for: None,
                    run: AgentRun::new(id, from),
                    was_stopped: false,
                    exit_code: None,
                    error: None,
                    setup_output: place.setup_output,
                    setup_exit_code: place.setup_exit_code,
                    mcp_file,
                    resumed,
                },
            );
        Ok(id)
    }

    pub fn list(&self) -> Vec<AgentSessionInfo> {
        let mut sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        let mut listed: Vec<AgentSessionInfo> = sessions
            .values_mut()
            .map(|session| {
                match session.terminal.try_exit_status() {
                    Ok(Some(status)) => session.exit_code = Some(status.exit_code()),
                    Err(error) => session.error = Some(error.to_string()),
                    _ => {}
                }
                let state = if session.error.is_some() {
                    "failed"
                } else if let Some(code) = session.exit_code {
                    match code {
                        _ if session.was_stopped => "stopped",
                        0 => "exited",
                        _ => "failed",
                    }
                } else if session.terminal.quiet_for() >= IDLE_AFTER {
                    "waiting"
                } else {
                    "running"
                };
                let ran_for = session.started.elapsed();
                let now = SystemTime::now();
                let quiet_for = session.terminal.quiet_for();
                session.run.hear(now, quiet_for, IDLE_AFTER);
                if session.exit_code.is_some() || state == "failed" {
                    session.ran_for.get_or_insert(ran_for);
                    session.run.end(now);
                    session.mcp_file = None;
                }
                AgentSessionInfo {
                    id: session.terminal.id(),
                    name: session.name.clone(),
                    provider: session.provider.clone(),
                    branch: session.branch.clone(),
                    worktree: session.worktree.to_string_lossy().into_owned(),
                    owns_worktree: session.owned_by.is_some(),
                    state: state.to_owned(),
                    exit_code: session.exit_code,
                    running_seconds: session.ran_for.unwrap_or(ran_for).as_secs(),
                    error: session.error.clone(),
                    setup_output: session.setup_output.clone(),
                    setup_exit_code: session.setup_exit_code,
                    setup_state: session.setup_output.as_ref().map(|_| {
                        if session.setup_exit_code == Some(0) {
                            "done".to_owned()
                        } else if session.setup_exit_code.is_some() {
                            "failed".to_owned()
                        } else {
                            "running".to_owned()
                        }
                    }),
                    resumed_from: session.resumed.as_ref().map(|past| past.from.clone()),
                    resumed_title: session.resumed.as_ref().map(|past| past.title.clone()),
                }
            })
            .collect();
        listed.sort_by_key(|session| session.id);
        listed
    }

    pub fn forget(&self, id: u64) -> Result<()> {
        self.ended(id, "stop the agent before closing its session")?;
        self.sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
        Ok(())
    }

    fn ended(&self, id: u64, refusal: &str) -> Result<AgentSessionInfo> {
        let session = self.session(id).ok_or_else(|| {
            Error::new(ErrorCode::InvalidArgument, "agent session does not exist")
        })?;
        require(!session.is_active(), ErrorCode::InvalidArgument, || {
            refusal.to_owned()
        })?;
        Ok(session)
    }

    fn owner_of(&self, id: u64) -> Option<PathBuf> {
        let sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        sessions.get(&id)?.owned_by.clone()
    }

    pub fn stop(&self, id: u64) -> Result<()> {
        let terminal = {
            let mut sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            let session = sessions.get_mut(&id).ok_or_else(|| {
                Error::new(ErrorCode::InvalidArgument, "agent session does not exist")
            })?;
            session.was_stopped |= matches!(session.terminal.try_exit_status(), Ok(None));
            session.terminal.clone()
        };
        terminal.close().map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot stop agent session").caused_by(error)
        })?;
        let mut sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(session) = sessions.get_mut(&id) {
            session.mcp_file = None;
        }
        Ok(())
    }

    pub fn has_running(&self) -> bool {
        self.list().iter().any(AgentSessionInfo::is_active)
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
            Some(session.run.clone())
        });
        runs.collect()
    }

    pub fn stop_all(&self) {
        let ids: Vec<u64> = self
            .list()
            .into_iter()
            .filter(AgentSessionInfo::is_active)
            .map(|session| session.id)
            .collect();
        thread::scope(|scope| {
            for id in ids {
                scope.spawn(move || {
                    if let Err(error) = self.stop(id) {
                        eprintln!("cannot stop agent session {id}: {error}");
                    }
                });
            }
        });
    }

    pub fn session(&self, id: u64) -> Option<AgentSessionInfo> {
        self.list().into_iter().find(|session| session.id == id)
    }
}

pub struct AgentRuntime {
    pub registry: AgentRegistry,
    pub supervisor: Arc<AgentSupervisor>,
    pub branches: BranchWatch,
    pub inbox: Inbox,
    worktrees: WorktreeManager,
    setup_jobs: Mutex<HashMap<u64, Arc<Mutex<SetupProgress>>>>,
    archived_worktrees: Mutex<HashSet<u64>>,
    mcp: Option<McpServers>,
}

#[derive(Clone)]
struct SetupProgress {
    output: String,
    exit_code: Option<u32>,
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
    setup_output: Option<String>,
    setup_exit_code: Option<u32>,
    pending_setup: Option<String>,
}

impl AgentRuntime {
    pub fn new(registry: AgentRegistry) -> Self {
        Self::with_pty(registry, Arc::new(Supervisor::new(OUTPUT_LIMIT)))
    }

    pub fn with_pty(registry: AgentRegistry, pty: Arc<Supervisor>) -> Self {
        let supervisor = Arc::new(AgentSupervisor::with_pty(pty));
        Self {
            inbox: Inbox::over(registry.file.clone(), Arc::clone(&supervisor)),
            registry,
            branches: BranchWatch::new(Arc::clone(&supervisor)),
            supervisor,
            worktrees: WorktreeManager::new(),
            setup_jobs: Mutex::new(HashMap::new()),
            archived_worktrees: Mutex::new(HashSet::new()),
            mcp: None,
        }
    }

    pub fn sharing(mut self, mcp: McpServers) -> Self {
        self.mcp = Some(mcp);
        self
    }

    pub fn create_and_start(&self, request: &AgentRequest<'_>) -> Result<AgentSessionInfo> {
        let settings = self.registry.settings()?;
        let definition = settings.definition(request.agent)?;
        require(definition.enabled, ErrorCode::InvalidArgument, || {
            "agent is disabled in settings".to_owned()
        })?;
        let mut workplace = self.workplace(request, &settings)?;
        if request.run_setup
            && let Some(repository) = &workplace.repository
        {
            let setup = crate::worktree_setup::resolve(repository, self.registry.settings_file())?
                .ok_or_else(|| {
                    Error::new(
                        ErrorCode::InvalidArgument,
                        "the repository has no worktree setup configuration",
                    )
                })?;
            require(
                setup.source != "repo" || setup.approved,
                ErrorCode::InvalidArgument,
                || "approve the repository worktree setup command before running it".to_owned(),
            )?;
            let copy =
                crate::worktree_setup::copy_files(repository, &workplace.folder, &setup.copy)?;
            let existing =
                crate::worktree_setup::link_shared(repository, &workplace.folder, &setup.shared)?;
            let mut report = String::new();
            if !copy.missing.is_empty() {
                report.push_str(&format!(
                    "Missing copy files: {}\n",
                    copy.missing.join(", ")
                ));
            }
            if !copy.existing.is_empty() {
                report.push_str(&format!(
                    "Copy files already present: {}\n",
                    copy.existing.join(", ")
                ));
            }
            if !existing.is_empty() {
                report.push_str(&format!(
                    "Shared folders already present: {}\n",
                    existing.join(", ")
                ));
            }
            workplace.setup_output = Some(report.clone());
            if let Some(command) = setup.setup {
                if setup.startup == "wait" {
                    let pty = self.supervisor.terminal_supervisor();
                    let result =
                        crate::worktree_setup::run_setup(&pty, &workplace.folder, &command)?;
                    let output = format!("{report}{}", result.output);
                    workplace.setup_output = Some(output.clone());
                    workplace.setup_exit_code = Some(result.exit_code);
                    require(result.exit_code == 0, ErrorCode::InvalidArgument, || {
                        format!(
                            "worktree setup failed with exit code {}: {}",
                            result.exit_code,
                            output.trim()
                        )
                    })?;
                } else {
                    workplace.pending_setup = Some(command);
                    workplace.setup_output = Some(format!("{report}Setup is running\n"));
                }
            } else {
                workplace.setup_exit_code = Some(0);
            }
        }
        let launch = Launch::of(&definition, settings.agent_permission);
        self.start(&definition, launch, workplace, None)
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
        self.start(&definition, launch, workplace, Some(resumed))
    }

    fn start(
        &self,
        definition: &AgentDefinition,
        launch: Launch,
        workplace: Workplace,
        resumed: Option<Resumed>,
    ) -> Result<AgentSessionInfo> {
        let start = StartPoint::capture(&workplace.folder);
        let launch = self.located(launch).and_then(|mut launch| {
            let mcp_file = self.deliver_mcp(&mut launch, definition, &workplace)?;
            Ok((launch, mcp_file))
        });
        match launch.and_then(|(launch, mcp_file)| {
            self.supervisor
                .start_at(definition, launch, workplace.clone(), mcp_file, resumed)
        }) {
            Ok(id) => {
                self.branches.begin(id, &workplace.folder, start);
                if let Some(command) = workplace.pending_setup.clone() {
                    let progress = Arc::new(Mutex::new(SetupProgress {
                        output: workplace.setup_output.clone().unwrap_or_default(),
                        exit_code: None,
                    }));
                    self.setup_jobs
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(id, Arc::clone(&progress));
                    let folder = workplace.folder.clone();
                    let pty = self.supervisor.terminal_supervisor();
                    thread::spawn(move || {
                        let result = crate::worktree_setup::run_setup(&pty, &folder, &command);
                        let mut progress = progress.lock().unwrap_or_else(PoisonError::into_inner);
                        match result {
                            Ok(result) => {
                                progress.output.push_str(&result.output);
                                progress.exit_code = Some(result.exit_code);
                            }
                            Err(error) => {
                                progress.output.push_str(&error.to_string());
                                progress.exit_code = Some(255);
                            }
                        }
                    });
                }
                self.inbox.follow();
                self.supervisor.session(id).ok_or_else(|| {
                    Error::new(ErrorCode::Internal, "started agent session is missing")
                })
            }
            Err(error) => {
                if let Some(repository) = workplace.repository {
                    let _ = self.worktrees.remove(&repository, &workplace.folder, true);
                }
                Err(error)
            }
        }
    }

    pub fn list_sessions(&self) -> Vec<AgentSessionInfo> {
        let mut sessions = self.supervisor.list();
        let jobs = self
            .setup_jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for session in &mut sessions {
            if let Some(job) = jobs.get(&session.id) {
                let job = job.lock().unwrap_or_else(PoisonError::into_inner);
                session.setup_output = Some(job.output.clone());
                session.setup_exit_code = job.exit_code;
                session.setup_state = Some(
                    if job.exit_code.is_some() {
                        if job.exit_code == Some(0) {
                            "done"
                        } else {
                            "failed"
                        }
                    } else {
                        "running"
                    }
                    .to_owned(),
                );
            }
        }
        sessions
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
                setup_output: None,
                setup_exit_code: None,
                pending_setup: None,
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
            setup_output: None,
            setup_exit_code: None,
            pending_setup: None,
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
        if let Some(job) = self
            .setup_jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
            && job
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .exit_code
                .is_none()
        {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "finish worktree setup before removing its worktree",
            ));
        }
        let repository = self.supervisor.owner_of(id).ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "FLOW did not create this worktree, so it cannot remove it",
            )
        })?;
        let is_shared = self
            .supervisor
            .is_active_in(Path::new(&session.worktree), None);
        require(!is_shared, ErrorCode::InvalidArgument, || {
            "another agent is still running in this worktree".to_owned()
        })?;
        let was_archived = self
            .archived_worktrees
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&id);
        if !archive_failed_confirmed
            && !was_archived
            && let Some(setup) =
                crate::worktree_setup::resolve(&repository, self.registry.settings_file())?
            && let Some(command) = setup.archive.as_deref()
        {
            require(
                setup.source != "repo" || setup.approved,
                ErrorCode::InvalidArgument,
                || {
                    "approve the repository worktree setup command before running archive"
                        .to_owned()
                },
            )?;
            let pty = self.supervisor.terminal_supervisor();
            let result =
                crate::worktree_setup::run_setup(&pty, Path::new(&session.worktree), command)?;
            require(result.exit_code == 0, ErrorCode::InvalidArgument, || {
                format!(
                    "worktree archive failed with exit code {}; confirm removal to continue; output: {}",
                    result.exit_code,
                    result.output.trim()
                )
            })?;
            self.archived_worktrees
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id);
        }
        if archive_failed_confirmed {
            self.archived_worktrees
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id);
        }
        self.worktrees
            .remove(&repository, Path::new(&session.worktree), confirmed)?;
        self.forget(id)
    }

    pub fn forget(&self, id: u64) -> Result<()> {
        self.inbox.refresh();
        self.supervisor.forget(id)?;
        self.branches.forget(id);
        self.archived_worktrees
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
        self.setup_jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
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
        setup_output: None,
        setup_exit_code: None,
        pending_setup: None,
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
