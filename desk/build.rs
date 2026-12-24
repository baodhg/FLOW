use tauri_build::{AppManifest, Attributes};

const COMMANDS: &[&str] = &[
    "current_folder",
    "choose_folder",
    "search",
    "read_file",
    "terminal_folders",
    "open_terminal",
    "write_terminal",
    "resize_terminal",
    "acknowledge_terminal",
    "close_terminal",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(Attributes::new().app_manifest(manifest))?;
    Ok(())
}
