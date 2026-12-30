use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flow_local::branch_trail::StartPoint;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::past_sessions::PastSession;
use flow_terminal::{Adopted, Supervisor, TerminalConfig};
use serde::Deserialize;

use crate::agent_hooks::HookConfiguration;
use crate::agent_launch::{AgentDefinition, AgentSettings, Family, Launch};
use crate::agent_version::AgentVersion;
use crate::agents::{
    AgentRecord, AgentRegistry, AgentSessionInfo, AgentSupervisor, OUTPUT_LIMIT, Origin, Pending,
    Resource, Resumed, Slot, Start, Workplace, new_hook_session,
};
use crate::branches::BranchWatch;
use crate::git_turns::{GitTurns, Scope};
use crate::inbox::Inbox;
use crate::mcp_delivery::SessionFile;
use crate::mcp_servers::McpServers;
use crate::worktree_command::{CommandState, WorktreeCommand};
use crate::worktree_setup::{self, ResolvedWorktreeSetup};

const ARCHIVE_LIMIT: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct NotRestored {
    pub failures: Vec<String>,
    pub has_ended: bool,
}

fn has_ended_since(booted_at: Option<i64>, hosts: &[SystemTime]) -> bool {
    let booted = Duration::from_secs(booted_at.unwrap_or_default().max(0) as u64);
    hosts.iter().any(|started| *started >= UNIX_EPOCH + booted)
}

#[cfg(target_os = "macos")]
fn booted_at() -> Option<i64> {
    flow_local::monitor::booted_at()
}

#[cfg(not(target_os = "macos"))]
fn booted_at() -> Option<i64> {
    None
}

pub struct WorktreeManager;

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

type ConfirmStdio<'a> = dyn Fn(&dyn crate::agent_launch::Review) -> Result<bool> + 'a;

pub struct AgentRuntime {
    pub registry: AgentRegistry,
    pub supervisor: Arc<AgentSupervisor>,
    pub branches: BranchWatch,
    pub turns: GitTurns,
    pub inbox: Inbox,
    worktrees: WorktreeManager,
    archive_limit: Duration,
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

impl Workplace {
    fn start_error(&self, error: Error) -> Error {
        if self.repository.is_none() {
            return error;
        }
        Error::new(
            error.code,
            format!("{error}; new worktree kept at {}", self.folder.display()),
        )
        .caused_by(error)
    }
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
            .settings_file()
            .path()
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let hook_state = data_directory.join("agent-hooks.jsonl");
        let supervisor = Arc::new(AgentSupervisor::with_hook_state(pty, hook_state.clone()));
        Self {
            inbox: Inbox::over(registry.settings_file().clone(), Arc::clone(&supervisor)),
            registry,
            branches: BranchWatch::new(Arc::clone(&supervisor)),
            turns: GitTurns::default(),
            supervisor,
            worktrees: WorktreeManager::new(),
            archive_limit: ARCHIVE_LIMIT,
            mcp: None,
        }
    }

    fn user_hooks() -> Result<HookConfiguration> {
        let desk = std::env::current_exe().map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot locate Desk").caused_by(error)
        })?;
        Ok(HookConfiguration::user(desk))
    }

    pub fn hooks(&self) -> Result<HookConfiguration> {
        Ok(Self::user_hooks()?.used_by(&self.registry.settings()?.agents))
    }

    pub fn checked_hooks(&self) -> Result<HookConfiguration> {
        let agents = self.registry.settings()?.agents;
        Ok(Self::user_hooks()?.checked_for(&agents, |agent| {
            let program = self.registry.path.locate(&agent.program);
            AgentVersion::read(&program.ok_or("the program was not found in PATH")?)
        }))
    }

    pub fn restore(&self, adopted: Adopted) -> NotRestored {
        let mut failures: Vec<String> = adopted.failures.iter().map(ToString::to_string).collect();
        let mut commands = HashMap::new();
        let mut agents = Vec::new();
        for (terminal, note) in adopted.terminals {
            match AgentRecord::from_note(&note) {
                Some(Ok(record)) => agents.push((terminal, record)),
                Some(Err(error)) => failures.push(format!(
                    "terminal {} has a session record this version cannot read: {error}",
                    terminal.id()
                )),
                None if WorktreeCommand::is_noted(&note) => {
                    commands.insert(terminal.id(), WorktreeCommand::resumed(terminal));
                }
                None => {}
            }
        }
        let knows_every_agent = failures.is_empty() && adopted.held_by_others == 0;
        if knows_every_agent {
            if agents.is_empty() {
                self.supervisor.forget_old_hooks();
            }
            if let Some(mcp) = &self.mcp {
                let kept: Vec<_> = agents
                    .iter()
                    .filter_map(|(_, record)| record.mcp_file().cloned())
                    .collect();
                mcp.remove_stale_files(&kept);
            }
        }
        agents.sort_by_key(|(terminal, _)| terminal.id());
        for (terminal, mut record) in agents {
            let setup = record.setup.and_then(|id| commands.remove(&id));
            let id = terminal.id();
            let worktree = record.worktree.clone();
            let captured = record.take_start();
            if let Some(command) = setup.clone() {
                thread::spawn(move || command.finish(None));
            }
            self.supervisor.restore(terminal, record, setup);
            self.branches.begin(id, &worktree, captured);
        }
        for id in commands.into_keys() {
            if let Err(error) = self.supervisor.pty.close(id) {
                failures.push(format!(
                    "cannot stop an unfinished worktree command: {error}"
                ));
            }
        }
        if knows_every_agent && let Err(error) = self.supervisor.forget_unknown_edits() {
            failures.push(error.to_string());
        }
        let sessions = self.supervisor.list();
        self.inbox.restore(&sessions, adopted.held_by_others == 0);
        if !sessions.is_empty() {
            self.inbox.follow();
        }
        NotRestored {
            failures,
            has_ended: has_ended_since(booted_at(), &adopted.ended),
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

    pub(crate) fn prepare_launch(&self, resume_id: Option<&str>) -> Result<Pending> {
        match resume_id {
            Some(id) => self.supervisor.launches.prepare_resume(id),
            None => self.supervisor.launches.prepare(),
        }
    }

    fn recheck_settings(
        registry: &AgentRegistry,
        definition: &AgentDefinition,
        permission: crate::agent_launch::Permission,
    ) -> Result<AgentSettings> {
        let current = registry.settings()?;
        require(
            current.definition(&definition.name)? == *definition
                && current.agent_permission == permission,
            ErrorCode::InvalidArgument,
            || "agent settings changed while waiting, retry startup".into(),
        )?;
        Ok(current)
    }

    fn admit(
        &self,
        agent: &str,
        origin: Origin,
        pending: Pending,
    ) -> Result<(Slot<'_>, AgentSettings, AgentDefinition)> {
        let settings = self.registry.settings()?;
        let definition = settings.definition(agent)?;
        let resource = Resource::of(&definition);
        let slot = self.supervisor.launches.admit(resource, origin, pending)?;
        if slot.waited {
            let current =
                Self::recheck_settings(&self.registry, &definition, settings.agent_permission)?;
            return Ok((slot, current, definition));
        }
        Ok((slot, settings, definition))
    }

    pub fn create_and_start(&self, request: &AgentRequest<'_>) -> Result<AgentSessionInfo> {
        self.create_prepared(request, self.prepare_launch(None)?, None)
    }

    pub(crate) fn create_prepared(
        &self,
        request: &AgentRequest<'_>,
        pending: Pending,
        confirm_stdio: Option<&ConfirmStdio<'_>>,
    ) -> Result<AgentSessionInfo> {
        let (_slot, settings, definition) = self.admit(request.agent, Origin::New, pending)?;
        require(definition.enabled, ErrorCode::InvalidArgument, || {
            "agent is disabled in settings".to_owned()
        })?;
        let launch = Launch::of(&definition, settings.agent_permission);
        self.registry.check_selection(&definition, &launch)?;
        let setup = self.setup_for(request)?;
        let mut launch = self.connected(self.located(launch)?)?;
        if let Some(confirm) = confirm_stdio {
            require(
                Family::of(&definition) == Some(Family::Codex) && definition.arguments.is_empty(),
                ErrorCode::InvalidArgument,
                || "App Server requires Codex without custom arguments".into(),
            )?;
            let review = crate::codex_stdio::ReviewLaunch::new(&launch)?;
            require(confirm(&review)?, ErrorCode::InvalidArgument, || {
                "Codex App Server launch cancelled".into()
            })?;
            launch.codex_stdio = true;
        }
        let workplace = self.workplace(request, &settings)?;
        let opened = match (&setup, &workplace.repository) {
            (Some(setup), Some(repository)) => Some(
                self.open_setup(repository, &workplace.folder, setup)
                    .map_err(|error| workplace.start_error(error))?,
            ),
            _ => None,
        };
        self.start(&definition, launch, workplace, None, opened, &settings)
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

    pub fn resume(&self, past: &PastSession) -> Result<AgentSessionInfo> {
        self.resume_prepared(past, self.prepare_launch(Some(&past.id))?)
    }

    pub(crate) fn resume_prepared(
        &self,
        past: &PastSession,
        pending: Pending,
    ) -> Result<AgentSessionInfo> {
        require(past.folder_exists, ErrorCode::InvalidArgument, || {
            format!("the folder of this session is gone: {}", past.folder)
        })?;
        let worktree = past.worktree.as_deref().ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                format!("{} is not inside a git worktree", past.folder),
            )
        })?;
        let (_slot, settings, definition) = self.admit(&past.agent, Origin::Resume, pending)?;
        let is_running = self.supervisor.list().iter().any(|session| {
            session.is_active()
                && session
                    .family
                    .is_some_and(|family| family.name() == past.agent)
                && session
                    .agent_session_id
                    .as_ref()
                    .or(session.resumed_from.as_ref())
                    == Some(&past.id)
        });
        require(!is_running, ErrorCode::InvalidArgument, || {
            "this session is already running in Desk".to_owned()
        })?;
        require(
            Family::of(&definition).is_some_and(|family| family.name() == past.agent),
            ErrorCode::InvalidArgument,
            || {
                format!(
                    "the configured program does not match the {} session",
                    past.agent
                )
            },
        )?;
        let launch = Launch::resuming(&definition, settings.agent_permission, &past.id)?;
        self.registry.check_selection(&definition, &launch)?;
        let launch = self.connected(launch)?;
        let workplace = Workplace {
            run_in: PathBuf::from(&past.folder),
            ..existing_worktree(Path::new(worktree))?
        };
        let resumed = Resumed {
            from: past.id.clone(),
            title: past.title.clone(),
        };
        self.start(
            &definition,
            launch,
            workplace,
            Some(resumed),
            None,
            &settings,
        )
    }

    fn start(
        &self,
        definition: &AgentDefinition,
        launch: Launch,
        workplace: Workplace,
        resumed: Option<Resumed>,
        setup: Option<OpenedSetup>,
        settings: &AgentSettings,
    ) -> Result<AgentSessionInfo> {
        let command = setup.as_ref().map(|setup| setup.command.clone());
        let is_awaited = setup.is_some_and(|setup| setup.is_awaited);
        let started = self.located(launch).and_then(|mut launch| {
            launch.load_rules(&workplace.folder)?;
            let mcp_file = self.deliver_mcp(
                &mut launch,
                definition,
                &workplace,
                settings.worktree_directory.as_deref(),
            )?;
            let start = Start {
                definition,
                launch,
                place: workplace.clone(),
                mcp_file,
                resumed,
                setup: command.clone(),
                hook_session: new_hook_session(definition),
            };
            match &command {
                Some(command) if is_awaited => {
                    let resource = Resource::of(definition);
                    let check_personal = start.launch.permission_check();
                    let registry = self.registry.clone();
                    let original = definition.clone();
                    let permission = settings.agent_permission;
                    let check = move || {
                        Self::recheck_settings(&registry, &original, permission)?;
                        check_personal()
                    };
                    let (id, config) = self.supervisor.hold(start)?;
                    self.start_after(
                        command.clone(),
                        id,
                        config,
                        &workplace.folder,
                        resource,
                        check,
                    );
                    Ok(id)
                }
                _ => {
                    let captured = StartPoint::capture(&workplace.folder);
                    let id = self.supervisor.start_at(start, captured.as_ref().ok())?;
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
                Err(workplace.start_error(error))
            }
        }
    }

    fn start_after(
        &self,
        setup: WorktreeCommand,
        id: u64,
        config: TerminalConfig,
        worktree: &Path,
        resource: Resource,
        check: impl FnOnce() -> Result<()> + Send + 'static,
    ) {
        let supervisor = Arc::clone(&self.supervisor);
        let branches = self.branches.clone();
        let worktree = worktree.to_owned();
        thread::spawn(move || {
            let ended = setup.finish(None);
            match ended.state {
                CommandState::Done => {
                    let slot =
                        supervisor
                            .launches
                            .acquire(resource, Origin::Setup(id), None, || {
                                supervisor.awaiting_launch(id)
                            });
                    let _slot = match slot {
                        Ok(slot) => slot,
                        Err(error) => {
                            if supervisor.awaiting_launch(id) {
                                supervisor.give_up(id, Some(error.to_string()));
                            }
                            return;
                        }
                    };
                    let captured = StartPoint::capture(&worktree);
                    match check()
                        .and_then(|()| supervisor.release(id, config, captured.as_ref().ok()))
                    {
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

    fn connected(&self, mut launch: Launch) -> Result<Launch> {
        launch.connect_model(
            || self.registry.settings_file().model_endpoint(),
            |endpoint| self.registry.served_models(endpoint),
        )?;
        Ok(launch)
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
        worktree_directory: Option<&Path>,
    ) -> Result<Option<SessionFile>> {
        let Some(mcp) = &self.mcp else {
            return Ok(None);
        };
        mcp.deliver(
            launch,
            definition,
            &workplace.folder,
            &workplace.run_in,
            worktree_directory,
            || match &workplace.repository {
                Some(repository) => Ok(repository.clone()),
                None => main_worktree(&workplace.folder),
            },
        )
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
        self.supervisor
            .ensure_archived(id, archive_failed_confirmed, || {
                self.archive(id, &repository, worktree)
            })?;
        let turn = self
            .turns
            .take("remove worktree", vec![Scope::worktree(worktree)])?;
        self.check_unshared(worktree)?;
        self.worktrees.remove(&repository, worktree, confirmed)?;
        drop(turn);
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
        let result = self.supervisor.forget(id);
        if result.is_ok() || !self.supervisor.has_session(id) {
            self.branches.forget(id);
        }
        result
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

pub(crate) fn main_worktree(place: &Path) -> Result<PathBuf> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chỉ_báo_tiến_trình_giữ_phiên_đã_dừng_từ_lần_bật_máy_này() {
        let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
        assert!(!has_ended_since(Some(100), &[]));
        assert!(!has_ended_since(Some(100), &[at(99)]));
        assert!(has_ended_since(Some(100), &[at(99), at(101)]));
        assert!(has_ended_since(None, &[at(99)]));
        #[cfg(target_os = "macos")]
        assert!(has_ended_since(booted_at(), &[SystemTime::now()]));
    }
}
