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
use crate::agent_hooks::{HookCursor, HookStore, hook_time_ms};
use crate::agent_launch::{Family, Launch, Permission};
use crate::agent_sandbox::{self, AgentSandbox, SANDBOX_PROGRAM, TemporaryFolder};
use crate::file_changes::AgentRun;
use crate::mcp_delivery::SessionFile;
use crate::terminals::described;
use crate::worktree_command::{WorktreeCommand, WorktreeCommandInfo};

mod history;
mod lifecycle;
use super::launch_queue::LaunchQueue;
use history::{History, Profile};

pub use lifecycle::{AgentHealth, HealthStatus};
use lifecycle::{IDLE_AFTER, Phase, ProcessState};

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
    pub health: Option<AgentHealth>,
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

pub struct AgentSupervisor {
    pub(super) launches: Arc<LaunchQueue>,
    pub(super) pty: Arc<Supervisor>,
    hook_state: PathBuf,
    sandbox_program: PathBuf,
    hook_cache: Mutex<HookCache>,
    sessions: Mutex<HashMap<u64, RunningAgent>>,
}

#[derive(Default)]
struct HookCache {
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
    cached_policy: history::CachedPolicy,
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
            cached_policy: Default::default(),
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
            launches: Arc::default(),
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
        let _slot = self
            .launches
            .enter(launch.config.is_some(), super::Origin::New)?;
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
        self.register_hook(&start);
        let terminal = check()
            .and_then(|()| self.open_agent(config))
            .inspect_err(|_| {
                self.unregister_hook(&start.hook_session);
            })?;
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
        self.register_hook(&start);
        self.sessions().insert(id, start.session(temporary));
        Ok((id, config.reserved(id)))
    }

    pub(super) fn awaiting_launch(&self, id: u64) -> bool {
        self.sessions()
            .get(&id)
            .is_some_and(|s| !s.was_stopped && s.error.is_none() && s.terminal.is_none())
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

    fn hooks(&self) -> MutexGuard<'_, HookCache> {
        self.hook_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn register_hook(&self, start: &Start<'_>) {
        let key = &start.hook_session;
        let mut cache = self.hooks();
        Arc::make_mut(&mut cache.profiles).insert(key.clone(), Arc::new(Profile::new(start)));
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
        HookReading {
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
            .map(|(id, session)| session.info(*id, &hooks))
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
        self.launches.cancel(id);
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
        self.launches.busy() || self.list().iter().any(AgentSessionInfo::is_busy)
    }

    pub fn is_active_in(&self, worktree: &Path, except: Option<u64>) -> bool {
        let sessions = self.sessions_in(worktree);
        let mut others = sessions.iter().filter(|session| Some(session.id) != except);
        others.any(AgentSessionInfo::is_active)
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

    pub(super) fn has_session(&self, id: u64) -> bool {
        self.sessions().contains_key(&id)
    }

    pub fn session(&self, id: u64) -> Option<AgentSessionInfo> {
        let hooks = self.read_hooks();
        self.sessions()
            .get_mut(&id)
            .map(|session| session.info(id, &hooks))
    }
}

struct HookReading {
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

    fn discard_files(&mut self) {
        self.mcp_file = None;
        self.temporary = None;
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
                Ok(None) => return ProcessState::Live(terminal.output_activity()),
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

    fn info(&mut self, id: u64, hooks: &HookReading) -> AgentSessionInfo {
        let process = self.process_state();
        let policy = self
            .cached_policy
            .resolve(&hooks.history, || hooks.profiles.get(&self.hook_session));
        let observed = process.observe(
            self.was_stopped,
            hooks
                .events
                .get(&self.hook_session)
                .and_then(Option::as_ref),
        );
        let ran_for = self.started.elapsed();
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
                self.discard_files();
            }
        }
        let update = observed.update;
        let hook = update.map(|update| &update.activity);
        let state = observed.phase.name();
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
            health: process.health(self.was_stopped, update, hook_time_ms, policy),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_hooks::HookEvent;

    #[test]
    fn mọi_adapter_báo_đúng_vòng_đời_tiến_độ_và_lỗi_thoát() {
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
            check_session(family);
        }
    }

    fn check_session(family: Family) {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let program = dir.join(family.name());
        fs::write(
            &program,
            "#!/bin/sh\nprintf %s \"$FLOW_AGENT_HOOK_SESSION\" > key\nread -r reply\nexit 17\n",
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        let mut agent = AgentDefinition::new("alias", &program, "local");
        agent.enabled = true;
        let path = dir.join("events");
        let pty = Arc::new(Supervisor::new(16384));
        let desk = AgentSupervisor::with_hook_state(pty.clone(), path.clone());
        let home = tempfile::tempdir().unwrap();
        for variable in ["HOME", "XDG_CONFIG_HOME"] {
            agent
                .environment
                .insert(variable.into(), home.path().display().to_string());
        }
        if crate::agent_launch::uses_model_server(&agent) {
            agent.model = Some("fixture-model".into());
        }
        let mut launch = Launch::of(&agent, Permission::Ask);
        launch.selection.check(&agent, None).unwrap();
        launch.connect_model(|| "127.0.0.1:1".parse()).unwrap();
        let id = desk
            .start_at(Start {
                definition: &agent,
                launch,
                place: Workplace {
                    repository: None,
                    folder: dir.into(),
                    run_in: dir.into(),
                    branch: "main".into(),
                },
                mcp_file: None,
                resumed: None,
                setup: None,
                hook_session: new_hook_session(&agent),
            })
            .unwrap_or_else(|e| panic!("{family:?}: {e}"));
        let read = || desk.session(id).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let key = loop {
            if let Ok(key) = fs::read_to_string(dir.join("key"))
                && !key.is_empty()
            {
                break key;
            }
            assert!(
                Instant::now() < deadline && read().is_active(),
                "{family:?}: {:?}",
                read()
            );
            thread::sleep(Duration::from_millis(10));
        };
        assert!(
            key.starts_with(&format!("{}:", family.name())),
            "{family:?}"
        );
        assert_eq!(read().family, Some(family));
        assert_eq!(read().source, "guess", "{family:?}");
        check_progress(family, dir, &key, HookStore::new(path), read);
        pty.terminal(id).unwrap().write_all(b"exit\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while read().is_active() {
            assert!(Instant::now() < deadline, "{family:?}");
            thread::sleep(Duration::from_millis(10));
        }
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

    fn check_progress(
        family: Family,
        dir: &Path,
        key: &str,
        store: HookStore,
        read: impl Fn() -> AgentSessionInfo,
    ) {
        use crate::agent_hooks::HookConfiguration;
        use std::fs;
        let config = HookConfiguration::new(dir.into(), "/fixture/desk".into());
        if let Some(relative) = family.adapter().hook_path {
            assert_eq!(
                config.set(family.name(), true).unwrap().status,
                "installed",
                "{family:?}"
            );
            let installed: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.join(relative)).unwrap()).unwrap();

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
                    &format!("'/fixture/desk' --flow-agent-hook {event}"),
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
}
