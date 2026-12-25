use tauri_build::{AppManifest, Attributes};

const COMMANDS: &[&str] = &[
    "current_folder",
    "choose_folder",
    "search_stream",
    "cancel_search",
    "read_file",
    "open_terminal",
    "write_terminal",
    "resize_terminal",
    "acknowledge_terminal",
    "close_terminal",
    "list_configured_agents",
    "refresh_agent_models",
    "set_agent_enabled",
    "save_agent_launch",
    "worktree_directory",
    "choose_worktree_directory",
    "create_agent_session",
    "list_agent_sessions",
    "stop_agent_session",
    "remove_agent_worktree",
    "forget_agent_session",
    "list_worktrees",
    "read_diff",
    "attach_agent",
    "watch_branches",
    "watch_inbox",
    "mark_inbox_read",
    "inbox_settings",
    "save_inbox_settings",
    "list_folder",
    "list_files",
    "read_interface",
    "save_interface",
    "read_agent_usage",
    "set_usage_source",
    "list_past_sessions",
    "read_past_session",
    "resume_past_session",
    "resources",
    "resource_apps",
    "close_resources",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(Attributes::new().app_manifest(manifest))?;
    Ok(())
}
