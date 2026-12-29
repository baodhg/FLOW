use std::path::PathBuf;

use flow_local::WorktreeBinding;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::git::{WorktreeMembership, worktree_membership};
use flow_local::handoff::Handoff;
use flow_local::handoff_store::HandoffStore;
use serde::Serialize;
use tauri::State;

use crate::agent_runtime::AgentRuntime;
use crate::answer::{Answer, answer};
use crate::folder::Selection;
use crate::places::{Place, allowed_folders};

pub struct Home(pub PathBuf);

#[derive(Serialize)]
pub struct HandoffRead {
    pub document: Handoff,
    pub target: Option<PathBuf>,
}

struct Scope {
    store: HandoffStore,
    membership: WorktreeMembership,
    binding: WorktreeBinding,
}

impl Scope {
    fn open(
        selection: &Selection,
        agents: &AgentRuntime,
        worktree: &str,
        home: &Home,
    ) -> Result<Self> {
        let place = Place::find(selection, &agents.registry, worktree)?;
        let membership = worktree_membership(&place.root, &place.path)?;
        let root = membership.main_tree();
        require(
            root.starts_with(selection.root()?) && root.join(".git").is_dir(),
            ErrorCode::InvalidArgument,
            || "open the main Git repository to read handoffs".to_owned(),
        )?;
        let binding = WorktreeBinding::bind(root, &membership.path).map_err(|error| {
            Error::new(ErrorCode::InvalidArgument, "invalid Git worktree link").caused_by(error)
        })?;
        let store = HandoffStore::open(root, &home.0).map_err(|error| {
            Error::new(ErrorCode::WorkspaceUnreadable, "cannot open handoff store").caused_by(error)
        })?;
        Ok(Self {
            store,
            membership,
            binding,
        })
    }

    fn verify(&self, selection: &Selection, agents: &AgentRuntime) -> Result<Vec<PathBuf>> {
        let allowed = allowed_folders(selection, &agents.registry)?;
        require(
            self.store.root().starts_with(selection.root()?)
                && allowed
                    .iter()
                    .any(|folder| self.binding.path.starts_with(folder)),
            ErrorCode::InvalidArgument,
            || "handoff worktree is no longer in scope".to_owned(),
        )?;
        self.binding.verify(self.store.root()).map_err(|error| {
            Error::new(
                ErrorCode::InvalidArgument,
                "Git worktree changed while reading handoffs",
            )
            .caused_by(error)
        })?;
        Ok(allowed)
    }

    fn target(&self, branch: &str, allowed: &[PathBuf]) -> Option<PathBuf> {
        let path = self.membership.unique_tree(branch)?;
        if !allowed.iter().any(|folder| path.starts_with(folder)) {
            return None;
        }
        WorktreeBinding::bind(self.store.root(), path).ok()?;
        Some(path.to_owned())
    }
}

#[tauri::command(async)]
pub fn list_handoffs(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    home: State<'_, Home>,
) -> Answer<Vec<(String, String)>> {
    answer("list_handoffs", |_| {
        let scope = Scope::open(&selection, &agents, &worktree, &home)?;
        let tasks = scope.store.list().map_err(|error| {
            Error::new(ErrorCode::WorkspaceUnreadable, "cannot list handoffs").caused_by(error)
        })?;
        scope.verify(&selection, &agents)?;
        Ok(tasks)
    })
}

#[tauri::command(async)]
pub fn read_handoff(
    worktree: String,
    task: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    home: State<'_, Home>,
) -> Answer<HandoffRead> {
    answer("read_handoff", |_| {
        let scope = Scope::open(&selection, &agents, &worktree, &home)?;
        let document = scope
            .store
            .load(&task)
            .map_err(|error| {
                Error::new(ErrorCode::WorkspaceUnreadable, "cannot read handoff").caused_by(error)
            })?
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    "handoff not found in this repository",
                )
            })?;
        let allowed = scope.verify(&selection, &agents)?;
        let target = scope.target(document.branch(), &allowed);
        Ok(HandoffRead { document, target })
    })
}
