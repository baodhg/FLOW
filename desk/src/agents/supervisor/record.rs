use std::path::PathBuf;
use std::time::{Instant, SystemTime};

use flow_local::branch_trail::{SavedStart, StartPoint};
use flow_local::error::{Error, ErrorCode, Result};
use flow_terminal::Terminal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::history::Profile;
use super::lifecycle::OutputBurst;
use super::{ArchiveState, RunningAgent};
use crate::agent_launch::{Family, Selection};
use crate::agent_sandbox::TemporaryFolder;
use crate::agents::Resumed;
use crate::file_changes::AgentRun;
use crate::mcp_delivery::SessionFile;
use crate::worktree_command::WorktreeCommand;

const NAME: &str = "agent";
const MAX_START: usize = 2 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
pub(crate) struct AgentRecord {
    selection: Selection,
    name: String,
    provider: String,
    family: Option<Family>,
    branch: String,
    pub(crate) worktree: PathBuf,
    owned_by: Option<PathBuf>,
    started: SystemTime,
    pub(super) hook_session: String,
    pub(super) profile: Profile,
    config_folder: Option<PathBuf>,
    impact_root: Option<PathBuf>,
    is_recorded: bool,
    mcp_file: Option<PathBuf>,
    temporary: Option<PathBuf>,
    resumed: Option<Resumed>,
    pub(crate) setup: Option<u64>,
    start: Option<SavedStart>,
}

impl AgentRecord {
    pub(super) fn of(
        session: &RunningAgent,
        profile: Profile,
        is_recorded: bool,
        start: Option<&StartPoint>,
    ) -> Self {
        let start = start
            .map(SavedStart::from)
            .filter(|start| serde_json::to_vec(start).is_ok_and(|bytes| bytes.len() <= MAX_START));
        Self {
            selection: session.selection.clone(),
            name: session.name.clone(),
            provider: session.provider.clone(),
            family: session.family,
            branch: session.branch.clone(),
            worktree: session.worktree.clone(),
            owned_by: session.owned_by.clone(),
            started: session.started,
            hook_session: session.hook_session.clone(),
            profile,
            config_folder: session.config_folder.clone(),
            impact_root: session.impact_root.clone(),
            is_recorded,
            mcp_file: session.mcp_file.as_ref().map(|file| file.path().to_owned()),
            temporary: session
                .temporary
                .as_ref()
                .map(|folder| folder.path().to_owned()),
            resumed: session.resumed.clone(),
            setup: session
                .setup
                .as_ref()
                .map(|command| command.terminal().id()),
            start,
        }
    }

    pub(super) fn note(&self) -> Result<Value> {
        serde_json::to_value(self)
            .map(|record| json!({ NAME: record }))
            .map_err(|error| {
                Error::new(ErrorCode::Internal, "cannot describe the agent session")
                    .caused_by(error)
            })
    }

    pub(crate) fn from_note(note: &Value) -> Option<serde_json::Result<Self>> {
        note.get(NAME).map(Self::deserialize)
    }

    pub(crate) fn mcp_file(&self) -> Option<&PathBuf> {
        self.mcp_file.as_ref()
    }

    pub(crate) fn take_start(&mut self) -> Result<StartPoint> {
        self.start.take().map(StartPoint::from).ok_or_else(|| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "the start point of this session was not kept when FLOW closed",
            )
        })
    }

    pub(super) fn session(
        self,
        terminal: Terminal,
        setup: Option<WorktreeCommand>,
    ) -> RunningAgent {
        let run = AgentRun::resumed(terminal.id(), self.started, SystemTime::now());
        RunningAgent {
            hook_file: None,
            config_folder: self
                .config_folder
                .or_else(|| super::config_folder(self.family?, &Default::default())),
            selection_error: None,
            impact_root: self.impact_root,
            is_recorded: self.is_recorded,
            #[cfg(test)]
            simulated_output: None,
            selection: self.selection,
            terminal: Some(terminal),
            name: self.name,
            provider: self.provider,
            family: self.family,
            branch: self.branch,
            worktree: self.worktree,
            owned_by: self.owned_by,
            started: self.started,
            burst: OutputBurst::at_start(Instant::now()),
            ran_for: None,
            run: Some(run),
            was_stopped: false,
            exit_code: None,
            error: None,
            setup,
            archive: None,
            archive_state: ArchiveState::Pending,
            #[cfg(target_os = "macos")]
            resources: None,
            cached_policy: Default::default(),
            hook_session: self.hook_session,
            last_live_id: None,
            last_hook_read: 0,
            mcp_file: self.mcp_file.map(SessionFile::kept_at),
            temporary: self.temporary.map(TemporaryFolder::kept_at),
            resumed: self.resumed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = r#"{"agent":{"selection":{"model":"m","effort":null,"speed":"standard","permission":"ask","confirmed":false},"name":"alias","provider":"Example","family":"claude","branch":"main","worktree":"/repo","owned_by":null,"started":{"secs_since_epoch":1798500000,"nanos_since_epoch":0},"hook_session":"claude:7","profile":{"agent":"alias","provider":"Example","program":"/bin/sh","model":null,"effort":null,"speed":"standard"},"impact_root":null,"is_recorded":true,"mcp_file":"/data/session.json","temporary":null,"resumed":{"from":"past","title":"Past"},"setup":8,"start":{"worktree":"/repo","branch":"main","detached":false,"head":"abc","branches":[{"name":"main","head":"abc"}],"changed_files":0,"watch":[],"reflog_offset":12,"paths":{"Ok":[]},"captured_at":{"secs_since_epoch":1798500000,"nanos_since_epoch":0}}}}"#;

    #[test]
    fn hồ_sơ_do_bản_đầu_tiên_ghi_phải_đọc_được_mãi() {
        let note = serde_json::from_str(FIRST).unwrap();
        let mut record = AgentRecord::from_note(&note).unwrap().unwrap();
        assert_eq!(record.hook_session, "claude:7");
        assert_eq!(record.setup, Some(8));
        assert_eq!(record.take_start().unwrap().head, "abc");
        assert!(record.take_start().is_err());
        assert_eq!(record.note().unwrap()["agent"]["name"], "alias");
    }

    #[test]
    fn terminal_không_phải_agent_thì_không_có_hồ_sơ_còn_hồ_sơ_hỏng_thì_báo_lỗi() {
        assert!(AgentRecord::from_note(&json!({ "shell": {} })).is_none());
        assert!(
            AgentRecord::from_note(&json!({ "agent": {} }))
                .unwrap()
                .is_err()
        );
    }
}
