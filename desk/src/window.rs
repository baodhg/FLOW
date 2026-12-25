use std::thread;

use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, Runtime, Url, WebviewWindowBuilder, WindowEvent};

use crate::agents::AgentRuntime;
use crate::terminals::Terminals;

pub const MAIN: &str = "main";
const PAGE_SCHEME: &str = "tauri";
const PAGE_HOST: &str = "localhost";

pub fn open<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        let window = confine(WebviewWindowBuilder::from_config(app, config)?)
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
            if let WindowEvent::CloseRequested { api, .. } = event
                && app.state::<AgentRuntime>().supervisor.has_running()
            {
                api.prevent_close();
                if may_stop_agents(&app, "Đóng cửa sổ")
                    && let Some(window) = app.get_webview_window(MAIN)
                    && let Err(error) = window.destroy()
                {
                    eprintln!("cannot close the FLOW window: {error}");
                }
            }
        });
    }
    Ok(())
}

pub fn may_stop_agents<R: Runtime>(app: &AppHandle<R>, action: &str) -> bool {
    !app.state::<AgentRuntime>().supervisor.has_running()
        || MessageDialog::new()
            .set_title("Đang có agent chạy")
            .set_description(format!(
                "{action} sẽ dừng tất cả agent đang chạy. Bạn muốn tiếp tục?"
            ))
            .set_buttons(MessageButtons::YesNo)
            .show()
            == MessageDialogResult::Yes
}

pub fn show_main<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(MAIN) else {
        return open(app);
    };
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

pub fn confine<'a, R: Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    builder
        .on_navigation(is_own_page)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
}

pub fn is_own_page(url: &Url) -> bool {
    url.scheme() == PAGE_SCHEME && url.host_str() == Some(PAGE_HOST)
}
