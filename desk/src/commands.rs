use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use flow_local::agent_usage::{AgentUsage, UsageReport};
use flow_local::branch_trail::{self, DiffMode, LabeledDiff};
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::exact_search::{ExactHit, ExactMatcher, ExactOptions, exact_search_page};
use flow_local::git;
use flow_local::output::{Failure, Request, Success, Warning};
use flow_local::past_sessions::{PastSessionList, PastSessionPage, PastSessions};
use flow_local::runtime::ServerState;
use flow_local::workspace::{self, FileList, FolderListing, Workspace};
use rfd::FileDialog;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, Runtime, State};

use crate::agent_launch::{AgentChange, Family};
use crate::agent_runtime::{AgentPlace, AgentRequest, AgentRuntime};
use crate::agents::{AgentLaunchFailure, AgentList, AgentSessionInfo};
use crate::answer::{Answer, answer};
use crate::ask::{AskEvent, AskRequest, AskSessions, HarnessStatus};
use crate::branches::BranchStatus;
use crate::closed_paths::ClosedPaths;
use crate::folder::{OpenedFolder, Selection};
use crate::folder_changes::{self, FolderChanges};
use crate::inbox::{InboxSettings, InboxState};
use crate::mcp_paste::McpPaste;
use crate::mcp_servers::{McpAccess, McpChange, McpList, McpMove, McpScene, McpServers};
use crate::places::{Place, allowed_folders, worktree_folder};
use crate::review::{self, WorktreeList};
use crate::settings::SettingsFile;
use crate::terminals::{RunningShell, ShellTab, Terminals};
use crate::updates::{UpdateStatus, Updates};
use crate::window::Confirmation;
use crate::worktree_setup::{self, ResolvedWorktreeSetup, SetupCommands, WorktreeSetup};

const MAX_PAGE: u8 = 100;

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

#[derive(Debug, Deserialize)]
pub struct SearchRequest {
    pub query_id: String,
    pub query: String,
    pub limit: u8,
    pub cursor: Option<String>,
    pub options: SearchOptions,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SearchEvent {
    Batch { hits: Vec<ExactHit> },
    Complete { answer: Box<Success<Vec<ExactHit>>> },
    Cancelled,
}

#[derive(Default)]
pub struct SearchSessions {
    active: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl SearchSessions {
    fn begin(&self, id: &str) -> Arc<AtomicBool> {
        let mut active = self
            .active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for cancelled in active.values() {
            cancelled.store(true, Ordering::Relaxed);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        active.insert(id.to_owned(), Arc::clone(&cancelled));
        cancelled
    }

    fn cancel(&self, id: &str) {
        if let Some(cancelled) = self
            .active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
        {
            cancelled.store(true, Ordering::Relaxed);
        }
    }

    fn finish(&self, id: &str) {
        self.active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(id);
    }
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
pub fn search_stream(
    request: SearchRequest,
    output: Channel<SearchEvent>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    sessions: State<'_, SearchSessions>,
) -> Answer<()> {
    search_stream_with(request, output, &selection, &agents, &sessions)
}

fn search_stream_with(
    request: SearchRequest,
    output: Channel<SearchEvent>,
    selection: &Selection,
    agents: &AgentRuntime,
    sessions: &SearchSessions,
) -> Answer<()> {
    let SearchRequest {
        query_id,
        query,
        limit,
        cursor,
        options,
    } = request;
    let cancelled = sessions.begin(&query_id);
    let result = answer("search_stream", |request| {
        require(
            (1..=MAX_PAGE).contains(&limit),
            ErrorCode::InvalidArgument,
            || format!("limit must be between 1 and {MAX_PAGE}"),
        )?;
        let matcher = ExactMatcher::new(&query, exact_options(&options))?;
        let emitted = Mutex::new(0usize);
        let (workspace, owners) = scan_search_workspace(
            selection,
            agents,
            options.scope.as_deref(),
            || cancelled.load(Ordering::Relaxed),
            |file, path, owner| {
                if cursor.is_none()
                    && let Ok(mut matches) = matcher.search_file(file, usize::from(limit))
                {
                    for hit in &mut matches.hits {
                        hit.path = path.to_owned();
                        hit.repository = owner.to_owned();
                    }
                    emit_search_hits(
                        matches.hits,
                        usize::from(limit),
                        &emitted,
                        &output,
                        &cancelled,
                    );
                }
            },
        )?;
        if cancelled.load(Ordering::Relaxed) {
            return Ok(Success {
                data: Vec::new(),
                meta: request.meta(Some((&workspace).into()), None),
                warnings: Warning::from_scan(&workspace),
            });
        }
        search_response(
            request,
            &workspace,
            &owners,
            &query,
            &options,
            limit,
            cursor.as_deref(),
        )
    });
    sessions.finish(&query_id);
    match result {
        Ok(_) if cancelled.load(Ordering::Relaxed) => {
            output.send(SearchEvent::Cancelled).map_err(|error| {
                failed_answer(Error::new(
                    ErrorCode::Internal,
                    format!("cannot send search cancellation: {error}"),
                ))
            })?;
            Ok(())
        }
        Ok(answer) => output
            .send(SearchEvent::Complete {
                answer: Box::new(answer),
            })
            .map_err(|error| {
                failed_answer(Error::new(
                    ErrorCode::Internal,
                    format!("cannot send search results: {error}"),
                ))
            }),
        Err(error) => Err(error),
    }
}

fn failed_answer(error: Error) -> Box<Failure> {
    let request = Request::start("search_stream");
    Box::new(Failure {
        error: (&error).into(),
        meta: request.meta(None, None),
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn cancel_search(query_id: String, sessions: State<'_, SearchSessions>) {
    sessions.cancel(&query_id);
}

#[tauri::command(async)]
pub fn ask_stream(
    root: PathBuf,
    request: AskRequest,
    output: Channel<AskEvent>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    sessions: State<'_, AskSessions>,
) -> Answer<()> {
    answer("ask", |meta| {
        let selected = selection.root()?;
        require(selected == root, ErrorCode::WorkspaceUnreadable, || {
            "the open folder changed before the question started".to_owned()
        })?;
        let folder = Place::from_root(selected, &agents.registry, &request.worktree)?.folder()?;
        sessions.run(&request, &folder, &agents.registry.path, meta, &output)
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn cancel_ask(query_id: String, sessions: State<'_, AskSessions>) {
    sessions.cancel(&query_id);
}

#[tauri::command(async)]
pub fn model_state(server: &str) -> Answer<ServerState> {
    answer("model_state", |_| crate::ask::model_state(server))
}

fn emit_search_hits(
    hits: Vec<ExactHit>,
    limit: usize,
    emitted: &Mutex<usize>,
    output: &Channel<SearchEvent>,
    cancelled: &AtomicBool,
) {
    if hits.is_empty() || cancelled.load(Ordering::Relaxed) {
        return;
    }
    let mut emitted = emitted
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let remaining = limit.saturating_sub(*emitted);
    let batch = hits.into_iter().take(remaining).collect::<Vec<_>>();
    if !batch.is_empty() {
        *emitted += batch.len();
        if output.send(SearchEvent::Batch { hits: batch }).is_err() {
            cancelled.store(true, Ordering::Relaxed);
        }
    }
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

#[cfg(target_os = "macos")]
fn translate_menu<R: Runtime>(app: &AppHandle<R>) {
    if let Err(error) = crate::menu_bar::translate(app) {
        eprintln!("cannot translate the menu bar: {error}");
    }
}

#[cfg(not(target_os = "macos"))]
fn translate_menu<R: Runtime>(_: &AppHandle<R>) {}

#[tauri::command(async)]
pub fn save_interface<R: Runtime>(
    name: String,
    value: Value,
    app: AppHandle<R>,
    settings: State<'_, SettingsFile>,
) -> Answer<()> {
    answer("save_interface", |_| {
        settings.set_interface(&name, value)?;
        if name == "settings" {
            translate_menu(&app);
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn hide_secrets(text: String) -> Answer<String> {
    answer(
        "hide_secrets",
        |_| Ok(workspace::hide_secret_lines(&text).0),
    )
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
pub fn folder_changes(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<FolderChanges> {
    answer("folder_changes", |_| {
        let folder = Place::find(&selection, &agents.registry, &worktree)?.folder()?;
        require(
            !folder.join(".git").exists(),
            ErrorCode::InvalidArgument,
            || "folder became a git repository; refresh the worktree list".to_owned(),
        )?;
        let runs = agents.supervisor.runs_in(&folder);
        let shared = agents
            .supervisor
            .sessions_in(&folder)
            .iter()
            .filter(|session| session.is_active())
            .count();
        folder_changes::read(&folder, &runs, shared)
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
            (DiffMode::AgainstBase, None) => {
                let diff = branch_trail::diff_against_base(&folder, None)?;
                agents.branches.refresh_for_review(&folder);
                diff
            }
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

#[expect(clippy::too_many_arguments)]
#[tauri::command(async)]
pub fn open_terminal(
    path: String,
    pane: Option<String>,
    rows: u16,
    columns: u16,
    output: Channel<InvokeResponseBody>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    terminals: State<'_, Terminals>,
) -> Answer<u64> {
    answer("open_terminal", |_| {
        let root = selection.root()?;
        let folder = Place::from_root(root.clone(), &agents.registry, &path)?.folder()?;
        let tab = pane.map(|pane| ShellTab {
            root: root.display().to_string(),
            path,
            pane,
        });
        terminals.open(folder, tab, rows, columns, output)
    })
}

#[tauri::command(async)]
pub fn list_terminals(
    selection: State<'_, Selection>,
    terminals: State<'_, Terminals>,
) -> Answer<Vec<RunningShell>> {
    answer("list_terminals", |_| {
        Ok(terminals.running(&selection.root()?))
    })
}

#[tauri::command(async)]
pub fn write_terminal(id: u64, input: String, terminals: State<'_, Terminals>) -> Answer<()> {
    answer("write_terminal", |_| terminals.write(id, &input))
}

#[tauri::command(async)]
pub fn paste_terminal(id: u64, input: String, terminals: State<'_, Terminals>) -> Answer<bool> {
    answer("paste_terminal", |_| terminals.paste(id, &input))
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

#[tauri::command]
pub fn set_terminal_shown(id: u64, shown: bool, terminals: State<'_, Terminals>) {
    terminals.set_shown(id, shown);
}

#[tauri::command(async)]
pub fn close_terminal(id: u64, terminals: State<'_, Terminals>) -> Answer<()> {
    answer("close_terminal", |_| terminals.close(id))
}

fn exact_options(options: &SearchOptions) -> ExactOptions {
    ExactOptions {
        case_sensitive: options.case,
        whole_word: options.word,
        regex: options.regex,
    }
}

fn search_response(
    request: &Request,
    workspace: &Workspace,
    owners: &HashMap<String, String>,
    query: &str,
    options: &SearchOptions,
    limit: u8,
    cursor: Option<&str>,
) -> Result<Success<Vec<ExactHit>>> {
    let mut found = exact_search_page(
        &workspace.files,
        query,
        exact_options(options),
        usize::from(limit),
        cursor,
    )?;
    for hit in &mut found.hits {
        if let Some(owner) = owners.get(&hit.path) {
            hit.repository.clone_from(owner);
        }
    }
    let mut warnings = Warning::from_scan(workspace);
    if found.capped > 0 {
        warnings.push(Warning::results_capped(found.capped));
    }
    Ok(Success {
        data: found.hits,
        meta: request.meta(Some(workspace.into()), found.page),
        warnings,
    })
}

fn scan_search_workspace(
    selection: &Selection,
    agents: &AgentRuntime,
    scope: Option<&[String]>,
    cancelled: impl Fn() -> bool + Send + Sync,
    on_file: impl Fn(&workspace::SourceFile, &str, &str) + Send + Sync,
) -> Result<(Workspace, HashMap<String, String>)> {
    let mut found = Workspace::default();
    let mut owners = HashMap::new();
    if let Some(scope) = scope {
        for owner in scope {
            if cancelled() {
                break;
            }
            let place = Place::find(selection, &agents.registry, owner)?;
            let mut part = Workspace::scan_repository_with(&place.folder()?, &cancelled, |file| {
                on_file(file, &scoped_path(&place, &file.path), owner)
            })?;
            for file in &mut part.files {
                file.path = scoped_path(&place, &file.path);
                owners.insert(file.path.clone(), owner.clone());
            }
            found.join(part);
        }
    } else {
        found = Workspace::scan_with(&selection.root()?, &cancelled, |file| {
            on_file(file, &file.path, ".");
        })?;
    }
    Ok((found, owners))
}

fn scoped_path(place: &Place, path: &str) -> String {
    let inside = Path::new(&place.path).join(path);
    let inside = inside.strip_prefix(".").unwrap_or(&inside);
    place.name(&inside.to_string_lossy())
}

#[tauri::command(async)]
pub fn list_configured_agents(agents: State<'_, AgentRuntime>) -> Answer<AgentList> {
    answer("list_configured_agents", |_| agents.registry.list())
}

#[tauri::command(async)]
pub fn list_agent_hooks(
    versions: bool,
    agents: State<'_, AgentRuntime>,
) -> Answer<Vec<crate::agent_hooks::HookStatus>> {
    answer("list_agent_hooks", |_| {
        let hooks = if versions {
            agents.checked_hooks()?
        } else {
            agents.hooks()?
        };
        Ok(hooks.list())
    })
}

#[tauri::command(async)]
pub fn set_agent_hook(
    agent: String,
    installed: bool,
    agents: State<'_, AgentRuntime>,
) -> Answer<Vec<crate::agent_hooks::HookStatus>> {
    answer("set_agent_hook", |_| {
        let hooks = agents.checked_hooks()?;
        hooks.set(&agent, installed).map_err(|error| {
            flow_local::error::Error::new(
                flow_local::error::ErrorCode::Internal,
                format!("cannot update {agent} hook configuration"),
            )
            .caused_by(error)
        })?;
        if agent == "claude" && !installed {
            agents.supervisor.disable_claude_channel()?;
        }
        Ok(hooks.list())
    })
}

#[tauri::command(async)]
pub fn refresh_agent_models(name: String, agents: State<'_, AgentRuntime>) -> Answer<AgentList> {
    answer("refresh_agent_models", |_| {
        agents.registry.refresh_model_catalog(&name)
    })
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

#[tauri::command(async)]
pub fn read_closed_paths(settings: State<'_, SettingsFile>) -> Answer<ClosedPaths> {
    answer("read_closed_paths", |_| ClosedPaths::read(&settings))
}

#[tauri::command(async)]
pub fn close_path_to_agents(
    path: String,
    settings: State<'_, SettingsFile>,
) -> Answer<ClosedPaths> {
    answer("close_path_to_agents", |_| {
        ClosedPaths::close(&settings, &path)
    })
}

#[tauri::command(async)]
pub fn open_path_to_agents<R: Runtime>(
    path: String,
    app: AppHandle<R>,
    settings: State<'_, SettingsFile>,
    confirmation: State<'_, Confirmation<R>>,
) -> Answer<ClosedPaths> {
    answer("open_path_to_agents", |_| {
        let _turn = confirmation.turn()?;
        ClosedPaths::open(&settings, &path, |review| confirmation.ask(&app, review))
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
pub fn read_worktree_setup(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    settings: State<'_, SettingsFile>,
) -> Answer<Option<ResolvedWorktreeSetup>> {
    answer("read_worktree_setup", |_| {
        let repository = setup_repository(&selection, &agents, &worktree)?;
        worktree_setup::resolve(&repository, &settings)
    })
}

#[tauri::command(async)]
pub fn approve_worktree_setup(
    worktree: String,
    shown: SetupCommands,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    settings: State<'_, SettingsFile>,
) -> Answer<Option<ResolvedWorktreeSetup>> {
    answer("approve_worktree_setup", |_| {
        let repository = setup_repository(&selection, &agents, &worktree)?;
        worktree_setup::approve(&repository, &shown, &settings)?;
        worktree_setup::resolve(&repository, &settings)
    })
}

#[tauri::command(async)]
pub fn save_personal_worktree_setup(
    worktree: String,
    config: WorktreeSetup,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    settings: State<'_, SettingsFile>,
) -> Answer<Option<ResolvedWorktreeSetup>> {
    answer("save_personal_worktree_setup", |_| {
        let repository = setup_repository(&selection, &agents, &worktree)?;
        worktree_setup::save_personal(&repository, config, &settings)?;
        worktree_setup::resolve(&repository, &settings)
    })
}

fn setup_repository(
    selection: &Selection,
    agents: &AgentRuntime,
    worktree: &str,
) -> Result<std::path::PathBuf> {
    let selected = if Path::new(worktree).is_absolute() {
        let requested = Path::new(worktree).canonicalize().map_err(|error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot open the selected worktree",
            )
            .caused_by(error)
        })?;
        let root = selection.root()?;
        if requested == root {
            requested
        } else {
            Place::find(selection, &agents.registry, worktree)?.folder()?
        }
    } else {
        Place::find(selection, &agents.registry, worktree)?.folder()?
    };
    let listing = flow_local::git::list_repositories(&selected, 0)?;
    Ok(listing
        .repos
        .into_iter()
        .find(|repository| repository.readable)
        .and_then(|repository| repository.worktrees.into_iter().next())
        .map_or(selected, |worktree| Path::new(&worktree.path).to_path_buf()))
}

type LaunchAnswer = std::result::Result<AgentSessionInfo, Box<AgentLaunchFailure>>;

async fn launch_agent<R: Runtime>(
    command: &'static str,
    app: AppHandle<R>,
    resume_id: Option<String>,
    run: impl FnOnce(AppHandle<R>, crate::agents::Pending) -> Result<AgentSessionInfo> + Send + 'static,
) -> LaunchAnswer {
    let request = Request::start(command);
    let failure = |error| Box::new(AgentLaunchFailure::new(&request, error));
    let pending = app
        .state::<AgentRuntime>()
        .prepare_launch(resume_id.as_deref())
        .map_err(failure)?;
    tauri::async_runtime::spawn_blocking(move || run(app, pending))
        .await
        .map_err(|error| {
            failure(Error::new(ErrorCode::Internal, "agent startup stopped early").caused_by(error))
        })?
        .map_err(failure)
}

#[tauri::command(async, rename_all = "snake_case")]
pub async fn create_agent_session<R: Runtime>(
    worktree: String,
    agent: String,
    place: AgentPlace,
    run_setup: Option<bool>,
    codex_stdio: Option<bool>,
    app: AppHandle<R>,
) -> LaunchAnswer {
    launch_agent("create_agent_session", app, None, move |app, pending| {
        let agents = app.state::<AgentRuntime>();
        let selection = app.state::<Selection>();
        let from = Place::find(&selection, &agents.registry, &worktree)?.folder()?;
        let confirm = |review: &dyn crate::agent_launch::Review| {
            let confirmation = app.state::<Confirmation<R>>();
            let _turn = confirmation.turn()?;
            Ok(confirmation.ask(&app, review))
        };
        agents.create_prepared(
            &AgentRequest {
                agent: &agent,
                from: &from,
                place: &place,
                run_setup: run_setup.unwrap_or(false),
            },
            pending,
            if codex_stdio.unwrap_or(false) {
                Some(&confirm)
            } else {
                None
            },
        )
    })
    .await
}

#[tauri::command(async)]
pub fn read_session_diff(
    id: u64,
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<crate::session_impact::SessionDiff> {
    answer("read_session_diff", |_| {
        let root = Place::find(&selection, &agents.registry, &worktree)?.folder()?;
        agents.supervisor.session_diff(id, &root)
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
pub fn read_update_settings(settings: State<'_, SettingsFile>) -> Answer<UpdateStatus> {
    answer("read_update_settings", |_| {
        settings.update_checks().map(UpdateStatus::new)
    })
}

#[tauri::command(async)]
pub fn set_update_checks(
    enabled: bool,
    settings: State<'_, SettingsFile>,
    agents: State<'_, AgentRuntime>,
    updates: State<'_, Updates>,
) -> Answer<UpdateStatus> {
    answer("set_update_checks", |_| {
        updates.set_enabled(&settings, &agents.inbox, enabled)
    })
}

#[tauri::command]
pub async fn check_for_updates<R: Runtime>(app: AppHandle<R>) -> Answer<UpdateStatus> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        app.state::<Updates>().check(
            &app.state::<SettingsFile>(),
            &app.state::<AgentRuntime>().inbox,
        )
    })
    .await;
    answer("check_for_updates", |_| {
        result.map_err(|error| {
            Error::new(ErrorCode::Internal, "update check failed").caused_by(error)
        })?
    })
}

#[tauri::command(async)]
pub fn open_release(request: tauri::ipc::Request<'_>, updates: State<'_, Updates>) -> Answer<()> {
    answer("open_release", |_| {
        require(
            matches!(request.body(), tauri::ipc::InvokeBody::Json(Value::Object(args)) if args.is_empty()),
            ErrorCode::InvalidArgument,
            || "open_release takes no arguments".into(),
        )?;
        updates.open_release()
    })
}

#[tauri::command(async)]
pub fn watch_inbox(output: Channel<InboxState>, agents: State<'_, AgentRuntime>) {
    agents.inbox.show(output);
}

#[tauri::command(async)]
pub fn mark_inbox_read(ids: Vec<u64>, agents: State<'_, AgentRuntime>) {
    agents.inbox.mark_read(&ids);
}

#[tauri::command(async)]
pub fn inbox_settings(agents: State<'_, AgentRuntime>) -> Answer<InboxSettings> {
    answer("inbox_settings", |_| agents.inbox.settings())
}

#[tauri::command(async)]
pub fn save_inbox_settings(
    settings: InboxSettings,
    agents: State<'_, AgentRuntime>,
) -> Answer<InboxSettings> {
    answer("save_inbox_settings", |_| {
        agents.inbox.save_settings(&settings)?;
        agents.inbox.settings()
    })
}

#[tauri::command(async)]
pub fn attach_agent(
    id: u64,
    output: Channel<InvokeResponseBody>,
    agents: State<'_, AgentRuntime>,
    terminals: State<'_, Terminals>,
) -> Answer<()> {
    answer("attach_agent", |_| {
        if let Some(command) = agents.supervisor.command(id) {
            return terminals.attach(command.terminal(), output);
        }
        let terminal = agents.supervisor.terminal(id).ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                format!("agent session {id} has no terminal"),
            )
        })?;
        terminals.attach(&terminal, output)
    })
}

#[tauri::command(async)]
pub fn stop_agent_session(id: u64, agents: State<'_, AgentRuntime>) -> Answer<()> {
    answer("stop_agent_session", |_| agents.supervisor.stop(id))
}

#[tauri::command(async)]
pub fn stop_worktree_command(terminal: u64, agents: State<'_, AgentRuntime>) -> Answer<()> {
    answer("stop_worktree_command", |_| {
        agents.supervisor.stop_command(terminal)
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn remove_agent_worktree<R: Runtime>(
    id: u64,
    confirmed: bool,
    archive_failed_confirmed: Option<bool>,
    app: AppHandle<R>,
) -> Answer<()> {
    let removal = tauri::async_runtime::spawn_blocking(move || {
        app.state::<AgentRuntime>().remove_worktree(
            id,
            confirmed,
            archive_failed_confirmed.unwrap_or(false),
        )
    })
    .await;
    answer("remove_agent_worktree", |_| {
        removal.map_err(|error| {
            Error::new(ErrorCode::Internal, "the worktree removal stopped early").caused_by(error)
        })?
    })
}

#[tauri::command(async)]
pub fn forget_agent_session(id: u64, agents: State<'_, AgentRuntime>) -> Answer<()> {
    answer("forget_agent_session", |_| agents.forget(id))
}

#[tauri::command]
pub async fn read_agent_usage<R: Runtime>(app: AppHandle<R>) -> Answer<UsageReport> {
    usage(app, "read_agent_usage", None).await
}

#[tauri::command]
pub async fn set_usage_source<R: Runtime>(
    app: AppHandle<R>,
    agent: String,
    enabled: bool,
) -> Answer<UsageReport> {
    usage(app, "set_usage_source", Some((agent, enabled))).await
}

async fn usage<R: Runtime>(
    app: AppHandle<R>,
    command: &'static str,
    change: Option<(String, bool)>,
) -> Answer<UsageReport> {
    use tauri::Manager;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<AgentUsage>>();
        let mut reader = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let settings = app.state::<SettingsFile>();
        if let Some((name, enabled)) = change {
            let source = Family::usage_sources()
                .find(|s| s.agent() == name)
                .ok_or_else(|| Error::new(ErrorCode::InvalidArgument, "unknown usage source"))?;
            settings.set_usage_source(source, enabled)?;
            if !enabled {
                reader.clear(source)
            }
        }
        let sources = settings.usage_sources()?;
        let mut areas = Vec::new();
        if !sources.is_empty() {
            areas.extend(app.state::<Selection>().root().ok());
            areas.extend(worktree_folder(&app.state::<AgentRuntime>().registry)?);
        }
        Ok(reader.read(&sources, &areas))
    })
    .await;
    answer(command, |_| {
        result.map_err(|_| Error::new(ErrorCode::Internal, "usage worker stopped unexpectedly"))?
    })
}

fn mcp_scene(selection: &Selection, agents: &AgentRuntime) -> Result<McpScene> {
    let definitions = agents.registry.settings()?.definitions();
    McpScene::new(definitions, selection.folder().as_deref())
}

#[tauri::command(async)]
pub fn list_mcp_servers(
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    mcp: State<'_, McpServers>,
) -> Answer<McpList> {
    answer("list_mcp_servers", |_| {
        mcp.list(&mcp_scene(&selection, &agents)?)
    })
}

#[tauri::command(async)]
pub fn read_mcp_access(
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    mcp: State<'_, McpServers>,
) -> Answer<McpAccess> {
    answer("read_mcp_access", |_| {
        Ok(mcp.access(&mcp_scene(&selection, &agents)?))
    })
}

#[tauri::command(async)]
pub fn read_harness_status(
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<HarnessStatus> {
    answer("read_harness_status", |_| {
        Ok(HarnessStatus::read(
            &selection.root()?,
            &agents.registry.path,
        ))
    })
}

#[tauri::command(async)]
pub fn read_mcp_paste(text: String, mcp: State<'_, McpServers>) -> Answer<McpPaste> {
    answer("read_mcp_paste", |_| mcp.read_paste(&text))
}

#[tauri::command(async)]
pub fn add_mcp_servers<R: Runtime>(
    text: String,
    names: Vec<String>,
    app: AppHandle<R>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    mcp: State<'_, McpServers>,
    confirmation: State<'_, Confirmation<R>>,
) -> Answer<McpList> {
    answer("add_mcp_servers", |_| {
        let _turn = confirmation.turn()?;
        let scene = mcp_scene(&selection, &agents)?;
        mcp.add(&text, &names, &scene, |review| {
            confirmation.ask(&app, review)
        })?;
        mcp.list(&scene)
    })
}

#[tauri::command(async)]
pub fn check_mcp_servers(
    names: Vec<String>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    mcp: State<'_, McpServers>,
) -> Answer<McpList> {
    answer("check_mcp_servers", |_| {
        mcp.check(&names)?;
        mcp.list(&mcp_scene(&selection, &agents)?)
    })
}

#[tauri::command(async)]
pub fn change_mcp_server(
    name: String,
    change: McpChange,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    mcp: State<'_, McpServers>,
) -> Answer<McpList> {
    answer("change_mcp_server", |_| {
        let scene = mcp_scene(&selection, &agents)?;
        mcp.change(&name, &change, &scene)?;
        mcp.list(&scene)
    })
}

#[tauri::command(async)]
pub fn remove_mcp_server(
    name: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    mcp: State<'_, McpServers>,
) -> Answer<McpList> {
    answer("remove_mcp_server", |_| {
        mcp.remove(&name)?;
        mcp.list(&mcp_scene(&selection, &agents)?)
    })
}

#[tauri::command(async)]
pub fn move_agent_mcp_server(
    name: String,
    agent: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    mcp: State<'_, McpServers>,
) -> Answer<McpMove> {
    answer("move_agent_mcp_server", |_| {
        mcp.move_from_agent(&name, &agent, &mcp_scene(&selection, &agents)?)
    })
}

#[tauri::command(async)]
pub fn list_past_sessions(
    query: String,
    reload: bool,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    past: State<'_, PastSessions>,
) -> Answer<Success<PastSessionList>> {
    answer("list_past_sessions", |request| {
        let folders = allowed_folders(&selection, &agents.registry)?;
        Ok(Success {
            data: past.list(&folders, &query, reload)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn read_past_session(
    id: String,
    before: Option<usize>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    past: State<'_, PastSessions>,
) -> Answer<Success<PastSessionPage>> {
    answer("read_past_session", |request| {
        let folders = allowed_folders(&selection, &agents.registry)?;
        Ok(Success {
            data: past.read(&folders, &id, before)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub async fn resume_past_session<R: Runtime>(id: String, app: AppHandle<R>) -> LaunchAnswer {
    launch_agent(
        "resume_past_session",
        app,
        Some(id.clone()),
        move |app, pending| {
            let agents = app.state::<AgentRuntime>();
            let selection = app.state::<Selection>();
            let past = app.state::<PastSessions>();
            let folders = allowed_folders(&selection, &agents.registry)?;
            agents.resume_prepared(&past.find(&folders, &id)?, pending)
        },
    )
    .await
}

fn pick_folder<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>> {
    let (sender, picked) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = sender.send(FileDialog::new().pick_folder());
    })
    .map_err(dialog_failed)?;
    picked.recv().map_err(dialog_failed)
}

fn dialog_failed(error: impl std::error::Error + Send + Sync + 'static) -> Error {
    Error::new(ErrorCode::Internal, "cannot show the folder dialog").caused_by(error)
}

#[cfg(test)]
mod tests {
    use super::{SearchEvent, SearchOptions, SearchRequest, SearchSessions, search_stream_with};
    use crate::agent_runtime::AgentRuntime;
    use crate::agents::AgentRegistry;
    use crate::folder::Selection;
    use crate::search_path::SearchPath;
    use crate::settings::SettingsFile;
    use std::fs;
    use std::path::Path;
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};
    use tauri::ipc::Channel;
    use tempfile::TempDir;

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    #[test]
    fn đề_xuất_chờ_khi_model_đang_nạp_không_tự_mở_lại() {
        use flow_local::error::{Error, ErrorCode};
        use std::sync::atomic::AtomicUsize;
        let home = TempDir::new().unwrap();
        let settings = SettingsFile::new(home.path().join("settings.json"));
        let agents = AgentRuntime::new(AgentRegistry::over(settings, SearchPath::inherited()));
        let app = tauri::test::mock_builder()
            .manage(agents)
            .build(crate::context())
            .unwrap();
        for command in ["create_agent_session", "resume_past_session"] {
            let calls = Arc::new(AtomicUsize::new(0));
            let count = calls.clone();
            let failed = tauri::async_runtime::block_on(super::launch_agent(
                command,
                app.handle().clone(),
                (command == "resume_past_session").then(|| "past".to_owned()),
                move |_, _| {
                    count.fetch_add(1, Ordering::Relaxed);
                    Err(Error::new(ErrorCode::ModelLoading, "model is loading"))
                },
            ))
            .unwrap_err();
            let value = serde_json::to_value(failed).unwrap();
            assert_eq!(value["meta"]["command"], command);
            assert_eq!(value["error"]["code"], "model_loading");
            assert_eq!(
                value["recovery"],
                serde_json::json!({"action":"retry_launch","retry_delays_seconds":[5,15,45],"requires_confirmation":true})
            );
            assert_eq!(calls.load(Ordering::Relaxed), 1);
        }
    }

    #[test]
    fn truy_vấn_mới_huỷ_truy_vấn_đang_chạy() {
        let sessions = SearchSessions::default();
        let previous = sessions.begin("previous");
        let current = sessions.begin("current");

        assert!(previous.load(Ordering::Relaxed));
        assert!(!current.load(Ordering::Relaxed));
        sessions.cancel("current");
        assert!(current.load(Ordering::Relaxed));
    }

    #[test]
    fn luồng_tìm_gửi_hit_và_trang_cuối_kèm_số_liệu_che_và_bỏ_qua() {
        let root = TempDir::new().unwrap();
        let home = TempDir::new().unwrap();
        write(
            root.path(),
            "src/search.ts",
            "needle\nconst apiKey = \"abcdefghijklmnopqrst\";\n",
        );
        write(root.path(), ".env", "KEY=value\n");
        let selection = Selection::default();
        selection.choose(root.path()).unwrap();
        let settings = SettingsFile::new(home.path().join("settings.json"));
        let agents = AgentRuntime::new(AgentRegistry::over(settings, SearchPath::inherited()));
        let sessions = SearchSessions::default();
        let events = Arc::new(Mutex::new(Vec::new()));
        let receiver = Arc::clone(&events);
        let output = Channel::<SearchEvent>::new(move |message| {
            receiver
                .lock()
                .unwrap()
                .push(message.deserialize::<serde_json::Value>()?);
            Ok(())
        });

        search_stream_with(
            SearchRequest {
                query_id: "first".to_owned(),
                query: "needle".to_owned(),
                limit: 5,
                cursor: None,
                options: SearchOptions {
                    case: false,
                    word: false,
                    regex: false,
                    scope: None,
                },
            },
            output,
            &selection,
            &agents,
            &sessions,
        )
        .unwrap();

        let events = events.lock().unwrap();
        assert_eq!(events[0]["kind"], "batch");
        assert_eq!(events[0]["hits"][0]["path"], "src/search.ts");
        let complete = events
            .iter()
            .find(|event| event["kind"] == "complete")
            .unwrap();
        assert_eq!(complete["answer"]["data"][0]["path"], "src/search.ts");
        assert_eq!(complete["answer"]["meta"]["workspace"]["redacted_lines"], 1);
        assert_eq!(
            complete["answer"]["meta"]["workspace"]["skipped"]["secret_path"],
            1
        );
    }
}
