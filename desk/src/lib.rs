pub mod agent_hooks;
pub mod agent_launch;
pub mod agent_mcp_config;
pub mod agent_runtime;
pub mod agent_sandbox;
pub(crate) mod agent_version;
pub mod agents;
mod answer;
pub mod ask;
pub mod branches;
pub mod closed_paths;
pub mod codex_stdio;
pub mod command_words;
pub mod commands;
pub mod companion;
mod edit_event;
pub mod file_changes;
pub mod folder;
pub mod folder_changes;
mod git_actions;
pub mod git_turns;
mod handoffs;
pub mod impact;
mod impact_patch;
pub mod inbox;
pub mod language;
pub mod live_impact;
pub mod mcp_check;
pub mod mcp_connection;
pub mod mcp_delivery;
pub mod mcp_paste;
pub mod mcp_servers;
#[cfg(target_os = "macos")]
pub mod menu_bar;
pub mod model_catalog;
#[cfg(target_os = "macos")]
pub mod monitor;
#[cfg(target_os = "macos")]
pub mod panel;
mod paste_echo;
pub mod places;
mod private_file;
pub mod probe;
pub mod review;
pub mod search_path;
pub mod session_host;
mod session_impact;
pub mod settings;
mod terminal_config;
pub mod terminals;
pub mod updates;
pub mod window;
pub mod worktree_command;
pub mod worktree_setup;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use flow_local::past_sessions::PastSessions;
use folder::Selection;
use mcp_servers::McpServers;
use search_path::{LOGIN_SHELL_LIMIT, SearchPath};
use settings::SettingsFile;
use tauri::{App, AppHandle, Builder, Context, Manager, RunEvent, Runtime, WindowEvent, Wry};
use terminals::Terminals;

pub fn context<R: Runtime>() -> Context<R> {
    tauri::generate_context!()
}

pub fn configure<R: Runtime>(
    builder: Builder<R>,
    selection: Selection,
    terminals: Terminals,
    settings: SettingsFile,
    path: SearchPath,
    home: PathBuf,
    confirmation: window::Confirmation<R>,
) -> Builder<R> {
    #[cfg(target_os = "macos")]
    let builder = builder
        .manage(monitor::Monitor::default())
        .manage(panel::Panel::default());
    let pty = terminals.supervisor();
    let mcp = McpServers::new(settings.clone(), path.clone(), home.clone());
    builder
        .manage(window::Departure::default())
        .manage(confirmation)
        .manage(commands::SearchSessions::default())
        .manage(ask::AskSessions::default())
        .manage(git_actions::Discards::default())
        .manage(git_actions::Drafting::default())
        .manage(selection)
        .manage(Arc::clone(&pty))
        .manage(
            agent_runtime::AgentRuntime::with_pty(
                agents::AgentRegistry::over(settings.clone(), path),
                pty,
            )
            .sharing(mcp.clone()),
        )
        .manage(mcp)
        .manage(terminals)
        .manage(updates::Updates::default())
        .manage(settings)
        .manage(std::sync::Mutex::new(
            flow_local::agent_usage::AgentUsage::with_sources(
                home.clone(),
                agent_launch::Family::usage_sources(),
            ),
        ))
        .manage(handoffs::Home(home.clone()))
        .manage(PastSessions::with_sources(
            home,
            agent_launch::Family::history_sources(),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::current_folder,
            commands::choose_folder,
            commands::search_stream,
            commands::cancel_search,
            commands::ask_stream,
            commands::cancel_ask,
            commands::model_state,
            commands::read_file,
            commands::open_terminal,
            commands::list_terminals,
            commands::write_terminal,
            commands::paste_terminal,
            commands::resize_terminal,
            commands::acknowledge_terminal,
            commands::set_terminal_shown,
            commands::close_terminal,
            commands::list_configured_agents,
            commands::list_agent_hooks,
            commands::set_agent_hook,
            commands::refresh_agent_models,
            commands::set_agent_enabled,
            commands::save_agent_launch,
            commands::read_closed_paths,
            commands::close_path_to_agents,
            commands::open_path_to_agents,
            commands::worktree_directory,
            commands::choose_worktree_directory,
            commands::read_worktree_setup,
            commands::approve_worktree_setup,
            commands::save_personal_worktree_setup,
            commands::create_agent_session,
            commands::list_agent_sessions,
            commands::read_session_diff,
            commands::stop_agent_session,
            commands::stop_worktree_command,
            commands::remove_agent_worktree,
            commands::forget_agent_session,
            commands::attach_agent,
            commands::watch_branches,
            commands::read_update_settings,
            commands::set_update_checks,
            commands::check_for_updates,
            commands::open_release,
            commands::watch_inbox,
            commands::mark_inbox_read,
            commands::inbox_settings,
            commands::save_inbox_settings,
            commands::list_folder,
            commands::list_files,
            commands::read_interface,
            commands::save_interface,
            commands::hide_secrets,
            commands::list_worktrees,
            handoffs::list_handoffs,
            handoffs::read_handoff,
            commands::folder_changes,
            commands::read_diff,
            git_actions::read_changes,
            git_actions::read_changes_revision,
            git_actions::stage_changes,
            git_actions::unstage_changes,
            git_actions::discard_changes,
            git_actions::undo_discard,
            git_actions::read_commit_agents,
            git_actions::read_conflicts,
            git_actions::read_conflict,
            git_actions::resolve_conflict,
            git_actions::commit_changes,
            git_actions::draft_commit_message,
            git_actions::stop_commit_draft,
            git_actions::read_branches,
            git_actions::run_git_action,
            git_actions::read_history,
            git_actions::read_commit,
            git_actions::read_version,
            git_actions::read_image,
            git_actions::read_blame,
            git_actions::read_file_diff,
            git_actions::ignore_files,
            git_actions::read_pull_request,
            git_actions::read_pull_watch,
            git_actions::set_pull_watch,
            git_actions::poll_pull_request,
            git_actions::read_commit_checks,
            git_actions::create_pull_request,
            git_actions::merge_pull_request,
            git_actions::open_pull_request,
            git_actions::read_check_log,
            git_actions::reveal_file,
            commands::read_agent_usage,
            commands::set_usage_source,
            commands::list_mcp_servers,
            commands::read_mcp_access,
            commands::read_harness_status,
            commands::read_mcp_paste,
            commands::add_mcp_servers,
            commands::check_mcp_servers,
            commands::change_mcp_server,
            commands::remove_mcp_server,
            commands::move_agent_mcp_server,
            commands::list_past_sessions,
            commands::read_past_session,
            commands::resume_past_session,
            #[cfg(target_os = "macos")]
            monitor::resources,
            #[cfg(target_os = "macos")]
            monitor::resource_apps,
            #[cfg(target_os = "macos")]
            monitor::resource_device,
            #[cfg(target_os = "macos")]
            monitor::read_connection,
            #[cfg(target_os = "macos")]
            monitor::set_connection_checks,
            #[cfg(target_os = "macos")]
            panel::fit_resources,
            #[cfg(target_os = "macos")]
            panel::close_resources,
        ])
        .setup(|app| {
            let missing = restore(app.handle());
            window::open(app.handle())?;
            window::report_unread_sessions(app.handle(), &missing);
            Ok(())
        })
}

pub fn restore<R: Runtime>(app: &AppHandle<R>) -> agent_runtime::NotRestored {
    let terminals = app.state::<Terminals>();
    match terminals.supervisor().adopt() {
        Ok(adopted) => {
            terminals.restore(&adopted.terminals);
            app.state::<agent_runtime::AgentRuntime>().restore(adopted)
        }
        Err(error) => agent_runtime::NotRestored {
            failures: vec![format!("cannot look for running sessions: {error}")],
            has_ended: false,
        },
    }
}

pub fn run(folder: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    let app = assemble(
        Builder::default(),
        context(),
        folder,
        window::Confirmation::by(window::ask_to_save),
    )?;
    start(app, MenuBarItems::Shown);
    Ok(())
}

pub fn assemble(
    builder: Builder<Wry>,
    context: Context<Wry>,
    folder: Option<PathBuf>,
    confirmation: window::Confirmation<Wry>,
) -> Result<App, Box<dyn Error>> {
    let selection = Selection::default();
    if let Some(folder) = folder {
        selection.choose(&folder)?;
    }
    let home = std::env::home_dir().ok_or("cannot find the home folder")?;
    let settings = SettingsFile::from_user();
    let data = settings
        .path()
        .parent()
        .ok_or("cannot find the FLOW data folder")?;
    let terminals = Terminals::over(
        Some(terminals::user_shell()),
        session_host::from_user(data)?,
    );
    #[cfg(target_os = "macos")]
    session_host::remove_old_apps(data);
    Ok(configure(
        builder.menu(window::menu).on_menu_event(window::on_menu),
        selection,
        terminals,
        settings,
        SearchPath::of_login_shell(terminals::user_shell(), LOGIN_SHELL_LIMIT),
        home,
        confirmation,
    )
    .build(context)?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuBarItems {
    Shown,
    Hidden,
}

pub fn start(app: App, items: MenuBarItems) {
    #[cfg(target_os = "macos")]
    run_with_monitor(app, items);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = items;
        app.run(on_event);
    }
}

#[cfg(target_os = "macos")]
fn run_with_monitor(app: App, items: MenuBarItems) {
    let on_click = (items == MenuBarItems::Shown).then_some(panel::toggle as menu_bar::OnClick<_>);
    let stop = match monitor::start(app.handle(), panel::is_open, on_click) {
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
        RunEvent::Ready => window::install_quit_question(app),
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
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } if label == window::MAIN && quits_with_window(app) && window::must_ask(app) => {
            api.prevent_close();
            window::ask_to_quit(app);
        }
        RunEvent::ExitRequested {
            code: Some(_), api, ..
        } if window::must_ask(app) => {
            api.prevent_exit();
            window::ask_to_quit(app);
        }
        RunEvent::Exit => leave_sessions(app),
        _ => {}
    }
}

#[cfg(target_os = "macos")]
fn quits_with_window<R: Runtime>(app: &AppHandle<R>) -> bool {
    !app.state::<monitor::Monitor>().is_running()
}

#[cfg(not(target_os = "macos"))]
fn quits_with_window<R: Runtime>(_: &AppHandle<R>) -> bool {
    true
}

pub fn on_window_destroyed<R: Runtime>(app: &AppHandle<R>, label: &str) {
    if label == window::MAIN {
        leave_page(app);
    }
}

fn leave_page<R: Runtime>(app: &AppHandle<R>) {
    app.state::<ask::AskSessions>().cancel_all();
    app.state::<git_actions::Drafting>().stop();
    app.state::<Terminals>().leave_page();
    let agents = app.state::<agent_runtime::AgentRuntime>();
    agents.branches.leave_page();
    agents.inbox.leave_page();
    app.state::<updates::Updates>().stop(&agents.inbox);
}

fn leave_sessions<R: Runtime>(app: &AppHandle<R>) {
    leave_page(app);
    let agents = app.state::<agent_runtime::AgentRuntime>();
    agents.branches.stop();
    agents.inbox.stop();
    agents.supervisor.leave();
    if let Err(error) = app.state::<Terminals>().leave() {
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
