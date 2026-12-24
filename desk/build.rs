use tauri_build::{AppManifest, Attributes};

const COMMANDS: &[&str] = &[
    "current_folder",
    "choose_folder",
    "search",
    "read_file",
    "resources",
    "resource_apps",
    "close_resources",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(Attributes::new().app_manifest(manifest))?;
    Ok(())
}
