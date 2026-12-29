use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::agent_launch::{AgentDefinition, Family, Launch};
use crate::mcp_delivery::SessionFile;
use crate::worktree_command::WorktreeCommand;

mod catalog;
mod circuit;
mod launch_queue;
mod registry;
mod supervisor;

pub(crate) use launch_queue::{Origin, Pending, Resource, Slot};

pub use launch_queue::Resource as StartupResource;
pub use launch_queue::metrics::{SchedulerMetrics, StartupMetrics};
pub use registry::{AgentInfo, AgentList, AgentRegistry, configured_agents};
#[cfg(target_os = "macos")]
pub(crate) use supervisor::ResourceSampler;
pub use supervisor::{
    AgentHealth, AgentLaunchFailure, AgentSessionInfo, AgentSupervisor, HealthStatus,
    RecoveryAction, RecoveryAdvice,
};
#[cfg(target_os = "macos")]
pub use supervisor::{AgentResources, RuntimeActivity, RuntimeDiagnosis};

pub(crate) const OUTPUT_LIMIT: usize = 16 * 1024;
static NEXT_HOOK_SESSION: AtomicU64 = AtomicU64::new(1);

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
    let number = NEXT_HOOK_SESSION.fetch_add(1, Ordering::Relaxed);
    format!("{family}:{}-{number}", std::process::id())
}

#[derive(Clone)]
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
