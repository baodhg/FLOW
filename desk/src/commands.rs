use std::path::Path;
use std::sync::mpsc;

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::git;
use flow_local::output::{Failure, Request, Success, Warning};
use flow_local::search::{Hit, search_page};
use flow_local::workspace::{self, Workspace};
use rfd::FileDialog;
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Runtime, State};

use crate::folder::{OpenedFolder, Selection};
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
    selection: State<'_, Selection>,
) -> Answer<Success<Vec<Hit>>> {
    answer("search", |request| {
        require(
            (1..=MAX_PAGE).contains(&limit),
            ErrorCode::InvalidArgument,
            || format!("limit must be between 1 and {MAX_PAGE}"),
        )?;
        let workspace = Workspace::scan(&selection.root()?)?;
        let found = search_page(
            &workspace.files,
            &query,
            usize::from(limit),
            cursor.as_deref(),
        )?;
        let mut warnings = Warning::from_scan(&workspace);
        if found.capped > 0 {
            warnings.push(Warning::results_capped(found.capped));
        }
        Ok(Success {
            data: found.hits,
            meta: request.meta(Some((&workspace).into()), Some(found.page)),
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
