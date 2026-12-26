use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use flow_local::agent_protocol::ActivityUpdate;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_terminal::{Supervisor, Terminal, TerminalConfig, reserve_id};
use serde::Serialize;

use super::{AgentDefinition, OUTPUT_LIMIT, Resumed, Start, Workplace, new_hook_session};
use crate::agent_hooks::{HookReport, HookStore, hook_time_ms};
use crate::agent_launch::{Family, Launch, Permission};
use crate::agent_sandbox::{self, AgentSandbox, SANDBOX_PROGRAM, TemporaryFolder};
use crate::file_changes::AgentRun;
use crate::mcp_delivery::SessionFile;
use crate::terminals::described;
use crate::worktree_command::{WorktreeCommand, WorktreeCommandInfo};

const IDLE_AFTER: Duration = Duration::from_secs(8);
const SETTING_UP: &str = "setup";

#[derive(Clone, Debug, Serialize)]
pub struct AgentSessionInfo {
    pub selection: crate::agent_launch::Selection,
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
    pub agent_session_id: Option<String>,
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

pub struct AgentSupervisor {
    pub(super) pty: Arc<Supervisor>,
    hook_state: PathBuf,
    sandbox_program: PathBuf,
    hook_cache: Mutex<HookCache>,
    sessions: Mutex<HashMap<u64, RunningAgent>>,
}

#[derive(Default)]
struct HookCache {
    offset: u64,
    events: HashMap<String, ActivityUpdate>,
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
    selection: crate::agent_launch::Selection,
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
    archive_state: ArchiveState,
    hook_session: String,
    mcp_file: Option<SessionFile>,
    temporary: Option<TemporaryFolder>,
    resumed: Option<Resumed>,
}

impl Start<'_> {
    fn confined(
        &self,
        hook_state: &Path,
        sandbox_program: &Path,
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
        sandbox.confine(config, &self.launch.program, &self.launch.arguments)
    }

    fn session(self, temporary: TemporaryFolder) -> RunningAgent {
        RunningAgent {
            selection: self.launch.selection,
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
            archive_state: ArchiveState::Pending,
            hook_session: self.hook_session,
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
        let mut hook_cache = HookCache::default();
        if let Err(error) = HookStore::new(hook_state.clone()).reset() {
            hook_cache.error = Some(format!("cannot reset {}: {error}", hook_state.display()));
        }
        Self {
            pty,
            hook_state,
            sandbox_program: PathBuf::from(SANDBOX_PROGRAM),
            hook_cache: Mutex::new(hook_cache),
            sessions: Mutex::new(HashMap::new()),
        }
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
        self.start_at(Start {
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
        })
    }

    pub(super) fn start_at(&self, start: Start<'_>) -> Result<u64> {
        let (config, temporary) = start.confined(&self.hook_state, &self.sandbox_program)?;
        let from = SystemTime::now();
        let check = start.launch.permission_check();
        check()?;
        let terminal = self.open_agent(config)?;
        let id = terminal.id();
        let mut session = start.session(temporary);
        session.terminal = Some(terminal);
        session.run = Some(AgentRun::new(id, from));
        self.sessions().insert(id, session);
        Ok(id)
    }

    pub(super) fn hold(&self, start: Start<'_>) -> Result<(u64, TerminalConfig)> {
        let id = reserve_id();
        let (config, temporary) = start.confined(&self.hook_state, &self.sandbox_program)?;
        self.sessions().insert(id, start.session(temporary));
        Ok((id, config.reserved(id)))
    }

    pub(super) fn release(&self, id: u64, config: TerminalConfig) -> Result<bool> {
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

    pub(super) fn give_up(&self, id: u64, reason: Option<String>) {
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
            let now_ms = hook_time_ms();
            for mut event in report.events {
                let previous = cache.events.get(&event.session);
                if event.is_current(previous, now_ms) {
                    if event.agent_session_id.is_none() {
                        event.agent_session_id =
                            previous.and_then(|last| last.agent_session_id.clone());
                    }
                    cache.events.insert(event.session.clone(), event);
                } else {
                    cache.invalid_lines += 1;
                }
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

    pub(super) fn ended(&self, id: u64, refusal: &str) -> Result<AgentSessionInfo> {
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

    pub(super) fn owner_of(&self, id: u64) -> Option<PathBuf> {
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
            session.discard_files();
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

    pub(super) fn begin_archive(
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

    pub(super) fn ensure_archived(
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
    events: HashMap<String, ActivityUpdate>,
    invalid_lines: usize,
    error: Option<String>,
}

impl RunningAgent {
    fn commands(&self) -> impl Iterator<Item = &WorktreeCommand> {
        self.setup.iter().chain(&self.archive)
    }

    fn discard_files(&mut self) {
        self.mcp_file = None;
        self.temporary = None;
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
                Ok(Some(status)) => {
                    let code = status.exit_code();
                    self.exit_code = Some(code);
                    if !self.was_stopped && self.error.is_none() {
                        self.error = agent_sandbox::failure(code, &terminal.output_copy());
                    }
                }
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
            self.discard_files();
        }
        let update = hooks.events.get(&self.hook_session).filter(|_| {
            self.terminal.is_some()
                && self.exit_code.is_none()
                && self.error.is_none()
                && !self.was_stopped
        });
        let hook = update.map(|update| &update.activity);
        let state = hook.map_or(state, |activity| activity.state());
        let guess_reason = if hooks.error.is_some() {
            "hook_unreadable"
        } else {
            "no_hook"
        };
        AgentSessionInfo {
            selection: self.selection.clone(),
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
            question: hook
                .and_then(|activity| activity.question())
                .map(str::to_owned),
            invalid_hook_lines: hooks.invalid_lines,
            has_started: self.terminal.is_some(),
            setup: self.setup.as_ref().map(WorktreeCommand::info),
            archive: self.archive.as_ref().map(WorktreeCommand::info),
            agent_session_id: update.and_then(|event| event.agent_session_id.clone()),
            resumed_from: self.resumed.as_ref().map(|past| past.from.clone()),
            resumed_title: self.resumed.as_ref().map(|past| past.title.clone()),
        }
    }
}
