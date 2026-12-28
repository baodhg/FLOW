use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use flow_local::error::{Error, ErrorCode, Result};
use flow_local::git;
use flow_local::git_write::{self, Changes, Discarded, Pick, Writer};
use flow_local::output::Success;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::agents::AgentRuntime;
use crate::commands::{Answer, answer};
use crate::folder::Selection;
use crate::places::Place;

const MAX_DISCARDS: usize = 20;

#[derive(Default)]
pub struct Discards {
    last: AtomicU64,
    kept: Mutex<VecDeque<Kept>>,
}

struct Kept {
    id: u64,
    folder: PathBuf,
    files: Vec<Discarded>,
}

impl Discards {
    fn keep(&self, folder: PathBuf, files: Vec<Discarded>) -> u64 {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() == MAX_DISCARDS {
            kept.pop_front();
        }
        kept.push_back(Kept { id, folder, files });
        id
    }

    fn undo(&self, id: u64, writer: &Writer<'_>, folder: &PathBuf) -> Result<()> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept
            .iter()
            .position(|item| item.id == id && item.folder == *folder)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    "this discard can no longer be undone",
                )
            })?;
        writer.restore(&kept[at].files)?;
        kept.remove(at);
        Ok(())
    }
}

fn folder_of(selection: &Selection, agents: &AgentRuntime, worktree: &str) -> Result<PathBuf> {
    let place = Place::find(selection, &agents.registry, worktree)?;
    git::worktree_inside(&place.root, &place.path)
}

async fn write<R: Runtime, T: Send + 'static>(
    command: &'static str,
    app: AppHandle<R>,
    worktree: String,
    run: impl FnOnce(&Writer<'_>, &PathBuf, &Discards) -> Result<T> + Send + 'static,
) -> Answer<T> {
    let done = tauri::async_runtime::spawn_blocking(move || {
        let agents = app.state::<AgentRuntime>();
        let folder = folder_of(&app.state::<Selection>(), &agents, &worktree)?;
        let path = agents.registry.path.login().map(|path| ("PATH", path));
        let environment = path.into_iter().collect::<Vec<_>>();
        let writer = Writer::open(&folder, &environment)?;
        let result = run(&writer, &folder, &app.state::<Discards>());
        agents.branches.refresh_for_review(&folder);
        result
    })
    .await;
    answer(command, |_| {
        done.map_err(|error| {
            Error::new(ErrorCode::Internal, "the git command stopped early").caused_by(error)
        })?
    })
}

#[tauri::command(async)]
pub fn read_changes(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<Changes>> {
    answer("read_changes", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        Ok(Success {
            data: git_write::changes(&folder)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command]
pub async fn stage_changes<R: Runtime>(
    worktree: String,
    picks: Vec<Pick>,
    app: AppHandle<R>,
) -> Answer<()> {
    write("stage_changes", app, worktree, move |writer, _, _| {
        writer.stage(&picks)
    })
    .await
}

#[tauri::command]
pub async fn unstage_changes<R: Runtime>(
    worktree: String,
    picks: Vec<Pick>,
    app: AppHandle<R>,
) -> Answer<()> {
    write("unstage_changes", app, worktree, move |writer, _, _| {
        writer.unstage(&picks)
    })
    .await
}

#[tauri::command]
pub async fn discard_changes<R: Runtime>(
    worktree: String,
    picks: Vec<Pick>,
    app: AppHandle<R>,
) -> Answer<u64> {
    write(
        "discard_changes",
        app,
        worktree,
        move |writer, folder, discards| {
            let files = writer.discard(&picks)?;
            Ok(discards.keep(folder.clone(), files))
        },
    )
    .await
}

#[tauri::command]
pub async fn undo_discard<R: Runtime>(worktree: String, id: u64, app: AppHandle<R>) -> Answer<()> {
    write(
        "undo_discard",
        app,
        worktree,
        move |writer, folder, discards| discards.undo(id, writer, folder),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn commit_changes<R: Runtime>(
    worktree: String,
    message: String,
    branch: Option<String>,
    staged_revision: String,
    app: AppHandle<R>,
) -> Answer<String> {
    write("commit_changes", app, worktree, move |writer, _, _| {
        writer.commit(&message, branch.as_deref(), &staged_revision)
    })
    .await
}
