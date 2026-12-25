pub mod agents;
pub mod commands;
pub mod folder;
pub mod review;
pub mod terminals;
pub mod window;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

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
    let pty = terminals.supervisor();
    builder
        .manage(selection)
        .manage(Arc::clone(&pty))
        .manage(agents::AgentRuntime::with_pty(
            agents::AgentRegistry::new(settings_path()),
            pty,
        ))
        .manage(terminals)
        .invoke_handler(tauri::generate_handler![
            commands::current_folder,
            commands::choose_folder,
            commands::search,
            commands::read_file,
            commands::list_worktrees,
            commands::read_diff,
            commands::terminal_folders,
            commands::open_terminal,
            commands::write_terminal,
            commands::resize_terminal,
            commands::acknowledge_terminal,
            commands::close_terminal,
            commands::list_configured_agents,
            commands::set_agent_enabled,
            commands::allowed_worktree_roots,
            commands::choose_worktree_directory,
            commands::create_agent_session,
            commands::list_agent_sessions,
            commands::stop_agent_session,
            commands::remove_agent_worktree,
        ])
        .setup(|app| Ok(window::open(app.handle())?))
}

pub fn settings_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    #[cfg(target_os = "macos")]
    {
        home.join("Library/Application Support/FLOW/settings.json")
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("flow/settings.json")
    }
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
