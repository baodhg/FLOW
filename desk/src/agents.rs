use std::path::PathBuf;

use flow_terminal::reserve_id;
use serde::{Deserialize, Serialize};

use crate::agent_launch::{AgentDefinition, Family, Launch};
use crate::mcp_delivery::SessionFile;
use crate::worktree_command::WorktreeCommand;

mod catalog;
mod circuit;
mod launch_queue;
mod registry;
mod supervisor;

pub(crate) use launch_queue::{Origin, Pending, Resource, Slot};
pub(crate) use supervisor::AgentRecord;

pub use launch_queue::Resource as StartupResource;
pub use launch_queue::metrics::{SchedulerMetrics, StartupMetrics};
pub use registry::{AgentInfo, AgentList, AgentRegistry, configured_agents};
pub use supervisor::{
    AgentHealth, AgentLaunchFailure, AgentSessionInfo, AgentSupervisor, HealthStatus,
    RecoveryAction, RecoveryAdvice,
};
#[cfg(target_os = "macos")]
pub use supervisor::{AgentResources, RuntimeActivity, RuntimeDiagnosis};
#[cfg(target_os = "macos")]
pub(crate) use supervisor::{ModelSync, ResourceSampler};

pub(crate) const OUTPUT_LIMIT: usize = 16 * 1024;

pub(crate) struct Start<'a> {
    pub(crate) definition: &'a AgentDefinition,
    pub(crate) launch: Launch,
    pub(crate) place: Workplace,
    pub(crate) mcp_file: Option<SessionFile>,
    pub(crate) resumed: Option<Resumed>,
    pub(crate) setup: Option<WorktreeCommand>,
    pub(crate) hook_session: String,
}

pub(crate) fn new_hook_session(definition: &AgentDefinition) -> String {
    let family = Family::of(definition).map_or("unknown", Family::name);
    format!("{family}:{}", reserve_id())
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Resumed {
    pub(crate) from: String,
    pub(crate) title: String,
}

#[derive(Clone)]
pub(crate) struct Workplace {
    pub(crate) repository: Option<PathBuf>,
    pub(crate) folder: PathBuf,
    pub(crate) run_in: PathBuf,
    pub(crate) branch: String,
}
