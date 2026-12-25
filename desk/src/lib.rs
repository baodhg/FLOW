pub mod agents;
pub mod commands;
pub mod folder;
#[cfg(target_os = "macos")]
pub mod menu_bar;
#[cfg(target_os = "macos")]
pub mod monitor;
#[cfg(target_os = "macos")]
pub mod panel;
pub mod review;
pub mod terminals;
pub mod window;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use folder::Selection;
use tauri::{AppHandle, Builder, Context, Manager, RunEvent, Runtime, WindowEvent};
use terminals::Terminals;

pub fn context<R: Runtime>() -> Context<R> {
    tauri::generate_context!()
}

pub fn configure<R: Runtime>(
    builder: Builder<R>,
    selection: Selection,
    terminals: Terminals,
) -> Builder<R> {
    #[cfg(target_os = "macos")]
    let builder = builder
        .manage(monitor::Monitor::default())
        .manage(panel::Panel::default());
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
            #[cfg(target_os = "macos")]
            monitor::resources,
            #[cfg(target_os = "macos")]
            monitor::resource_apps,
            #[cfg(target_os = "macos")]
            monitor::close_resources,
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
    let app = configure(
        tauri::Builder::default(),
        selection,
        Terminals::from_user()?,
    )
    .build(context())?;
    #[cfg(target_os = "macos")]
    run_with_monitor(app);
    #[cfg(not(target_os = "macos"))]
    app.run(on_event);
    Ok(())
}

#[cfg(target_os = "macos")]
fn run_with_monitor(app: tauri::App) {
    let stop = match monitor::start(app.handle()) {
        Ok(stop) => {
            monitor::mark_running(app.handle());
            Some(stop)
        }
        Err(error) => {
            eprintln!("Resource monitor unavailable: {error}");
            None
        }
    };
    app.run(move |app, event| match event {
        RunEvent::ExitRequested { code, api, .. }
            if stays_in_menu_bar(code, app.state::<monitor::Monitor>().is_running()) =>
        {
            api.prevent_exit();
        }
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } => {
            if let Err(error) = window::show_main(app) {
                eprintln!("cannot open the FLOW window: {error}");
            }
        }
        RunEvent::Exit => {
            if let Some(stop) = &stop {
                let _ = stop.send(());
            }
            on_event(app, RunEvent::Exit);
        }
        event => on_event(app, event),
    });
}

#[cfg(target_os = "macos")]
fn stays_in_menu_bar(code: Option<i32>, is_monitoring: bool) -> bool {
    code.is_none() && is_monitoring
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, event: RunEvent) {
    match event {
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } => on_window_destroyed(app, &label),
        RunEvent::Exit => stop_sessions(app),
        _ => {}
    }
}

pub fn on_window_destroyed<R: Runtime>(app: &AppHandle<R>, label: &str) {
    if label == window::MAIN {
        stop_sessions(app);
    }
}

fn stop_sessions<R: Runtime>(app: &AppHandle<R>) {
    app.state::<agents::AgentRuntime>().supervisor.stop_all();
    if let Err(error) = app.state::<Terminals>().close_all() {
        eprintln!("error: {error}");
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::stays_in_menu_bar;

    #[test]
    fn đóng_cửa_sổ_cuối_chỉ_giữ_desk_khi_bộ_đo_còn_chạy() {
        assert!(stays_in_menu_bar(None, true));
        assert!(!stays_in_menu_bar(None, false));
        assert!(!stays_in_menu_bar(Some(0), true));
    }
}
