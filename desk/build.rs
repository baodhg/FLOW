use tauri_build::{AppManifest, Attributes};

const COMMANDS: &[&str] = &[
    "current_folder",
    "choose_folder",
    "search",
    "read_file",
    "list_worktrees",
    "read_diff",
    "terminal_folders",
    "open_terminal",
    "write_terminal",
    "resize_terminal",
    "acknowledge_terminal",
    "close_terminal",
    "list_configured_agents",
    "set_agent_enabled",
    "allowed_worktree_roots",
    "choose_worktree_directory",
    "create_agent_session",
    "list_agent_sessions",
    "stop_agent_session",
    "remove_agent_worktree",
    "resources",
    "resource_apps",
    "close_resources",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(Attributes::new().app_manifest(manifest))?;
    Ok(())
}
