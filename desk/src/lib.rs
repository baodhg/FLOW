pub mod commands;
pub mod folder;
pub mod window;

use std::error::Error;
use std::path::PathBuf;

use folder::Selection;
use tauri::{Builder, Context, Runtime};

pub fn context<R: Runtime>() -> Context<R> {
    tauri::generate_context!()
}

pub fn configure<R: Runtime>(builder: Builder<R>, selection: Selection) -> Builder<R> {
    builder
        .manage(selection)
        .invoke_handler(tauri::generate_handler![
            commands::current_folder,
            commands::choose_folder,
            commands::search,
            commands::read_file,
        ])
        .setup(|app| Ok(window::open(app.handle())?))
}

pub fn run(folder: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    let selection = Selection::default();
    if let Some(folder) = folder {
        selection.choose(&folder)?;
    }
    configure(tauri::Builder::default(), selection).run(context())?;
    Ok(())
}
