use std::thread;

use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, Runtime, Url, WebviewWindowBuilder, WindowEvent};

use crate::agents::AgentRuntime;
use crate::terminals::Terminals;

const PAGE_SCHEME: &str = "tauri";
const PAGE_HOST: &str = "localhost";

pub fn open<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        let window = WebviewWindowBuilder::from_config(app, config)?
            .on_navigation(is_own_page)
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .on_download(|_, _| false)
            .on_page_load(|window, page| {
                if page.event() == PageLoadEvent::Started {
                    let app = window.app_handle().clone();
                    thread::spawn(move || {
                        if let Err(error) = app.state::<Terminals>().close_all() {
                            eprintln!("cannot stop terminals of the previous page: {error}");
                        }
                    });
                }
            })
            .build()?;
        let app = app.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let agents = app.state::<AgentRuntime>();
                if agents.supervisor.has_running() {
                    api.prevent_close();
                    let answer = MessageDialog::new()
                        .set_title("Đang có agent chạy")
                        .set_description(
                            "Đóng Desk sẽ dừng tất cả agent đang chạy. Bạn muốn tiếp tục?",
                        )
                        .set_buttons(MessageButtons::YesNo)
                        .show();
                    if answer == MessageDialogResult::Yes {
                        agents.supervisor.stop_all();
                        app.exit(0);
                    }
                }
            }
        });
    }
    Ok(())
}

pub fn is_own_page(url: &Url) -> bool {
    url.scheme() == PAGE_SCHEME && url.host_str() == Some(PAGE_HOST)
}
