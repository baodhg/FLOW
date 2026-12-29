use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use flow_local::error::{Error, ErrorCode, Result};
#[cfg(target_os = "macos")]
use flow_quit::{Answer, InstallError, Termination};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use tauri::menu::{Menu, MenuEvent, MenuItem, MenuItemKind};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, Runtime, Url, WebviewWindowBuilder, WindowEvent};

use crate::agent_launch::Review;
use crate::agent_runtime::AgentRuntime;
use crate::language::Language;
use crate::terminals::Terminals;

pub const MAIN: &str = "main";
const PAGE_SCHEME: &str = "tauri";
const PAGE_HOST: &str = "localhost";
pub const QUIT: &str = "app-quit";

#[derive(Default)]
struct Question {
    is_open: bool,
    is_awaited: bool,
}

#[derive(Default)]
pub struct Departure {
    question: Mutex<Question>,
    is_agreed: AtomicBool,
}

impl Departure {
    pub fn begin(&self, is_awaited: bool) -> bool {
        let mut question = self.question();
        question.is_awaited |= is_awaited;
        !std::mem::replace(&mut question.is_open, true)
    }

    pub fn finish(&self) -> bool {
        std::mem::take(&mut *self.question()).is_awaited
    }

    fn agree(&self) {
        self.is_agreed.store(true, Ordering::Relaxed);
    }

    fn question(&self) -> MutexGuard<'_, Question> {
        self.question.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Leaving {
    Window,
    Desk,
}

impl Leaving {
    fn warning(self, language: Language) -> &'static str {
        match self {
            Self::Window => language.pick(
                "Closing the window stops every running agent.",
                "Đóng cửa sổ sẽ dừng tất cả agent đang chạy.",
            ),
            Self::Desk => language.pick(
                "Quitting FLOW stops every running agent.",
                "Thoát FLOW sẽ dừng tất cả agent đang chạy.",
            ),
        }
    }

    pub fn agreement(self, language: Language) -> &'static str {
        match self {
            Self::Window => language.pick("Stop and Close", "Dừng và đóng"),
            Self::Desk => language.pick("Stop and Quit", "Dừng và thoát"),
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
    ask(app, leaving, false);
}

#[cfg(target_os = "macos")]
pub fn answer_termination<R: Runtime>(app: &AppHandle<R>, termination: Termination) -> Answer {
    if !must_ask(app) {
        return Answer::Now;
    }
    match termination {
        Termination::Requested => {
            ask(app, Leaving::Desk, false);
            Answer::Cancel
        }
        Termination::SessionEnding => {
            ask(app, Leaving::Desk, true);
            Answer::Later
        }
    }
}

fn ask<R: Runtime>(app: &AppHandle<R>, leaving: Leaving, is_awaited: bool) {
    if !app.state::<Departure>().begin(is_awaited) {
        return;
    }
    if let Err(error) = show_main(app) {
        eprintln!("cannot show the FLOW window: {error}");
    }
    let language = Language::of(app);
    let question = stop_question(app, leaving, language);
    let app = app.clone();
    thread::spawn(move || {
        let is_agreed =
            question.show() == MessageDialogResult::Custom(leaving.agreement(language).into());
        if is_agreed {
            app.state::<AgentRuntime>().supervisor.stop_all();
        }
        if app.state::<Departure>().finish() {
            reply_to_system(&app, is_agreed);
        } else if is_agreed {
            leave(&app, leaving);
        }
    });
}

#[cfg(target_os = "macos")]
fn reply_to_system<R: Runtime>(app: &AppHandle<R>, is_agreed: bool) {
    if is_agreed {
        app.state::<Departure>().agree();
    }
    let sent = app.run_on_main_thread(move || {
        if !flow_quit::reply(is_agreed) {
            eprintln!("cannot answer the system: not on the main thread");
        }
    });
    if let Err(error) = sent {
        eprintln!("cannot answer the system: {error}");
    }
}

#[cfg(not(target_os = "macos"))]
fn reply_to_system<R: Runtime>(_: &AppHandle<R>, _: bool) {}

#[cfg(target_os = "macos")]
pub fn install_quit_question<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let installed = flow_quit::install(move |termination| answer_termination(&handle, termination));
    if let Err(error) = installed {
        eprintln!("cannot ask before the system quits FLOW: {error}");
        let warning = unprotected_warning(app, &error, Language::of(app));
        thread::spawn(move || warning.show());
    }
}

#[cfg(target_os = "macos")]
pub fn unprotected_warning<R: Runtime>(
    app: &AppHandle<R>,
    error: &InstallError,
    language: Language,
) -> MessageDialog {
    let warning = MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(language.pick("FLOW cannot ask when you quit from the Dock", "FLOW không hỏi được khi thoát từ Dock"))
        .set_description(language.pick(
            format!("Quitting from the Dock, logging out or shutting down stops running agents without asking. ⌘Q and closing the window still ask.\n\nCause: {error}"),
            format!("Thoát từ Dock, đăng xuất hoặc tắt máy sẽ dừng agent đang chạy mà không hỏi. ⌘Q và đóng cửa sổ vẫn hỏi.\n\nNguyên nhân: {error}"),
        ))
        .set_buttons(MessageButtons::OkCustom(language.pick("Got It", "Đã hiểu").into()));
    over_main(app, warning)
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
            app.state::<Departure>().agree();
            app.exit(0);
        }
    }
}

pub fn stop_question<R: Runtime>(
    app: &AppHandle<R>,
    leaving: Leaving,
    language: Language,
) -> MessageDialog {
    let question = MessageDialog::new()
        .set_title(language.pick("Agents are running", "Đang có agent chạy"))
        .set_description(leaving.warning(language))
        .set_buttons(MessageButtons::OkCancelCustom(
            leaving.agreement(language).into(),
            language.pick("Go Back", "Quay lại").into(),
        ));
    over_main(app, question)
}

type Ask<R> = dyn Fn(&AppHandle<R>, &dyn Review) -> bool + Send + Sync;

pub struct Confirmation<R: Runtime> {
    ask: Box<Ask<R>>,
    turn: Mutex<()>,
}

impl<R: Runtime> Confirmation<R> {
    pub fn by(ask: impl Fn(&AppHandle<R>, &dyn Review) -> bool + Send + Sync + 'static) -> Self {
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

    pub fn ask(&self, app: &AppHandle<R>, review: &dyn Review) -> bool {
        (self.ask)(app, review)
    }
}

pub fn ask_to_save<R: Runtime>(app: &AppHandle<R>, review: &dyn Review) -> bool {
    let language = Language::of(app);
    save_question(app, review, language).show()
        == MessageDialogResult::Custom(review.confirmation_label(language).into())
}

pub fn save_question<R: Runtime>(
    app: &AppHandle<R>,
    review: &dyn Review,
    language: Language,
) -> MessageDialog {
    let level = if review.is_unrestricted() {
        MessageLevel::Warning
    } else {
        MessageLevel::Info
    };
    let question = MessageDialog::new()
        .set_level(level)
        .set_title(review.title(language))
        .set_description(review.text(language))
        .set_buttons(MessageButtons::OkCancelCustom(
            language.pick("Cancel", "Huỷ").into(),
            review.confirmation_label(language).into(),
        ));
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
