use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Runtime, Url, WebviewWindowBuilder};

const MAIN: &str = "main";
const PAGE_SCHEME: &str = "tauri";
const PAGE_HOST: &str = "localhost";

pub fn open<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        confine(WebviewWindowBuilder::from_config(app, config)?).build()?;
    }
    Ok(())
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
