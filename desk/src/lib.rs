#[cfg(target_os = "macos")]
mod monitor;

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
    let app = configure(tauri::Builder::default(), selection).build(context())?;
    #[cfg(target_os = "macos")]
    let monitor = monitor::start(app.handle())
        .map_err(|error| eprintln!("Resource monitor unavailable: {error}"))
        .ok();
    #[cfg(target_os = "macos")]
    app.run(move |_, event| {
        if matches!(event, tauri::RunEvent::Exit)
            && let Some(stop) = &monitor
        {
            let _ = stop.send(());
        }
    });
    #[cfg(not(target_os = "macos"))]
    app.run(|_, _| {});
    Ok(())
}
