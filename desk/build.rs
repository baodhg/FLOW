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
    "list_mcp_servers",
    "read_mcp_paste",
    "add_mcp_servers",
    "check_mcp_servers",
    "change_mcp_server",
    "remove_mcp_server",
    "move_agent_mcp_server",
    "attach_agent",
    "watch_branches",
    "list_folder",
    "list_files",
    "read_interface",
    "save_interface",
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
