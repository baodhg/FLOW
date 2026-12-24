use std::path::Path;
use std::sync::mpsc;

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::exact_search::{ExactHit, ExactOptions, exact_search_page};
use flow_local::git;
use flow_local::git::DiffReport;
use flow_local::output::{Failure, Request, Success, Warning};
use flow_local::workspace::{self, Workspace};
use rfd::FileDialog;
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Runtime, State};

use crate::agents::{AgentInfo, AgentRuntime, AgentSessionInfo, allowed_roots, configured_agents};
use crate::folder::{OpenedFolder, Selection};
use crate::review::{self, WorktreeList};
use crate::terminals::Terminals;

const MAX_PAGE: u8 = 100;
const REPOSITORY_DEPTH: usize = 3;

type Answer<T> = std::result::Result<T, Box<Failure>>;

#[derive(Debug, Serialize)]
pub struct OpenedFile {
    pub path: String,
    pub lines: Vec<String>,
    pub redacted_lines: usize,
}

#[derive(Debug, Serialize)]
pub struct TerminalFolders {
    pub folders: Vec<TerminalFolder>,
    pub skipped: usize,
}

#[derive(Debug, Serialize)]
pub struct TerminalFolder {
    pub path: Option<String>,
    pub location: String,
    pub branch: Option<String>,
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
        let (sender, picked) = mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = sender.send(FileDialog::new().pick_folder());
        })
        .map_err(dialog_failed)?;
        let folder = picked.recv().map_err(dialog_failed)?;
        folder.map(|folder| selection.choose(&folder)).transpose()
    })
}

#[tauri::command(async)]
pub fn search(
    query: String,
    limit: u8,
    cursor: Option<String>,
    case: bool,
    word: bool,
    regex: bool,
    selection: State<'_, Selection>,
) -> Answer<Success<Vec<ExactHit>>> {
    answer("search", |request| {
        require(
            (1..=MAX_PAGE).contains(&limit),
            ErrorCode::InvalidArgument,
            || format!("limit must be between 1 and {MAX_PAGE}"),
        )?;
        let workspace = Workspace::scan_exact(&selection.root()?)?;
        let found = exact_search_page(
            &workspace.files,
            &query,
            ExactOptions {
                case_sensitive: case,
                whole_word: word,
                regex,
            },
            usize::from(limit),
            cursor.as_deref(),
        )?;
        let mut workspace = workspace;
        workspace.redacted_lines += found.redacted_lines;
        workspace.redacted_lines_exact = found.redacted_lines_exact;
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
pub fn read_file(path: String, selection: State<'_, Selection>) -> Answer<Success<OpenedFile>> {
    answer("read_file", |request| {
        let (file, redacted_lines) = workspace::read_file(&selection.root()?, &path)?;
        Ok(Success {
            data: OpenedFile {
                path: file.path,
                lines: file.lines,
                redacted_lines,
            },
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn list_worktrees(selection: State<'_, Selection>) -> Answer<Success<WorktreeList>> {
    answer("list_worktrees", |request| {
        Ok(Success {
            data: review::list_worktrees(&selection.root()?)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn read_diff(worktree: String, selection: State<'_, Selection>) -> Answer<Success<DiffReport>> {
    answer("read_diff", |request| {
        Ok(Success {
            data: git::diff_inside(&selection.root()?, &worktree)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn terminal_folders(selection: State<'_, Selection>) -> Answer<Success<TerminalFolders>> {
    answer("terminal_folders", |request| {
        let root = selection.root()?;
        let listing = git::list_repositories(&root, REPOSITORY_DEPTH)?;
        let mut folders = listing
            .repos
            .into_iter()
            .flat_map(|repo| repo.worktrees)
            .map(|worktree| TerminalFolder {
                path: path_inside(&root, &worktree.path),
                location: worktree.path,
                branch: worktree.branch,
            })
            .collect::<Vec<_>>();
        if !folders
            .iter()
            .any(|folder| folder.path.as_deref() == Some(""))
        {
            folders.push(TerminalFolder {
                path: Some(String::new()),
                location: root.display().to_string(),
                branch: None,
            });
        }
        folders
            .sort_by(|a, b| (a.path.is_none(), &a.location).cmp(&(b.path.is_none(), &b.location)));
        Ok(Success {
            data: TerminalFolders {
                folders,
                skipped: listing.skipped,
            },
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
    terminals: State<'_, Terminals>,
) -> Answer<u64> {
    answer("open_terminal", |_| {
        let folder = workspace::locate_folder(&selection.root()?, &path)?;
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

fn path_inside(root: &Path, location: &str) -> Option<String> {
    let path = Path::new(location).strip_prefix(root).ok()?.to_str()?;
    workspace::locate_folder(root, path).ok()?;
    Some(path.to_owned())
}

#[derive(Debug, Serialize)]
pub struct AgentSessionView {
    #[serde(flatten)]
    pub session: AgentSessionInfo,
    pub changed_files: usize,
    pub added_lines: usize,
    pub removed_lines: usize,
}

#[tauri::command]
pub fn list_configured_agents(agents: State<'_, AgentRuntime>) -> Answer<Vec<AgentInfo>> {
    answer("list_configured_agents", |_| {
        Ok(configured_agents(&agents.registry.settings()?))
    })
}

#[tauri::command]
pub fn set_agent_enabled(
    name: String,
    enabled: bool,
    agents: State<'_, AgentRuntime>,
) -> Answer<Vec<AgentInfo>> {
    answer("set_agent_enabled", |_| {
        let settings = agents.registry.set_agent_enabled(&name, enabled)?;
        Ok(configured_agents(&settings))
    })
}

#[tauri::command]
pub fn allowed_worktree_roots(
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Vec<String>> {
    answer("allowed_worktree_roots", |_| {
        let opened = selection
            .current()
            .map(|folder| std::path::PathBuf::from(folder.path));
        Ok(
            allowed_roots(opened.as_deref(), &agents.registry.settings()?)?
                .into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
        )
    })
}

#[tauri::command(async)]
pub fn choose_worktree_directory<R: Runtime>(
    app: AppHandle<R>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Vec<String>> {
    answer("choose_worktree_directory", |_| {
        let (sender, picked) = mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = sender.send(FileDialog::new().pick_folder());
        })
        .map_err(dialog_failed)?;
        let folder = picked.recv().map_err(dialog_failed)?;
        let Some(folder) = folder else {
            return Ok(Vec::new());
        };
        let settings = agents.registry.set_worktree_directory(&folder)?;
        Ok(allowed_roots(None, &settings)?
            .into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect())
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_agent_session(
    agent: String,
    name: String,
    base_branch: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<AgentSessionInfo> {
    answer("create_agent_session", |_| {
        agents.create_and_start(&selection.root()?, &agent, &name, &base_branch)
    })
}

#[tauri::command]
pub fn list_agent_sessions(agents: State<'_, AgentRuntime>) -> Answer<Vec<AgentSessionView>> {
    answer("list_agent_sessions", |_| {
        let sessions = agents.supervisor.list();
        sessions
            .into_iter()
            .map(|session| {
                let listing =
                    flow_local::git::list_repositories(std::path::Path::new(&session.worktree), 0)?;
                let repository = listing.repos.first().ok_or_else(|| {
                    Error::new(
                        ErrorCode::WorkspaceUnreadable,
                        "cannot inspect agent worktree status",
                    )
                })?;
                require(repository.readable, ErrorCode::WorkspaceUnreadable, || {
                    repository
                        .reason
                        .clone()
                        .unwrap_or_else(|| "cannot inspect agent worktree status".to_owned())
                })?;
                let worktree = repository
                    .worktrees
                    .iter()
                    .find(|worktree| worktree.path == session.worktree)
                    .ok_or_else(|| {
                        Error::new(
                            ErrorCode::WorkspaceUnreadable,
                            "agent worktree is missing from git status",
                        )
                    })?;
                let changed_files = worktree.changed + worktree.untracked;
                let diff = git::diff(std::path::Path::new(&session.worktree))?;
                let added_lines = diff
                    .files
                    .iter()
                    .flat_map(|file| &file.hunks)
                    .flat_map(|hunk| &hunk.lines)
                    .filter(|line| line.kind == "+")
                    .count();
                let removed_lines = diff
                    .files
                    .iter()
                    .flat_map(|file| &file.hunks)
                    .flat_map(|hunk| &hunk.lines)
                    .filter(|line| line.kind == "-")
                    .count();
                Ok(AgentSessionView {
                    session,
                    changed_files,
                    added_lines,
                    removed_lines,
                })
            })
            .collect()
    })
}

#[tauri::command]
pub fn stop_agent_session(id: u64, agents: State<'_, AgentRuntime>) -> Answer<()> {
    answer("stop_agent_session", |_| agents.supervisor.stop(id))
}

#[tauri::command]
pub fn remove_agent_worktree(
    id: u64,
    confirmed: bool,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<()> {
    answer("remove_agent_worktree", |_| {
        agents.remove_worktree(&selection.root()?, id, confirmed)
    })
}

fn answer<T>(command: &str, run: impl FnOnce(&Request) -> Result<T>) -> Answer<T> {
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
