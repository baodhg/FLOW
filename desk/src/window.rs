use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;

use flow_local::error::{Error, ErrorCode, Result};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use tauri::menu::{Menu, MenuEvent, MenuItem, MenuItemKind};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, Runtime, Url, WebviewWindowBuilder, WindowEvent};

use crate::agent_launch::LaunchReview;
use crate::agents::AgentRuntime;
use crate::terminals::Terminals;

pub const MAIN: &str = "main";
const PAGE_SCHEME: &str = "tauri";
const PAGE_HOST: &str = "localhost";
pub const QUIT: &str = "app-quit";
const GO_BACK: &str = "Quay lại";
const SAVE: &str = "Lưu";
const CANCEL: &str = "Huỷ";

#[derive(Default)]
pub struct Departure {
    is_asking: AtomicBool,
    is_agreed: AtomicBool,
}

#[derive(Clone, Copy, Debug)]
pub enum Leaving {
    Window,
    Desk,
}

impl Leaving {
    fn warning(self) -> &'static str {
        match self {
            Self::Window => "Đóng cửa sổ sẽ dừng tất cả agent đang chạy.",
            Self::Desk => "Thoát FLOW sẽ dừng tất cả agent đang chạy.",
        }
    }

    pub fn agreement(self) -> &'static str {
        match self {
            Self::Window => "Dừng và đóng",
            Self::Desk => "Dừng và thoát",
        }
    }
}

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
                ask_to_stop(&app, Leaving::Window);
            }
        });
    }
    Ok(())
}

pub fn must_ask<R: Runtime>(app: &AppHandle<R>) -> bool {
    !app.state::<Departure>().is_agreed.load(Ordering::Relaxed)
        && app.state::<AgentRuntime>().supervisor.has_running()
}

pub fn ask_to_stop<R: Runtime>(app: &AppHandle<R>, leaving: Leaving) {
    if app
        .state::<Departure>()
        .is_asking
        .swap(true, Ordering::Relaxed)
    {
        return;
    }
    if let Err(error) = show_main(app) {
        eprintln!("cannot show the FLOW window: {error}");
    }
    let question = stop_question(app, leaving);
    let app = app.clone();
    thread::spawn(move || {
        if question.show() == MessageDialogResult::Custom(leaving.agreement().into()) {
            leave(&app, leaving);
        }
        app.state::<Departure>()
            .is_asking
            .store(false, Ordering::Relaxed);
    });
}

pub fn leave<R: Runtime>(app: &AppHandle<R>, leaving: Leaving) {
    app.state::<AgentRuntime>().supervisor.stop_all();
    match leaving {
        Leaving::Window => {
            if let Some(window) = app.get_webview_window(MAIN)
                && let Err(error) = window.destroy()
            {
                eprintln!("cannot close the FLOW window: {error}");
            }
        }
        Leaving::Desk => {
            app.state::<Departure>()
                .is_agreed
                .store(true, Ordering::Relaxed);
            app.exit(0);
        }
    }
}

pub fn stop_question<R: Runtime>(app: &AppHandle<R>, leaving: Leaving) -> MessageDialog {
    let question = MessageDialog::new()
        .set_title("Đang có agent chạy")
        .set_description(leaving.warning())
        .set_buttons(MessageButtons::OkCancelCustom(
            leaving.agreement().into(),
            GO_BACK.into(),
        ));
    over_main(app, question)
}

type Ask<R> = dyn Fn(&AppHandle<R>, &LaunchReview) -> bool + Send + Sync;

pub struct Confirmation<R: Runtime> {
    ask: Box<Ask<R>>,
    turn: Mutex<()>,
}

impl<R: Runtime> Confirmation<R> {
    pub fn by(ask: impl Fn(&AppHandle<R>, &LaunchReview) -> bool + Send + Sync + 'static) -> Self {
        Self {
            ask: Box::new(ask),
            turn: Mutex::new(()),
        }
    }

    pub fn turn(&self) -> Result<MutexGuard<'_, ()>> {
        self.turn.try_lock().map_err(|_| {
            Error::new(
                ErrorCode::InvalidArgument,
                "another change is still waiting for confirmation",
            )
        })
    }

    pub fn ask(&self, app: &AppHandle<R>, review: &LaunchReview) -> bool {
        (self.ask)(app, review)
    }
}

pub fn ask_to_save<R: Runtime>(app: &AppHandle<R>, review: &LaunchReview) -> bool {
    save_question(app, review).show() == MessageDialogResult::Custom(SAVE.into())
}

pub fn save_question<R: Runtime>(app: &AppHandle<R>, review: &LaunchReview) -> MessageDialog {
    let level = if review.is_unrestricted() {
        MessageLevel::Warning
    } else {
        MessageLevel::Info
    };
    let question = MessageDialog::new()
        .set_level(level)
        .set_title(review.title())
        .set_description(review.to_string())
        .set_buttons(MessageButtons::OkCancelCustom(CANCEL.into(), SAVE.into()));
    over_main(app, question)
}

fn over_main<R: Runtime>(app: &AppHandle<R>, question: MessageDialog) -> MessageDialog {
    match app.get_webview_window(MAIN) {
        Some(window) => question.set_parent(&window),
        None => question,
    }
}

pub fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    if cfg!(target_os = "macos")
        && let Some(MenuItemKind::Submenu(application)) = menu.items()?.into_iter().next()
        && let Some(terminate) = application.items()?.last()
    {
        application.remove(terminate)?;
        let title = format!("Quit {}", app.package_info().name);
        application.append(&MenuItem::with_id(
            app,
            QUIT,
            title,
            true,
            Some("CmdOrCtrl+Q"),
        )?)?;
    }
    Ok(menu)
}

pub fn on_menu<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    if event.id() == QUIT {
        app.exit(0);
    }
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
