#[cfg(target_os = "macos")]
pub mod menu_bar;
#[cfg(target_os = "macos")]
pub mod monitor;
#[cfg(target_os = "macos")]
pub mod panel;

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
    #[cfg(target_os = "macos")]
    let builder = builder
        .manage(monitor::Monitor::default())
        .manage(panel::Panel::default());
    builder
        .manage(selection)
        .invoke_handler(tauri::generate_handler![
            commands::current_folder,
            commands::choose_folder,
            commands::search,
            commands::read_file,
            #[cfg(target_os = "macos")]
            monitor::resources,
            #[cfg(target_os = "macos")]
            monitor::resource_apps,
            #[cfg(target_os = "macos")]
            monitor::close_resources,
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
    run_with_monitor(app);
    #[cfg(not(target_os = "macos"))]
    app.run(|_, _| {});
    Ok(())
}

#[cfg(target_os = "macos")]
fn run_with_monitor(app: tauri::App) {
    use tauri::{Manager, RunEvent};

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
        }
        _ => {}
    });
}

#[cfg(target_os = "macos")]
fn stays_in_menu_bar(code: Option<i32>, is_monitoring: bool) -> bool {
    code.is_none() && is_monitoring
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
