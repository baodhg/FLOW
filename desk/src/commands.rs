use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use flow_local::branch_trail::{self, DiffMode, LabeledDiff};
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::exact_search::{ExactHit, ExactOptions, exact_search_page};
use flow_local::git;
use flow_local::output::{Failure, Request, Success, Warning};
use flow_local::workspace::{self, FileList, FolderListing, Workspace};
use rfd::FileDialog;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Runtime, State};

use crate::agent_launch::AgentChange;
use crate::agents::{AgentList, AgentPlace, AgentRequest, AgentRuntime, AgentSessionInfo};
use crate::branches::BranchStatus;
use crate::folder::{OpenedFolder, Selection};
use crate::places::{Place, worktree_folder};
use crate::review::{self, WorktreeList};
use crate::settings::SettingsFile;
use crate::terminals::Terminals;
use crate::window::Confirmation;

const MAX_PAGE: u8 = 100;

pub(crate) type Answer<T> = std::result::Result<T, Box<Failure>>;

#[derive(Debug, Serialize)]
pub struct OpenedFile {
    pub path: String,
    pub lines: Vec<String>,
    pub redacted_lines: usize,
}

#[derive(Debug, Deserialize)]
pub struct SearchOptions {
    pub case: bool,
    pub word: bool,
    pub regex: bool,
    pub scope: Option<Vec<String>>,
}

#[tauri::command]
pub fn current_folder(selection: State<'_, Selection>) -> Option<OpenedFolder> {
    selection.current()
}

#[tauri::command(async)]
pub fn choose_folder<R: Runtime>(
    app: AppHandle<R>,
    selection: State<'_, Selection>,
) -> Answer<Option<OpenedFolder>> {
    answer("choose_folder", |_| {
        let folder = pick_folder(&app)?;
        folder.map(|folder| selection.choose(&folder)).transpose()
    })
}

#[tauri::command(async)]
pub fn search(
    query: String,
    limit: u8,
    cursor: Option<String>,
    options: SearchOptions,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<Vec<ExactHit>>> {
    answer("search", |request| {
        require(
            (1..=MAX_PAGE).contains(&limit),
            ErrorCode::InvalidArgument,
            || format!("limit must be between 1 and {MAX_PAGE}"),
        )?;
        let (workspace, owners) = match &options.scope {
            Some(scope) => scan_scope(&selection, &agents, scope)?,
            None => (Workspace::scan(&selection.root()?)?, HashMap::new()),
        };
        let mut found = exact_search_page(
            &workspace.files,
            &query,
            ExactOptions {
                case_sensitive: options.case,
                whole_word: options.word,
                regex: options.regex,
            },
            usize::from(limit),
            cursor.as_deref(),
        )?;
        for hit in &mut found.hits {
            if let Some(owner) = owners.get(&hit.path) {
                hit.repository.clone_from(owner);
            }
        }
        let mut warnings = Warning::from_scan(&workspace);
        if found.capped > 0 {
            warnings.push(Warning::results_capped(found.capped));
        }
        Ok(Success {
            data: found.hits,
            meta: request.meta(Some((&workspace).into()), found.page),
            warnings,
        })
    })
}

#[tauri::command(async)]
pub fn read_file(
    path: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<OpenedFile>> {
    answer("read_file", |request| {
        let place = Place::find(&selection, &agents.registry, &path)?;
        let (file, redacted_lines) = workspace::read_file(&place.root, &place.path)?;
        Ok(Success {
            data: OpenedFile {
                path: place.name(&file.path),
                lines: file.lines,
                redacted_lines,
            },
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn list_folder(
    path: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<FolderListing>> {
    answer("list_folder", |request| {
        let place = Place::find(&selection, &agents.registry, &path)?;
        Ok(Success {
            data: workspace::list_folder(&place.root, &place.path)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn list_files(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<FileList>> {
    answer("list_files", |request| {
        let place = Place::find(&selection, &agents.registry, &worktree)?;
        Ok(Success {
            data: workspace::list_files(&place.root, &place.path)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn read_interface(settings: State<'_, SettingsFile>) -> Answer<Map<String, Value>> {
    answer("read_interface", |_| settings.interface())
}

#[tauri::command(async)]
pub fn save_interface(name: String, value: Value, settings: State<'_, SettingsFile>) -> Answer<()> {
    answer("save_interface", |_| settings.set_interface(&name, value))
}

#[tauri::command(async)]
pub fn list_worktrees(
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<WorktreeList>> {
    answer("list_worktrees", |request| {
        Ok(Success {
            data: review::list_worktrees(
                &selection.root()?,
                worktree_folder(&agents.registry)?.as_deref(),
            )?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn read_diff(
    worktree: String,
    mode: DiffMode,
    branch: Option<String>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<LabeledDiff>> {
    answer("read_diff", |request| {
        let place = Place::find(&selection, &agents.registry, &worktree)?;
        let folder = git::worktree_inside(&place.root, &place.path)?;
        let data = match (mode, branch.as_deref()) {
            (DiffMode::SinceStart, None) => {
                branch_trail::diff_since_start(&*agents.branches.start_of(&folder)?)?
            }
            (DiffMode::SinceStart, Some(branch)) => {
                branch_trail::diff_branch_since_start(&*agents.branches.start_of(&folder)?, branch)?
            }
            (DiffMode::AgainstBase, None) => branch_trail::diff_against_base(&folder, None)?,
            (DiffMode::AgainstBase, Some(branch)) => {
                branch_trail::diff_branch_against_base(&folder, branch, None)?
            }
            (DiffMode::Uncommitted, None) => branch_trail::diff_uncommitted(&folder)?,
            (DiffMode::Uncommitted, Some(_)) => {
                return Err(Error::new(
                    ErrorCode::InvalidArgument,
                    "uncommitted changes belong to a worktree, not to a branch",
                ));
            }
        };
        Ok(Success {
            data,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn open_terminal(
    path: String,
    rows: u16,
    columns: u16,
    output: Channel<InvokeResponseBody>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    terminals: State<'_, Terminals>,
) -> Answer<u64> {
    answer("open_terminal", |_| {
        let folder = Place::find(&selection, &agents.registry, &path)?.folder()?;
        terminals.open(folder, rows, columns, output)
    })
}

#[tauri::command(async)]
pub fn write_terminal(id: u64, input: String, terminals: State<'_, Terminals>) -> Answer<()> {
    answer("write_terminal", |_| terminals.write(id, &input))
}

#[tauri::command(async)]
pub fn resize_terminal(
    id: u64,
    rows: u16,
    columns: u16,
    terminals: State<'_, Terminals>,
) -> Answer<()> {
    answer("resize_terminal", |_| terminals.resize(id, rows, columns))
}

#[tauri::command]
pub fn acknowledge_terminal(id: u64, bytes: usize, terminals: State<'_, Terminals>) {
    terminals.acknowledge(id, bytes);
}

#[tauri::command(async)]
pub fn close_terminal(id: u64, terminals: State<'_, Terminals>) -> Answer<()> {
    answer("close_terminal", |_| terminals.close(id))
}

fn scan_scope(
    selection: &Selection,
    agents: &AgentRuntime,
    scope: &[String],
) -> Result<(Workspace, HashMap<String, String>)> {
    let mut found = Workspace::default();
    let mut owners = HashMap::new();
    for owner in scope {
        let place = Place::find(selection, &agents.registry, owner)?;
        let mut part = Workspace::scan_repository(&place.folder()?)?;
        for file in &mut part.files {
            let inside = Path::new(&place.path).join(&file.path);
            let inside = inside.strip_prefix(".").unwrap_or(&inside);
            file.path = place.name(&inside.to_string_lossy());
            owners.insert(file.path.clone(), owner.clone());
        }
        found.join(part);
    }
    Ok((found, owners))
}

#[tauri::command(async)]
pub fn list_configured_agents(agents: State<'_, AgentRuntime>) -> Answer<AgentList> {
    answer("list_configured_agents", |_| agents.registry.list())
}

#[tauri::command(async)]
pub fn set_agent_enabled(
    name: String,
    enabled: bool,
    agents: State<'_, AgentRuntime>,
) -> Answer<AgentList> {
    answer("set_agent_enabled", |_| {
        agents.registry.set_agent_enabled(&name, enabled)?;
        agents.registry.list()
    })
}

#[tauri::command(async)]
pub fn save_agent_launch<R: Runtime>(
    change: AgentChange,
    app: AppHandle<R>,
    agents: State<'_, AgentRuntime>,
    confirmation: State<'_, Confirmation<R>>,
) -> Answer<AgentList> {
    answer("save_agent_launch", |_| {
        let _turn = confirmation.turn()?;
        agents
            .registry
            .save_launch(&change, |review| confirmation.ask(&app, review))?;
        agents.registry.list()
    })
}

#[tauri::command]
pub fn worktree_directory(agents: State<'_, AgentRuntime>) -> Answer<Option<PathBuf>> {
    answer("worktree_directory", |_| {
        Ok(agents.registry.settings()?.worktree_directory)
    })
}

#[tauri::command(async)]
pub fn choose_worktree_directory<R: Runtime>(
    app: AppHandle<R>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Option<PathBuf>> {
    answer("choose_worktree_directory", |_| {
        if let Some(folder) = pick_folder(&app)? {
            agents.registry.set_worktree_directory(&folder)?;
        }
        Ok(agents.registry.settings()?.worktree_directory)
    })
}

#[tauri::command(async)]
pub fn create_agent_session(
    worktree: String,
    agent: String,
    place: AgentPlace,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<AgentSessionInfo> {
    answer("create_agent_session", |_| {
        let from = Place::find(&selection, &agents.registry, &worktree)?.folder()?;
        agents.create_and_start(&AgentRequest {
            agent: &agent,
            from: &from,
            place: &place,
        })
    })
}

#[tauri::command(async)]
pub fn list_agent_sessions(agents: State<'_, AgentRuntime>) -> Answer<Vec<AgentSessionInfo>> {
    answer("list_agent_sessions", |_| Ok(agents.supervisor.list()))
}

#[tauri::command(async)]
pub fn watch_branches(output: Channel<Vec<BranchStatus>>, agents: State<'_, AgentRuntime>) {
    agents.branches.show(output);
}

#[tauri::command(async)]
pub fn attach_agent(
    id: u64,
    output: Channel<InvokeResponseBody>,
    agents: State<'_, AgentRuntime>,
    terminals: State<'_, Terminals>,
) -> Answer<()> {
    answer("attach_agent", |_| {
        require(
            agents.supervisor.session(id).is_some(),
            ErrorCode::InvalidArgument,
            || format!("agent session {id} does not exist"),
        )?;
        terminals.attach(id, output)
    })
}

#[tauri::command(async)]
pub fn stop_agent_session(id: u64, agents: State<'_, AgentRuntime>) -> Answer<()> {
    answer("stop_agent_session", |_| agents.supervisor.stop(id))
}

#[tauri::command(async)]
pub fn remove_agent_worktree(
    id: u64,
    confirmed: bool,
    agents: State<'_, AgentRuntime>,
) -> Answer<()> {
    answer("remove_agent_worktree", |_| {
        agents.remove_worktree(id, confirmed)
    })
}

#[tauri::command(async)]
pub fn forget_agent_session(id: u64, agents: State<'_, AgentRuntime>) -> Answer<()> {
    answer("forget_agent_session", |_| agents.forget(id))
}

fn pick_folder<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>> {
    let (sender, picked) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = sender.send(FileDialog::new().pick_folder());
    })
    .map_err(dialog_failed)?;
    picked.recv().map_err(dialog_failed)
}

pub(crate) fn answer<T>(command: &str, run: impl FnOnce(&Request) -> Result<T>) -> Answer<T> {
    let request = Request::start(command);
    run(&request).map_err(|error| {
        Box::new(Failure {
            error: (&error).into(),
            meta: request.meta(None, None),
        })
    })
}

fn dialog_failed(error: impl std::error::Error + Send + Sync + 'static) -> Error {
    Error::new(ErrorCode::Internal, "cannot show the folder dialog").caused_by(error)
}
