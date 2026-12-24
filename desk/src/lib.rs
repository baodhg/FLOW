pub mod commands;
pub mod folder;
pub mod terminals;
pub mod window;

use std::error::Error;
use std::path::PathBuf;

use folder::Selection;
use tauri::{AppHandle, Builder, Context, Manager, RunEvent, Runtime};
use terminals::Terminals;

pub fn context<R: Runtime>() -> Context<R> {
    tauri::generate_context!()
}

pub fn configure<R: Runtime>(
    builder: Builder<R>,
    selection: Selection,
    terminals: Terminals,
) -> Builder<R> {
    builder
        .manage(selection)
        .manage(terminals)
        .invoke_handler(tauri::generate_handler![
            commands::current_folder,
            commands::choose_folder,
            commands::search,
            commands::read_file,
            commands::terminal_folders,
            commands::open_terminal,
            commands::write_terminal,
            commands::resize_terminal,
            commands::acknowledge_terminal,
            commands::close_terminal,
        ])
        .setup(|app| Ok(window::open(app.handle())?))
}

pub fn run(folder: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    let selection = Selection::default();
    if let Some(folder) = folder {
        selection.choose(&folder)?;
    }
    configure(
        tauri::Builder::default(),
        selection,
        Terminals::from_user()?,
    )
    .build(context())?
    .run(on_event);
    Ok(())
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, event: RunEvent) {
    if let RunEvent::Exit = event
        && let Err(error) = app.state::<Terminals>().close_all()
    {
        eprintln!("error: {error}");
    }
}
