use std::sync::mpsc;

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::output::{Failure, Request, Success, Warning};
use flow_local::search::{Hit, search_page};
use flow_local::workspace::{self, Workspace};
use rfd::FileDialog;
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};

use crate::folder::{OpenedFolder, Selection};

const MAX_PAGE: u8 = 100;

pub(crate) type Answer<T> = std::result::Result<T, Box<Failure>>;

#[derive(Debug, Serialize)]
pub struct OpenedFile {
    pub path: String,
    pub lines: Vec<String>,
    pub redacted_lines: usize,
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
