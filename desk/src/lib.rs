pub mod agents;
pub mod branches;
pub mod commands;
pub mod folder;
pub mod places;
pub mod review;
pub mod settings;
pub mod terminals;
pub mod window;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use folder::Selection;
use settings::SettingsFile;
use tauri::{AppHandle, Builder, Context, Manager, RunEvent, Runtime};
use terminals::Terminals;

pub fn context<R: Runtime>() -> Context<R> {
    tauri::generate_context!()
}

pub fn configure<R: Runtime>(
    builder: Builder<R>,
    selection: Selection,
    terminals: Terminals,
    settings: SettingsFile,
) -> Builder<R> {
    let pty = terminals.supervisor();
    builder
        .manage(selection)
        .manage(Arc::clone(&pty))
        .manage(agents::AgentRuntime::with_pty(
            agents::AgentRegistry::over(settings.clone()),
            pty,
        ))
        .manage(terminals)
        .manage(settings)
        .invoke_handler(tauri::generate_handler![
            commands::current_folder,
            commands::choose_folder,
            commands::search,
            commands::read_file,
            commands::open_terminal,
            commands::write_terminal,
            commands::resize_terminal,
            commands::acknowledge_terminal,
            commands::close_terminal,
            commands::list_configured_agents,
            commands::set_agent_enabled,
            commands::worktree_directory,
            commands::choose_worktree_directory,
            commands::create_agent_session,
            commands::list_agent_sessions,
            commands::stop_agent_session,
            commands::remove_agent_worktree,
            commands::forget_agent_session,
            commands::attach_agent,
            commands::watch_branches,
            commands::list_folder,
            commands::read_interface,
            commands::save_interface,
            commands::list_worktrees,
            commands::read_diff,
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
        SettingsFile::from_user(),
    )
    .build(context())?
    .run(on_event);
    Ok(())
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, event: RunEvent) {
    if let RunEvent::Exit = event {
        app.state::<agents::AgentRuntime>().branches.stop();
        if let Err(error) = app.state::<Terminals>().close_all() {
            eprintln!("error: {error}");
        }
    }
}
