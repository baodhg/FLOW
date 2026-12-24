use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Runtime, Url, WebviewWindowBuilder};

const PAGE_SCHEME: &str = "tauri";
const PAGE_HOST: &str = "localhost";

pub fn open<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app, config)?
            .on_navigation(is_own_page)
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .on_download(|_, _| false)
            .build()?;
    }
    Ok(())
}

pub fn is_own_page(url: &Url) -> bool {
    url.scheme() == PAGE_SCHEME && url.host_str() == Some(PAGE_HOST)
}
