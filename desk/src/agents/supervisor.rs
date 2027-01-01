use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use flow_local::agent_protocol::ActivityUpdate;
use flow_local::branch_trail::StartPoint;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_terminal::{Supervisor, Terminal, TerminalConfig, reserve_id};
use serde::Serialize;

use super::{OUTPUT_LIMIT, Resumed, Start, Workplace, new_hook_session};
use crate::agent_hooks::{
    HookConfiguration, HookCursor, HookStore, claude_hook_installed, hook_time_ms,
};
use crate::agent_launch::{AgentDefinition, Family, Launch, Permission};
use crate::agent_sandbox::{self, AgentSandbox, SANDBOX_PROGRAM, Shut, TemporaryFolder};
use crate::closed_paths::ClosedPaths;
use crate::file_changes::AgentRun;
use crate::mcp_delivery::SessionFile;
use crate::settings::SettingsFile;
use crate::terminal_config::described;
use crate::worktree_command::{WorktreeCommand, WorktreeCommandInfo};

mod history;
mod lifecycle;
mod record;
mod recovery;
#[cfg(target_os = "macos")]
mod resources;
#[cfg(target_os = "macos")]
mod running_model;
use super::launch_queue::LaunchQueue;
use history::{History, Profile};
pub(crate) use record::AgentRecord;
pub use recovery::{AgentLaunchFailure, RecoveryAction, RecoveryAdvice};
#[cfg(target_os = "macos")]
pub(crate) use resources::ResourceSampler;
#[cfg(target_os = "macos")]
pub use resources::{AgentResources, RuntimeActivity, RuntimeDiagnosis};
#[cfg(target_os = "macos")]
pub(crate) use running_model::ModelSync;

pub use lifecycle::{AgentHealth, HealthStatus};
use lifecycle::{IDLE_AFTER, OutputBurst, Phase, ProcessState};

#[derive(Clone, Debug, Serialize)]
pub struct AgentSessionInfo {
    pub codex_stdio: bool,
    pub session_diff: bool,
    pub selection: crate::agent_launch::Selection,
    pub selection_error: Option<String>,
    pub id: u64,
    pub name: String,
    pub provider: String,
    pub family: Option<Family>,
    pub branch: String,
    pub worktree: String,
    pub owns_worktree: bool,
    pub state: String,
    pub health: Option<AgentHealth>,
    pub recovery: Option<RecoveryAdvice>,
    pub exit_code: Option<u32>,
    pub running_seconds: u64,
    pub error: Option<String>,
    pub source: String,
    pub source_reason: Option<String>,
    pub source_error: Option<String>,
    pub question: Option<String>,
    pub turn_error: Option<String>,
    pub invalid_hook_lines: usize,
    pub has_started: bool,
    pub refuses_replaced_desk: bool,
    pub setup: Option<WorktreeCommandInfo>,
    pub archive: Option<WorktreeCommandInfo>,
    pub agent_session_id: Option<String>,
    pub resumed_from: Option<String>,
    pub resumed_title: Option<String>,
}

impl AgentSessionInfo {
    pub fn is_active(&self) -> bool {
        Phase::active(&self.state)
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

use crate::session_impact::{EditSource, IMPACT_SERVER_VARIABLE, SessionImpacts};

pub struct AgentSupervisor {
    impacts: SessionImpacts,
    pub(crate) launches: Arc<LaunchQueue>,
    pub(crate) pty: Arc<Supervisor>,
    hook_state: PathBuf,
    sandbox_program: PathBuf,
    hook_cache: Mutex<HookCache>,
    sessions: Mutex<HashMap<u64, RunningAgent>>,
}

#[derive(Default)]
struct HookCache {
    sequence: u64,
    cursor: HookCursor,
    events: Arc<HashMap<String, Option<ActivityUpdate>>>,
    profiles: Arc<HashMap<String, Arc<Profile>>>,
    history: Arc<History>,
    invalid_lines: usize,
    error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArchiveState {
    Pending,
    Running,
    Failed,
    Settled,
}

struct RunningAgent {
    impact_root: Option<PathBuf>,
    hook_file: Option<PathBuf>,
    config_folder: Option<PathBuf>,
    selection_error: Option<String>,
    is_recorded: bool,
    #[cfg(test)]
    simulated_output: Option<flow_terminal::OutputActivity>,
    selection: crate::agent_launch::Selection,
    terminal: Option<Terminal>,
    name: String,
    provider: String,
    family: Option<Family>,
    branch: String,
    worktree: PathBuf,
    owned_by: Option<PathBuf>,
    started: SystemTime,
    burst: OutputBurst,
    ran_for: Option<Duration>,
    run: Option<AgentRun>,
    was_stopped: bool,
    exit_code: Option<u32>,
    error: Option<String>,
    setup: Option<WorktreeCommand>,
    archive: Option<WorktreeCommand>,
    archive_state: ArchiveState,
    #[cfg(target_os = "macos")]
    resources: Option<AgentResources>,
    cached_policy: history::CachedPolicy,
    hook_session: String,
    last_live_id: Option<String>,
    last_hook_read: u64,
    mcp_file: Option<SessionFile>,
    temporary: Option<TemporaryFolder>,
    resumed: Option<Resumed>,
}

fn config_folder(family: Family, environment: &BTreeMap<String, String>) -> Option<PathBuf> {
    let file = HookConfiguration::user(PathBuf::new()).path_in(family, environment)?;
    file.parent()
        .filter(|folder| folder.is_absolute())
        .map(Path::to_owned)
}

impl Start<'_> {
    fn confined(
        &self,
        hook_state: &Path,
        sandbox_program: &Path,
        shut: &Shut<'_>,
    ) -> Result<(TerminalConfig, TemporaryFolder)> {
        require(self.definition.enabled, ErrorCode::InvalidArgument, || {
            "agent is disabled in settings".to_owned()
        })?;
        require(
            self.launch.program.is_file(),
            ErrorCode::InvalidArgument,
            || "configured agent program is unavailable".to_owned(),
        )?;
        let sandbox = AgentSandbox::new(
            sandbox_program,
            self.definition,
            &self.launch.environment,
            &self.place.folder,
            &self.place.run_in,
            hook_state,
            shut,
        )?;
        let config = self
            .launch
            .environment
            .iter()
            .fold(
                described(TerminalConfig::new(&self.place.run_in)),
                |config, (name, value)| config.environment(name, value),
            )
            .environment("FLOW_AGENT_HOOK_STATE", hook_state.to_string_lossy())
            .environment("FLOW_AGENT_HOOK_SESSION", &self.hook_session);
        let config = match &self.launch.config {
            Some(inline) => config.environment(inline.variable(), inline.text()?),
            None => config,
        };
        if self.launch.codex_stdio {
            let bridge = std::env::current_exe()
                .map_err(|e| Error::new(ErrorCode::Internal, "cannot locate Desk").caused_by(e))?;
            let words = crate::codex_stdio::arguments(&self.launch)?;
            return sandbox.confine(config, &bridge, &words);
        }
        sandbox.confine(config, &self.launch.program, &self.launch.arguments)
    }

    fn session(self, temporary: TemporaryFolder) -> RunningAgent {
        let family = Family::of(self.definition);
        let hook_file = family.and_then(|family| {
            HookConfiguration::user(PathBuf::new()).path_in(family, &self.launch.environment)
        });
        RunningAgent {
            config_folder: family
                .and_then(|family| config_folder(family, &self.launch.environment)),
            selection_error: None,
            hook_file,
            is_recorded: false,
            impact_root: self.launch.codex_stdio.then_some(self.place.run_in),
            #[cfg(test)]
            simulated_output: None,
            selection: self.launch.selection,
            terminal: None,
            name: self.definition.name.clone(),
            provider: self.definition.provider.clone(),
            family,
            branch: self.place.branch,
            worktree: self.place.folder,
            owned_by: self.place.repository,
            started: SystemTime::now(),
            burst: OutputBurst::at_start(Instant::now()),
            ran_for: None,
            run: None,
            was_stopped: false,
            exit_code: None,
            error: None,
            setup: self.setup,
            archive: None,
            archive_state: ArchiveState::Pending,
            #[cfg(target_os = "macos")]
            resources: None,
            cached_policy: Default::default(),
            hook_session: self.hook_session,
            last_live_id: None,
            last_hook_read: 0,
            mcp_file: self.mcp_file,
            temporary: Some(temporary),
            resumed: self.resumed,
        }
    }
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
        Self {
            impacts: SessionImpacts::new(Arc::clone(&pty), claude_hook_installed),
            pty,
            hook_state,
            sandbox_program: PathBuf::from(SANDBOX_PROGRAM),
            launches: Arc::default(),
            hook_cache: Mutex::default(),
            sessions: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn forget_old_hooks(&self) {
        if let Err(error) = HookStore::new(self.hook_state.clone()).reset() {
            self.hooks().error = Some(format!(
                "cannot reset {}: {error}",
                self.hook_state.display()
            ));
        }
    }

    pub(crate) fn restore(
        &self,
        terminal: Terminal,
        record: AgentRecord,
        setup: Option<WorktreeCommand>,
    ) {
        self.watch_hook(&record.hook_session, record.profile.clone());
        let id = terminal.id();
        self.sessions().insert(id, record.session(terminal, setup));
    }

    pub(crate) fn forget_unknown_edits(&self) -> Result<()> {
        let known = self.sessions().keys().copied().collect();
        self.impacts.keep_only(known)
    }

    pub(crate) fn leave(&self) {
        if !self.pty.is_hosted() {
            self.stop_all();
            return;
        }
        let _pause = self.launches.pause();
        for (_, mut session) in self.sessions().drain() {
            std::mem::forget(session.mcp_file.take());
            std::mem::forget(session.temporary.take());
        }
    }

    pub(crate) fn is_waiting(&self) -> bool {
        self.launches.busy()
            || self.sessions().values().any(|session| {
                (session.terminal.is_none() && !session.was_stopped && session.error.is_none())
                    || session
                        .archive
                        .as_ref()
                        .is_some_and(|command| command.info().is_running())
            })
    }

    pub(crate) fn stop_waiting(&self) {
        let _pause = self.launches.pause();
        let waiting: Vec<u64> = self
            .sessions()
            .iter()
            .filter(|(_, session)| session.terminal.is_none() && !session.was_stopped)
            .map(|(id, _)| *id)
            .collect();
        for id in waiting {
            if let Err(error) = self.stop(id) {
                eprintln!("cannot stop agent session {id}: {error}");
            }
        }
        let archives: Vec<_> = self
            .sessions()
            .values()
            .filter_map(|session| session.archive.clone())
            .collect();
        for archive in archives {
            if let Err(error) = archive.stop() {
                eprintln!("cannot stop a worktree archive: {error}");
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn observe_load(
        &self,
        cpu: Option<f32>,
        pressure: Option<flow_local::monitor::Pressure>,
    ) {
        self.launches.observe(cpu, pressure);
    }

    pub fn sandboxed_by(mut self, program: PathBuf) -> Self {
        self.sandbox_program = program;
        self
    }

    pub fn start(
        &self,
        definition: &AgentDefinition,
        branch: String,
        worktree: &Path,
    ) -> Result<u64> {
        let launch = Launch::of(definition, Permission::default());
        launch.selection.check(definition, None)?;
        let _slot = self
            .launches
            .enter(super::Resource::of(definition), super::Origin::New)?;
        let start = Start {
            definition,
            launch,
            place: Workplace {
                repository: None,
                folder: worktree.to_path_buf(),
                run_in: worktree.to_path_buf(),
                branch,
            },
            mcp_file: None,
            resumed: None,
            setup: None,
            hook_session: new_hook_session(definition),
        };
        self.start_at(start, None)
    }

    pub(crate) fn start_at(&self, start: Start<'_>, captured: Option<&StartPoint>) -> Result<u64> {
        let (config, temporary) = self.confined(&start)?;
        let from = SystemTime::now();
        let check = start.launch.permission_check();
        self.register_hook(&start);
        let mut session = start.session(temporary);
        let id = reserve_id();
        let terminal = check()
            .and_then(|()| self.open_agent(id, config.reserved(id), &mut session, captured))
            .inspect_err(|_| self.unregister_hook(&session.hook_session))?;
        session.terminal = Some(terminal);
        session.run = Some(AgentRun::new(id, from));
        self.sessions().insert(id, session);
        Ok(id)
    }

    fn confined(&self, start: &Start<'_>) -> Result<(TerminalConfig, TemporaryFolder)> {
        let host_folder = self.pty.host_folder().map_err(|error| {
            Error::new(
                ErrorCode::Internal,
                "cannot sandbox the agent: the session host folder is unavailable",
            )
            .caused_by(error)
        })?;
        let settings = SettingsFile::new(self.hook_state.with_file_name("settings.json"));
        let paths = ClosedPaths::read(&settings)?;
        let shut = Shut {
            host_folder,
            paths: &paths,
        };
        start.confined(&self.hook_state, &self.sandbox_program, &shut)
    }

    pub(crate) fn hold(&self, start: Start<'_>) -> Result<(u64, TerminalConfig)> {
        let id = reserve_id();
        let (config, temporary) = self.confined(&start)?;
        self.register_hook(&start);
        self.sessions().insert(id, start.session(temporary));
        Ok((id, config.reserved(id)))
    }

    pub(crate) fn awaiting_launch(&self, id: u64) -> bool {
        self.sessions()
            .get(&id)
            .is_some_and(|s| !s.was_stopped && s.error.is_none() && s.terminal.is_none())
    }

    pub(crate) fn release(
        &self,
        id: u64,
        config: TerminalConfig,
        captured: Option<&StartPoint>,
    ) -> Result<bool> {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(&id) else {
            return Ok(false);
        };
        if session.was_stopped {
            return Ok(false);
        }
        let from = SystemTime::now();
        session.terminal = Some(self.open_agent(id, config, session, captured)?);
        session.run = Some(AgentRun::new(id, from));
        Ok(true)
    }

    pub(crate) fn give_up(&self, id: u64, reason: Option<String>) {
        if let Some(session) = self.sessions().get_mut(&id) {
            session.was_stopped |= reason.is_none();
            session.error = reason;
        }
    }

    fn open_agent(
        &self,
        id: u64,
        config: TerminalConfig,
        session: &mut RunningAgent,
        captured: Option<&StartPoint>,
    ) -> Result<Terminal> {
        let desk = std::env::current_exe().map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot locate Desk").caused_by(error)
        })?;
        let is_claude = session.family == Some(Family::Claude)
            && claude_hook_installed(&desk, session.hook_file.as_deref());
        let is_recorded = is_claude || session.impact_root.is_some();
        let folder = session
            .temporary
            .as_ref()
            .map(TemporaryFolder::path)
            .ok_or_else(|| Error::new(ErrorCode::Internal, "the session has no folder"))?;
        let channel = if is_claude { folder } else { Path::new("") };
        let mut config = config.environment("FLOW_CLAUDE_IMPACT", channel.to_string_lossy());
        if is_recorded {
            let server = self.impacts.listen(id, folder)?;
            config = config.environment(IMPACT_SERVER_VARIABLE, server.to_string());
        }
        let profile = self
            .hooks()
            .profiles
            .get(&session.hook_session)
            .map(|profile| Profile::clone(profile))
            .ok_or_else(|| Error::new(ErrorCode::Internal, "the session has no hook profile"))?;
        let record = AgentRecord::of(session, profile, is_recorded, captured);
        let config = config.note(record.note()?).outliving_its_end();
        let opened = self.pty.open(config).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot start configured agent").caused_by(error)
        });
        if !is_recorded {
            return opened;
        }
        let root = session.impact_root.as_ref().unwrap_or(&session.worktree);
        let source = match session.impact_root {
            Some(_) => EditSource::Codex,
            None => EditSource::Claude {
                key: session.hook_session.clone(),
                desk,
                settings: session.hook_file.clone(),
            },
        };
        let recorded = opened.and_then(|terminal| {
            self.impacts
                .record(id, root, source)
                .inspect_err(|_| {
                    let _ = self.pty.close(id);
                })
                .map(|()| terminal)
        });
        if recorded.is_err() {
            self.forget_edits(id);
        }
        session.is_recorded = recorded.is_ok();
        recorded
    }

    fn forget_edits(&self, id: u64) {
        if let Err(error) = self.impacts.forget(id) {
            eprintln!("cannot forget what agent session {id} edited: {error}");
        }
    }

    fn sessions(&self) -> MutexGuard<'_, HashMap<u64, RunningAgent>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn hooks(&self) -> MutexGuard<'_, HookCache> {
        self.hook_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn register_hook(&self, start: &Start<'_>) {
        self.watch_hook(&start.hook_session, Profile::new(start));
    }

    fn watch_hook(&self, key: &str, profile: Profile) {
        let mut cache = self.hooks();
        Arc::make_mut(&mut cache.profiles).insert(key.to_owned(), Arc::new(profile));
        Arc::make_mut(&mut cache.events).insert(key.to_owned(), None);
    }

    fn unregister_hook(&self, key: &str) {
        let mut cache = self.hooks();
        Arc::make_mut(&mut cache.profiles).remove(key);
        Arc::make_mut(&mut cache.events).remove(key);
    }

    fn read_hooks(&self) -> HookReading {
        let mut cache = self.hooks();
        let mut pending = HashMap::<String, ActivityUpdate>::new();
        let mut history = cache.history.clone();
        let HookCache {
            cursor,
            events,
            profiles,
            ..
        } = &mut *cache;
        let result = HookStore::new(self.hook_state.clone()).visit_since(cursor, |mut event| {
            let Some(slot) = events.get(&event.session) else {
                return false;
            };
            let previous = pending.get(&event.session).or(slot.as_ref());
            if !event.is_current(previous, hook_time_ms()) || !event.link_progress(previous) {
                return false;
            }
            if event.agent_session_id.is_none() {
                event.agent_session_id = previous.and_then(|last| last.agent_session_id.clone());
            }
            if let Some(profile) = profiles.get(&event.session) {
                History::observe(&mut history, profile, previous, &event);
            }
            pending.insert(event.session.clone(), event);
            true
        });
        match result {
            Ok(invalid) => {
                for (key, event) in pending {
                    Arc::make_mut(events).insert(key, Some(event));
                }
                cache.history = history;
                cache.invalid_lines += invalid;
                cache.error = None;
            }
            Err(error) => {
                cache.error = Some(format!(
                    "cannot read {}: {error}",
                    self.hook_state.display()
                ));
            }
        }
        cache.sequence += 1;
        HookReading {
            sequence: cache.sequence,
            events: cache.events.clone(),
            profiles: cache.profiles.clone(),
            history: cache.history.clone(),
            invalid_lines: cache.invalid_lines,
            error: cache.error.clone(),
        }
    }

    pub fn list(&self) -> Vec<AgentSessionInfo> {
        self.list_matching(|_| true)
    }

    fn list_matching(&self, matches: impl Fn(&RunningAgent) -> bool) -> Vec<AgentSessionInfo> {
        let hooks = self.read_hooks();
        let mut listed: Vec<_> = self
            .sessions()
            .iter_mut()
            .filter(|(_, session)| matches(session))
            .map(|(id, session)| session.info(*id, &hooks, &self.impacts))
            .collect();
        listed.sort_by_key(|session| session.id);
        listed
    }

    pub fn forget(&self, id: u64) -> Result<()> {
        self.ended(id, "stop the agent before closing its session")?;
        let closed = self.sessions().remove(&id);
        let Some(session) = closed else {
            return Ok(());
        };
        self.unregister_hook(&session.hook_session);
        if session.is_recorded {
            self.forget_edits(id);
        }
        let commands = session.commands().map(|command| command.terminal().id());
        let mut failures = Vec::new();
        for terminal in session.terminal.iter().map(Terminal::id).chain(commands) {
            if let Err(error) = self.pty.close(terminal) {
                failures.push(format!("terminal {terminal}: {error}"));
            }
        }
        require(failures.is_empty(), ErrorCode::Internal, || {
            format!("cannot close agent session {id}: {}", failures.join(", "))
        })
    }

    pub(crate) fn ended(&self, id: u64, refusal: &str) -> Result<AgentSessionInfo> {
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

    pub(crate) fn owner_of(&self, id: u64) -> Option<PathBuf> {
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
        self.launches.cancel(id);
        match (terminal, setup) {
            (Some(terminal), _) => terminal.close().map_err(|error| {
                Error::new(ErrorCode::Internal, "cannot stop agent session").caused_by(error)
            })?,
            (None, Some(setup)) => setup.stop()?,
            (None, None) => {}
        }
        if let Some(session) = self.sessions().get_mut(&id) {
            session.discard_files(id, &self.impacts);
        }
        Ok(())
    }

    pub(crate) fn acknowledge_end(&self, id: u64) {
        if let Some(terminal) = self.terminal(id)
            && let Err(error) = terminal.acknowledge_end()
        {
            eprintln!("cannot confirm the end of agent session {id}: {error}");
        }
    }

    pub fn terminal(&self, id: u64) -> Option<Terminal> {
        self.sessions().get(&id)?.terminal.clone()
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

    pub(crate) fn begin_archive(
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

    pub(crate) fn ensure_archived(
        &self,
        id: u64,
        failure_confirmed: bool,
        archive: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        {
            let mut sessions = self.sessions();
            let session = sessions.get_mut(&id).ok_or_else(|| {
                Error::new(ErrorCode::InvalidArgument, "agent session does not exist")
            })?;
            match session.archive_state {
                ArchiveState::Settled => return Ok(()),
                ArchiveState::Running => {
                    return Err(Error::new(
                        ErrorCode::InvalidArgument,
                        "worktree archive is still running",
                    ));
                }
                ArchiveState::Failed if failure_confirmed => {
                    session.archive_state = ArchiveState::Settled;
                    return Ok(());
                }
                ArchiveState::Pending | ArchiveState::Failed => {
                    session.archive_state = ArchiveState::Running;
                }
            }
        }
        let result = archive();
        if let Some(session) = self.sessions().get_mut(&id) {
            session.archive_state = if result.is_ok() {
                ArchiveState::Settled
            } else {
                ArchiveState::Failed
            };
        }
        result
    }

    pub fn scheduler_metrics(&self) -> super::SchedulerMetrics {
        self.launches.metrics()
    }

    pub fn has_running(&self) -> bool {
        self.launches.busy() || self.list().iter().any(AgentSessionInfo::is_busy)
    }

    pub fn is_active_in(&self, worktree: &Path, except: Option<u64>) -> bool {
        let sessions = self.sessions_in(worktree);
        let mut others = sessions.iter().filter(|session| Some(session.id) != except);
        others.any(AgentSessionInfo::is_active)
    }

    pub(crate) fn starts(&self) -> BTreeMap<u64, u64> {
        let since = |started: SystemTime| {
            let since = started.duration_since(SystemTime::UNIX_EPOCH).ok()?;
            Some(since.as_secs())
        };
        self.sessions()
            .iter()
            .filter_map(|(id, session)| Some((*id, since(session.started)?)))
            .collect()
    }

    pub fn sessions_in(&self, worktree: &Path) -> Vec<AgentSessionInfo> {
        self.list_matching(|session| session.worktree == worktree)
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

    pub(crate) fn disable_claude_channel(&self) -> Result<()> {
        self.impacts.forget_claude()
    }

    pub fn stop_all(&self) {
        let _pause = self.launches.pause();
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

    pub(crate) fn has_session(&self, id: u64) -> bool {
        self.sessions().contains_key(&id)
    }

    pub(crate) fn impacts(&self) -> &SessionImpacts {
        &self.impacts
    }

    pub fn session_diff(&self, id: u64, root: &Path) -> Result<crate::session_impact::SessionDiff> {
        let allowed = self.sessions().get(&id).is_some_and(|session| {
            session.is_recorded && session.impact_root.as_ref().unwrap_or(&session.worktree) == root
        });
        require(allowed, ErrorCode::InvalidArgument, || {
            "session does not belong to this worktree".to_owned()
        })?;
        self.impacts.diff(id, root)?.map_err(|reason| {
            Error::new(
                ErrorCode::Internal,
                match reason {
                    crate::impact::Failure::HistoryReset => {
                        "session history was reset after an unverified edit. The next verified edit starts it again".to_owned()
                    }
                    _ => format!("cannot verify session changes: {reason:?}"),
                },
            )
        })
    }

    pub fn session(&self, id: u64) -> Option<AgentSessionInfo> {
        let hooks = self.read_hooks();
        self.sessions()
            .get_mut(&id)
            .map(|session| session.info(id, &hooks, &self.impacts))
    }
}

struct HookReading {
    sequence: u64,
    events: Arc<HashMap<String, Option<ActivityUpdate>>>,
    profiles: Arc<HashMap<String, Arc<Profile>>>,
    history: Arc<History>,
    invalid_lines: usize,
    error: Option<String>,
}

impl RunningAgent {
    fn commands(&self) -> impl Iterator<Item = &WorktreeCommand> {
        self.setup.iter().chain(&self.archive)
    }

    fn discard_files(&mut self, id: u64, impacts: &SessionImpacts) {
        if self.is_recorded
            && let Err(error) = impacts.end_recording(id)
        {
            eprintln!("cannot stop recording edits of agent session {id}: {error}");
        }
        self.mcp_file = None;
        self.temporary = None;
    }

    fn keeps_diff(&self, id: u64, impacts: &SessionImpacts) -> bool {
        self.is_recorded
            && impacts.keeps_diff(id).unwrap_or_else(|error| {
                eprintln!("cannot check the edits of agent session {id}: {error}");
                false
            })
    }

    fn process_state(&mut self) -> ProcessState {
        if self.error.is_some() {
            return ProcessState::Failed;
        }
        let Some(terminal) = &self.terminal else {
            return ProcessState::Setup;
        };
        let code = match self.exit_code {
            Some(code) => code,
            None => match terminal.try_exit_status() {
                Ok(Some(status)) => status.exit_code(),
                Ok(None) => {
                    let output = terminal.output_activity();
                    #[cfg(test)]
                    let output = self.simulated_output.or(output);
                    return ProcessState::Live(output);
                }
                Err(error) => {
                    self.error = Some(error.to_string());
                    return ProcessState::Failed;
                }
            },
        };
        self.exit_code = Some(code);
        if !self.was_stopped {
            self.error = agent_sandbox::failure(code, || terminal.output_copy());
        }
        ProcessState::Exited(code)
    }

    fn info(&mut self, id: u64, hooks: &HookReading, impacts: &SessionImpacts) -> AgentSessionInfo {
        let process = self.process_state();
        let policy = self
            .cached_policy
            .resolve(&hooks.history, || hooks.profiles.get(&self.hook_session));
        let is_sustained = match process {
            ProcessState::Live(Some(output)) => self.burst.hear(Instant::now(), output.quiet_for),
            _ => true,
        };
        let observed = process.observe(
            self.was_stopped,
            is_sustained,
            hooks
                .events
                .get(&self.hook_session)
                .and_then(Option::as_ref),
        );
        let ran_for = self.started.elapsed().unwrap_or_default();
        if self.ran_for.is_none() {
            let now = SystemTime::now();
            if let (Some(terminal), Some(run)) = (&self.terminal, &mut self.run) {
                let quiet = match process {
                    ProcessState::Live(output) => output.map(|o| o.quiet_for).unwrap_or_default(),
                    _ => terminal.quiet_for(),
                };
                run.hear(now, quiet, IDLE_AFTER);
            }
            if observed.phase.ended() {
                self.ran_for = Some(ran_for);
                if let Some(run) = &mut self.run {
                    run.end(now);
                }
                self.discard_files(id, impacts);
            }
        }
        let update = observed.update;
        if hooks.sequence > self.last_hook_read {
            self.last_hook_read = hooks.sequence;
            if let Some(id) = update.and_then(|event| event.agent_session_id.as_deref())
                && self.last_live_id.as_deref() != Some(id)
            {
                self.last_live_id = Some(id.to_owned());
            }
        }
        let hook = update.map(|update| &update.activity);
        let state = observed.phase.name();
        let health = process.health(self.was_stopped, update, hook_time_ms, policy);
        #[cfg(target_os = "macos")]
        let health = health.map(|mut health| {
            health.runtime = self.resources.and_then(|sample| sample.diagnose(&health));
            health
        });
        let guess_reason = if hooks.error.is_some() {
            "hook_unreadable"
        } else {
            "no_hook"
        };
        AgentSessionInfo {
            codex_stdio: self.impact_root.is_some(),
            session_diff: self.keeps_diff(id, impacts),
            selection: self.selection.clone(),
            selection_error: self.selection_error.clone(),
            id,
            name: self.name.clone(),
            provider: self.provider.clone(),
            family: self.family,
            branch: self.branch.clone(),
            worktree: self.worktree.to_string_lossy().into_owned(),
            owns_worktree: self.owned_by.is_some(),
            state: state.to_owned(),
            recovery: RecoveryAdvice::for_session(
                &observed.phase,
                health.as_ref().map(|h| h.status),
            ),
            health,
            exit_code: self.exit_code,
            running_seconds: self.ran_for.unwrap_or(ran_for).as_secs(),
            error: self.error.clone(),
            source: if hook.is_some() { "hook" } else { "guess" }.to_owned(),
            source_reason: hook.is_none().then(|| guess_reason.to_owned()),
            source_error: hooks.error.clone(),
            question: hook
                .and_then(|activity| activity.question())
                .map(str::to_owned),
            turn_error: hook
                .and_then(|activity| activity.turn_error())
                .map(str::to_owned),
            invalid_hook_lines: hooks.invalid_lines,
            has_started: self.terminal.is_some(),
            refuses_replaced_desk: self
                .terminal
                .as_ref()
                .is_none_or(Terminal::refuses_replaced_desk),
            setup: self.setup.as_ref().map(WorktreeCommand::info),
            archive: self.archive.as_ref().map(WorktreeCommand::info),
            agent_session_id: self.last_live_id.clone(),
            resumed_from: self.resumed.as_ref().map(|past| past.from.clone()),
            resumed_title: self.resumed.as_ref().map(|past| past.title.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::agent_hooks::HookEvent;

    #[test]
    fn mọi_adapter_báo_đúng_vòng_đời_tiến_độ_và_lỗi_thoát() {
        each_adapter(check_session);
    }

    #[test]
    fn mọi_adapter_cô_lập_lỗi_và_nhận_lại_công_việc() {
        each_adapter(check_faults);
    }

    fn each_adapter(check: fn(Family)) {
        let overrides: Vec<_> = std::env::vars_os()
            .map(|(key, _)| key)
            .filter(|key| key.as_encoded_bytes().starts_with(b"OPENCODE_"))
            .collect();
        if !overrides.is_empty() {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            for key in overrides {
                child.env_remove(key);
            }
            let output = child
                .args(["--exact", thread::current().name().unwrap()])
                .output()
                .unwrap();
            let report = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && report.contains("1 passed"),
                "{report} {}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        for &family in Family::ALL {
            check(family);
        }
    }

    struct Fixture {
        root: tempfile::TempDir,
        _home: tempfile::TempDir,
        agent: AgentDefinition,
        desk: AgentSupervisor,
    }

    impl Fixture {
        fn new(family: Family) -> Self {
            use std::fs;
            use std::os::unix::fs::PermissionsExt;

            let root = tempfile::tempdir().unwrap();
            let dir = root.path();
            let program = dir.join(family.name());
            fs::write(
                &program,
                r#"#!/bin/sh
printf '%s\n' "$@" > args
printf %s "$FLOW_AGENT_HOOK_SESSION" > key
read -r reply
case "$reply" in
  disconnect)
    trap '' TERM HUP
    exec </dev/null >/dev/null 2>&1
    printf ready > disconnected
    exec /bin/sleep 20 ;;
  memory)
    printf '%65536s' x
    echo 'allocation failed' >&2
    exit 71 ;;
  finish) exit 0 ;;
  *) exit 17 ;;
esac
"#,
            )
            .unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
            let mut agent = AgentDefinition::new("alias", &program, "local");
            agent.enabled = true;
            let path = dir.join("events");
            let pty = Arc::new(Supervisor::new(OUTPUT_LIMIT));
            let desk = AgentSupervisor::with_hook_state(pty, path);
            let home = tempfile::tempdir().unwrap();
            for variable in ["HOME", "XDG_CONFIG_HOME"] {
                agent
                    .environment
                    .insert(variable.into(), home.path().display().to_string());
            }
            if crate::agent_launch::uses_model_server(&agent) {
                agent.model = Some("fixture-model".into());
            }
            Self {
                root,
                _home: home,
                agent,
                desk,
            }
        }

        fn start(&self, resume: Option<&str>) -> (u64, String) {
            let agent = &self.agent;
            let dir = self.root.path();
            let mut launch = match resume {
                Some(id) => Launch::resuming(agent, Permission::Ask, id).unwrap(),
                None => Launch::of(agent, Permission::Ask),
            };
            launch.selection.check(agent, None).unwrap();
            launch
                .connect_model(|| "127.0.0.1:1".parse(), |_| unreachable!())
                .unwrap();
            let id = self
                .desk
                .start_at(
                    Start {
                        definition: agent,
                        launch,
                        place: Workplace {
                            repository: None,
                            folder: dir.into(),
                            run_in: dir.into(),
                            branch: "main".into(),
                        },
                        mcp_file: None,
                        resumed: resume.map(|id| Resumed {
                            from: id.into(),
                            title: "test".into(),
                        }),
                        setup: None,
                        hook_session: new_hook_session(agent),
                    },
                    None,
                )
                .unwrap();
            let key = self.desk.sessions()[&id].hook_session.clone();
            wait_until(|| std::fs::read_to_string(dir.join("key")).is_ok_and(|k| k == key));
            assert!(key.starts_with(&format!("{}:", Family::of(agent).unwrap().name())));
            (id, key)
        }

        fn send(&self, id: u64, command: &str) {
            self.desk
                .pty
                .terminal(id)
                .unwrap()
                .write_all(format!("{command}\n").as_bytes())
                .unwrap();
        }

        fn emit(&self, key: &str, event: &str, at_ms: u64, session_id: Option<&str>) {
            self.store()
                .record(HookEvent {
                    session: key.into(),
                    event: event.into(),
                    at_ms,
                    session_id: session_id.map(str::to_owned),
                    question: None,
                })
                .unwrap();
        }

        fn store(&self) -> HookStore {
            HookStore::new(self.root.path().join("events"))
        }
    }

    #[track_caller]
    fn wait_until(mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready() {
            assert!(Instant::now() < deadline, "agent fixture timed out");
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn check_session(family: Family) {
        let fixture = Fixture::new(family);
        let (id, key) = fixture.start(None);
        let desk = &fixture.desk;
        let read = || desk.session(id).unwrap();
        assert_eq!(read().family, Some(family));
        assert_eq!(read().source, "guess", "{family:?}");
        check_progress(family, fixture.root.path(), &key, fixture.store(), read);
        fixture.send(id, "exit");
        wait_until(|| !read().is_active());
        let ended = read();
        assert_eq!(ended.state, "failed", "{family:?}");
        assert_eq!(ended.exit_code, Some(17), "{family:?}");
        assert!(
            ended.health.is_none() && ended.question.is_none(),
            "{family:?}"
        );
        desk.forget(id).unwrap();
        assert!(desk.session(id).is_none(), "{family:?}");
    }

    fn check_faults(family: Family) {
        let fixture = Fixture::new(family);
        check_disconnect(&fixture, family);
        let source = "11111111-2222-4333-8444-555555555555";
        let old_key = check_memory_failure(&fixture, family, source);
        check_recovery(&fixture, family, source, &old_key);
    }

    #[test]
    fn lượt_dừng_vì_lỗi_thì_phiên_chờ_kèm_lý_do_chứ_không_phải_đang_hỏi() {
        let fixture = Fixture::new(Family::Claude);
        let (id, key) = fixture.start(None);
        let hear = |event: &str| {
            let event = HookEvent {
                session: key.clone(),
                event: event.into(),
                at_ms: hook_time_ms(),
                session_id: None,
                question: Some("API Error: cut".into()),
            };
            fixture.store().record(event).unwrap();
            let info = fixture.desk.session(id).unwrap();
            (info.state, info.question, info.turn_error)
        };
        let text = || Some("API Error: cut".to_owned());
        assert_eq!(hear("turn_failed"), ("waiting".into(), None, text()));
        assert_eq!(hear("waiting"), ("waiting".into(), text(), None));
        assert_eq!(hear("working"), ("running".into(), None, None));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn tải_cao_không_che_việc_chờ_người_dùng_mất_luồng_hay_nghi_treo() {
        for family in [Family::Claude, Family::Codex] {
            let fixture = Fixture::new(family);
            let desk = &fixture.desk;
            let (id, key) = fixture.start(None);
            let now = hook_time_ms();
            let inspect = |quiet, closed, age, incomplete, busy| {
                {
                    let mut sessions = desk.sessions();
                    let agent = sessions.get_mut(&id).unwrap();
                    agent.simulated_output = Some(flow_terminal::OutputActivity {
                        quiet_for: Duration::from_secs(quiet),
                        closed,
                    });
                    agent.resources = Some(AgentResources {
                        sampled_at: Instant::now() - Duration::from_secs(age),
                        processes: 2,
                        incomplete,
                        footprint_bytes: 1 << 30,
                        cpu_percent: Some(if busy { 99.0 } else { 1.0 }),
                        sustained_cpu: busy,
                        sustained_memory: true,
                    });
                }
                serde_json::to_value(desk.session(id).unwrap()).unwrap()
            };
            let live = inspect(1, false, 0, 0, true);
            assert_eq!(live["health"]["runtime"]["activity"], "computing");
            assert_eq!(live["health"]["runtime"]["sustained_memory"], true);
            assert_eq!(
                inspect(12, false, 0, 0, true)["health"]["runtime"]["activity"],
                "busy_without_progress"
            );
            assert_eq!(
                inspect(12, false, 0, 0, false)["health"]["runtime"]["activity"],
                "quiet"
            );
            assert!(inspect(1, false, 7, 0, true)["health"]["runtime"].is_null());
            assert!(inspect(1, false, 0, 1, true)["health"]["runtime"].is_null());
            fixture.emit(&key, "working", now - 180000, None);
            let stalled = inspect(180, false, 0, 0, true);
            assert_eq!(stalled["health"]["status"], "stall_suspected");
            assert_eq!(stalled["health"]["runtime"]["activity"], "stall_suspected");
            assert_eq!(stalled["health"]["runtime"]["sustained_cpu"], true);
            assert_eq!(stalled["recovery"]["action"], "inspect_session");
            fixture.emit(&key, "working", now - 1000, None);
            assert_eq!(
                inspect(180, false, 0, 0, true)["health"]["runtime"]["activity"],
                "computing"
            );
            fixture.emit(&key, "waiting", now - 500, None);
            assert_eq!(
                inspect(1, false, 0, 0, true)["health"]["runtime"]["activity"],
                "waiting_for_input"
            );
            fixture.emit(&key, "done", now, None);
            assert_eq!(
                inspect(1, false, 0, 0, true)["health"]["runtime"]["activity"],
                "turn_done"
            );
            assert_eq!(
                inspect(1, true, 0, 0, true)["health"]["runtime"]["activity"],
                "output_closed"
            );
            desk.stop(id).unwrap();
            assert!(desk.session(id).unwrap().health.is_none());
            desk.forget(id).unwrap();
        }
    }

    fn check_disconnect(fixture: &Fixture, family: Family) {
        let desk = &fixture.desk;
        let (id, key) = fixture.start(None);
        let now = hook_time_ms();
        if family.adapter().hook_file.is_some() {
            fixture.emit(&key, "working", now - 180000, None);
            fixture.emit(&key, "waiting", now - 180001, None);
            let current = desk.session(id).unwrap();
            assert_eq!(current.state, "running", "{family:?}");
            assert_eq!(current.invalid_hook_lines, 1, "{family:?}");
        }
        fixture.send(id, "disconnect");
        wait_until(|| fixture.root.path().join("disconnected").is_file());
        let terminal = desk.pty.terminal(id).unwrap();
        assert!(terminal.try_exit_status().unwrap().is_none(), "{family:?}");
        let observe = |closed| {
            desk.sessions().get_mut(&id).unwrap().simulated_output =
                Some(flow_terminal::OutputActivity {
                    quiet_for: Duration::from_secs(180),
                    closed,
                });
            desk.session(id).unwrap().health.unwrap().status
        };
        assert_eq!(
            observe(false),
            if family.adapter().hook_file.is_some() {
                HealthStatus::StallSuspected
            } else {
                HealthStatus::Quiet
            },
            "{family:?}"
        );
        assert_eq!(observe(true), HealthStatus::OutputClosed, "{family:?}");
        let live = serde_json::to_value(desk.session(id).unwrap()).unwrap();
        assert_eq!(live["recovery"]["action"], "inspect_session", "{family:?}");
        assert_eq!(
            live["recovery"]["retry_delays_seconds"],
            serde_json::json!([])
        );
        assert!(desk.session(id).unwrap().is_active(), "{family:?}");
        assert!(desk.forget(id).is_err(), "{family:?}");
        let stopping = Instant::now();
        desk.stop(id).unwrap();
        assert!(stopping.elapsed() < Duration::from_secs(10), "{family:?}");
        assert!(terminal.try_exit_status().unwrap().is_some(), "{family:?}");
        assert!(terminal.output_activity().unwrap().closed, "{family:?}");
        fixture.emit(&key, "waiting", now, None);
        let stopped = desk.session(id).unwrap();
        assert_eq!(stopped.state, "stopped", "{family:?}");
        assert!(
            stopped.health.is_none() && stopped.source == "guess",
            "{family:?}"
        );
        desk.forget(id).unwrap();
        assert!(desk.pty.terminal(id).is_err(), "{family:?}");
    }

    fn check_memory_failure(fixture: &Fixture, family: Family, source: &str) -> String {
        let desk = &fixture.desk;
        let (failed, old_key) = fixture.start(None);
        if family.adapter().hook_file.is_some() {
            fixture.emit(&old_key, "working", hook_time_ms(), Some(source));
            assert_eq!(
                desk.session(failed).unwrap().agent_session_id.as_deref(),
                Some(source),
                "{family:?}"
            );
        }
        let terminal = desk.pty.terminal(failed).unwrap();
        fixture.send(failed, "memory");
        wait_until(|| !desk.session(failed).unwrap().is_active());
        let info = desk.session(failed).unwrap();
        assert_eq!(info.state, "failed", "{family:?}");
        assert_eq!(info.exit_code, Some(71), "{family:?}");
        assert_eq!(
            serde_json::to_value(&info).unwrap()["recovery"]["action"],
            "review_failure",
            "{family:?}"
        );
        wait_until(|| {
            terminal
                .output_activity()
                .is_some_and(|output| output.closed)
        });
        assert!(
            terminal.discarded_bytes().unwrap() >= 65536 - OUTPUT_LIMIT as u64,
            "{family:?}"
        );
        let tail = terminal.output_copy().unwrap();
        assert!(
            tail.discarded > 0 && tail.bytes.len() <= OUTPUT_LIMIT,
            "{family:?}"
        );
        assert!(
            String::from_utf8_lossy(&tail.bytes).contains("allocation failed"),
            "{family:?}"
        );
        desk.forget(failed).unwrap();

        old_key
    }

    fn check_recovery(fixture: &Fixture, family: Family, source: &str, old_key: &str) {
        let desk = &fixture.desk;
        let resume = family.supports_resume().then_some(source);
        let (next, new_key) = fixture.start(resume);
        assert_ne!(old_key, new_key, "{family:?}");
        let args = std::fs::read_to_string(fixture.root.path().join("args")).unwrap();
        assert_eq!(
            args.matches(source).count(),
            usize::from(resume.is_some()),
            "{family:?}"
        );
        let before = desk.session(next).unwrap().invalid_hook_lines;
        fixture.emit(old_key, "done", hook_time_ms(), Some(source));
        let recovered = desk.session(next).unwrap();
        assert_eq!(recovered.invalid_hook_lines, before + 1, "{family:?}");
        assert_eq!(recovered.source, "guess", "{family:?}");
        assert_eq!(recovered.resumed_from.as_deref(), resume, "{family:?}");
        assert!(recovered.is_active(), "{family:?}");
        fixture.send(next, "finish");
        wait_until(|| !desk.session(next).unwrap().is_active());
        assert_eq!(desk.session(next).unwrap().state, "exited", "{family:?}");
        desk.forget(next).unwrap();
        assert!(desk.list().is_empty(), "{family:?}");
    }

    fn check_progress(
        family: Family,
        dir: &Path,
        key: &str,
        store: HookStore,
        read: impl Fn() -> AgentSessionInfo,
    ) {
        use std::fs;
        let config = HookConfiguration::new(dir.into(), "/fixture/desk".into());
        if let Some(path) = family.hook_file(None, dir) {
            assert_eq!(
                config.set(family.name(), true).unwrap().status,
                "installed",
                "{family:?}"
            );
            let installed: serde_json::Value =
                serde_json::from_slice(&fs::read(path).unwrap()).unwrap();

            let now = hook_time_ms() - 100;
            for (index, (name, event, state, status)) in [
                (
                    "UserPromptSubmit",
                    "working",
                    "running",
                    HealthStatus::Working,
                ),
                (
                    "PreToolUse",
                    "tool_progress",
                    "running",
                    HealthStatus::Working,
                ),
                (
                    "PostToolUse",
                    "tool_progress",
                    "running",
                    HealthStatus::Working,
                ),
                (
                    "PermissionRequest",
                    "waiting",
                    "waiting",
                    HealthStatus::WaitingForInput,
                ),
                ("Stop", "done", "done", HealthStatus::TurnDone),
                (
                    "UserPromptSubmit",
                    "working",
                    "running",
                    HealthStatus::Working,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let command = &installed["hooks"][name][0]["hooks"][0]["command"];
                assert_eq!(
                    command,
                    &format!(
                        "[ ! -x '/fixture/desk' ] || '/fixture/desk' --flow-agent-hook {event}"
                    ),
                    "{family:?} {name}"
                );
                store
                    .record(HookEvent {
                        session: key.into(),
                        session_id: None,
                        event: event.into(),
                        question: Some("Continue?".into()),
                        at_ms: now + index as u64,
                    })
                    .unwrap();
                let info = read();
                assert!(info.is_active(), "{family:?} {name}");
                assert_eq!(info.source, "hook", "{family:?} {name}");
                assert_eq!(info.state, state, "{family:?} {name}");
                assert_eq!(info.health.unwrap().status, status, "{family:?} {name}");
                assert_eq!(
                    info.question.as_deref(),
                    (event == "waiting").then_some("Continue?"),
                    "{family:?} {name}"
                );
                assert_eq!(
                    info.turn_error.as_deref(),
                    (event == "turn_failed").then_some("Continue?"),
                    "{family:?} {name}"
                );
                assert_eq!(info.invalid_hook_lines, 0, "{family:?} {name}");
            }
        } else {
            assert!(config.set(family.name(), true).is_err(), "{family:?}");
        }
    }

    #[test]
    fn chỉ_giữ_hook_của_phiên_còn_được_quản_lý() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("hooks.jsonl");
        let supervisor =
            AgentSupervisor::with_hook_state(Arc::new(Supervisor::new(16384)), path.clone());
        let store = HookStore::new(path);
        let mut agent = AgentDefinition::new("test", Path::new("/bin/sleep"), "local");
        agent.enabled = true;
        agent.arguments = vec!["30".into()];
        assert!(
            supervisor
                .start(&agent, "main".into(), &root.path().join("missing"))
                .is_err()
        );
        assert!(supervisor.read_hooks().events.is_empty());
        let id = supervisor
            .start(&agent, "main".into(), root.path())
            .unwrap();
        let key = supervisor.sessions()[&id].hook_session.clone();
        let emit = |session: &str| {
            store
                .record(HookEvent {
                    session: session.into(),
                    session_id: None,
                    event: "working".into(),
                    at_ms: 1,
                    question: None,
                })
                .unwrap()
        };
        emit(&key);
        assert_eq!(supervisor.session(id).unwrap().source, "hook");
        supervisor.stop(id).unwrap();
        supervisor.forget(id).unwrap();
        emit(&key);
        for i in 0..256 {
            emit(&format!("unknown:{i}"));
        }
        let snapshot = supervisor.read_hooks();
        assert!(snapshot.events.is_empty());
        assert_eq!(snapshot.invalid_lines, 257);
        assert_eq!(supervisor.read_hooks().invalid_lines, 257);
    }

    #[test]
    fn ảnh_chụp_hook_cũ_không_ghi_đè_mã_mới() {
        let root = tempfile::tempdir().unwrap();
        let supervisor = AgentSupervisor::with_hook_state(
            Arc::new(Supervisor::new(1024)),
            root.path().join("events"),
        );
        let mut agent = AgentDefinition::new("test", Path::new("/bin/sleep"), "local");
        agent.enabled = true;
        agent.arguments = vec!["30".into()];
        let id = supervisor
            .start(&agent, "main".into(), root.path())
            .unwrap();
        let key = supervisor.sessions()[&id].hook_session.clone();
        let snapshot = |session: &str| {
            let mut reading = supervisor.read_hooks();
            Arc::make_mut(&mut reading.events).insert(
                key.clone(),
                Some(ActivityUpdate {
                    activity: flow_local::agent_protocol::Activity::Working,
                    session: key.clone(),
                    agent_session_id: Some(session.to_owned()),
                    at_ms: 1,
                }),
            );
            reading
        };
        let old = snapshot("old");
        let new = snapshot("new");
        let mut sessions = supervisor.sessions();
        let session = sessions.get_mut(&id).unwrap();
        session.info(id, &new, &supervisor.impacts);
        assert_eq!(
            session
                .info(id, &old, &supervisor.impacts)
                .agent_session_id
                .as_deref(),
            Some("new")
        );
    }
}
