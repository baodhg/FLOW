use std::borrow::Cow;
use std::io::{Write, stdout};
use std::sync::Arc;

use flow_desk::window::{MAIN, PageInBrowser, on_page_started};
use serde_json::Value;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse};
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::webview::InvokeRequest;
use tauri::{AppHandle, Assets, Builder, Context, Manager, Runtime};

use crate::outbox::{Outbox, PageId};
use crate::server::Core;

const CODE_USED: &str = "code used";
const PAGE: &str = "/index.html";
const OWN_ADDRESS: &str = "tauri://localhost";
const FOLDER_COMMANDS: [&str; 2] = ["choose_folder", "choose_worktree_directory"];
const NOTICE: &str = "<!doctype html><meta charset=\"utf-8\"><title>FLOW</title><p>FLOW Desk is open in your browser. macOS asks its questions here.</p>";
const WIDTH: f64 = 480.0;
const HEIGHT: f64 = 120.0;

struct Notice<R: Runtime> {
    shipped: Box<dyn Assets<R>>,
}

impl<R: Runtime> Assets<R> for Notice<R> {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        if key.as_ref() == PAGE {
            Some(Cow::Borrowed(NOTICE.as_bytes()))
        } else {
            self.shipped.get(key)
        }
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        self.shipped.iter()
    }

    fn csp_hashes(&self, page: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        self.shipped.csp_hashes(page)
    }
}

struct Nothing;

impl<R: Runtime> Assets<R> for Nothing {
    fn get(&self, _: &AssetKey) -> Option<Cow<'_, [u8]>> {
        None
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }

    fn csp_hashes(&self, _: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}

pub fn in_browser<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.manage(PageInBrowser)
}

pub fn context<R: Runtime>() -> Context<R> {
    let mut context = flow_desk::context();
    let shipped = context.set_assets(Box::new(Nothing));
    context.set_assets(Box::new(Notice { shipped }));
    for window in &mut context.config_mut().app.windows {
        window.visible = false;
        window.focus = false;
        window.resizable = false;
        window.maximizable = false;
        window.width = WIDTH;
        window.height = HEIGHT;
        window.min_width = None;
        window.min_height = None;
    }
    context
}

pub fn policy<R: Runtime>(context: &mut Context<R>) -> Option<String> {
    let policy = context.config_mut().app.security.csp.as_ref()?.to_string();
    Some(policy.replace("ipc://localhost", "'self'"))
}

pub struct DeskPage<R: Runtime> {
    pub app: AppHandle<R>,
    pub outbox: Arc<Outbox>,
}

impl<R: Runtime> Core for DeskPage<R> {
    fn call(&self, page: PageId, command: String, input: Value, call: u32) {
        let (app, outbox) = (self.app.clone(), Arc::clone(&self.outbox));
        let key = self.app.invoke_key().to_owned();
        let sent = self.app.run_on_main_thread(move || {
            deliver(&app, outbox, key, command, input, page, call);
        });
        if let Err(error) = sent {
            self.outbox.answer(page, call, failure(&error.to_string()));
        }
    }

    fn code_used(&self) {
        if let Err(error) = writeln!(stdout(), "{CODE_USED}") {
            eprintln!("cannot report the used code: {error}");
        }
    }

    fn page_opened(&self) {
        on_page_started(&self.app);
    }

    fn page_left(&self) {
        flow_desk::on_window_destroyed(&self.app, MAIN);
    }
}

pub fn deliver<R: Runtime>(
    app: &AppHandle<R>,
    outbox: Arc<Outbox>,
    invoke_key: String,
    command: String,
    input: Value,
    page: PageId,
    call: u32,
) {
    if outbox.holder() != Some(page) {
        eprintln!("{command} did not run: the page that asked for it is gone");
        return;
    }
    let (Some(window), Ok(url)) = (app.get_webview_window(MAIN), OWN_ADDRESS.parse()) else {
        return outbox.answer(page, call, failure("FLOW is still starting"));
    };
    let asks_for_folder = FOLDER_COMMANDS.contains(&command.as_str());
    if asks_for_folder {
        come_forward(app);
    }
    let request = InvokeRequest {
        cmd: command,
        callback: CallbackFn(call),
        error: CallbackFn(call),
        url,
        body: InvokeBody::Json(input),
        headers: Default::default(),
        invoke_key,
    };
    let waiting = app.clone();
    window.as_ref().clone().on_message(
        request,
        Box::new(move |_, _, response, _, _| {
            if asks_for_folder {
                step_back(&waiting);
            }
            outbox.answer(page, call, response);
        }),
    );
}

pub fn come_forward<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    let _ = app.show();
    if let Err(error) = flow_desk::window::show_main(app) {
        eprintln!("cannot show the question window: {error}");
    }
}

pub fn step_back<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.hide();
    }
    #[cfg(target_os = "macos")]
    let _ = app.hide();
}

fn failure(message: &str) -> InvokeResponse {
    InvokeResponse::Err(tauri::ipc::InvokeError(Value::from(message)))
}
