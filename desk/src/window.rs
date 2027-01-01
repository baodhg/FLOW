use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use flow_local::error::{Error, ErrorCode, Result};
#[cfg(target_os = "macos")]
use flow_quit::{Answer, InstallError, Termination};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use tauri::menu::{Menu, MenuEvent, MenuItem, MenuItemKind};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, Runtime, Url, WebviewWindowBuilder};

use crate::agent_launch::Review;
use crate::agent_runtime::{AgentRuntime, NotRestored};
use crate::language::Language;
use crate::terminals::Terminals;

pub const MAIN: &str = "main";
const PAGE_SCHEME: &str = "tauri";
const PAGE_HOST: &str = "localhost";
pub const QUIT: &str = "app-quit";
pub const STOP_ALL: &str = "app-stop-all";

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
    Waiting,
    Everything,
    Login,
}

impl Leaving {
    fn title(self, language: Language) -> &'static str {
        match self {
            Self::Waiting => language.pick("Some agents have not started", "Có agent chưa bắt đầu"),
            Self::Everything => language.pick("Stop everything and quit?", "Dừng tất cả và thoát?"),
            Self::Login => language.pick("Agents are running", "Đang có agent chạy"),
        }
    }

    fn warning(self, language: Language) -> &'static str {
        match self {
            Self::Waiting => language.pick(
                "Quitting FLOW cancels agents that are queued or waiting for setup, and stops worktree archives. Running agents continue.",
                "Thoát FLOW sẽ huỷ agent đang xếp hàng hoặc chờ setup, và dừng lệnh archive của worktree. Agent đang chạy vẫn chạy tiếp.",
            ),
            Self::Everything => language.pick(
                "This stops every running agent and terminal.",
                "Tất cả agent và terminal đang chạy sẽ dừng.",
            ),
            Self::Login => language.pick(
                "Logging out, restarting or shutting down stops every running agent.",
                "Đăng xuất, khởi động lại hoặc tắt máy sẽ dừng tất cả agent đang chạy.",
            ),
        }
    }

    pub fn agreement(self, language: Language) -> &'static str {
        match self {
            Self::Waiting => language.pick("Cancel Them and Quit", "Huỷ và thoát"),
            Self::Everything => language.pick("Stop and Quit", "Dừng và thoát"),
            Self::Login => language.pick("Stop Agents", "Dừng agent"),
        }
    }
}

pub fn open<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        confine(WebviewWindowBuilder::from_config(app, config)?)
            .on_page_load(|window, page| {
                if page.event() == PageLoadEvent::Started {
                    on_window_loading(window.app_handle());
                }
            })
            .build()?;
    }
    Ok(())
}

pub struct PageInBrowser;

pub fn on_window_loading<R: Runtime>(app: &AppHandle<R>) {
    if app.try_state::<PageInBrowser>().is_none() {
        on_page_started(app);
    }
}

pub fn on_page_started<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Terminals>().leave_page();
}

pub fn must_ask<R: Runtime>(app: &AppHandle<R>) -> bool {
    !has_agreed(app) && app.state::<AgentRuntime>().supervisor.is_waiting()
}

fn has_agreed<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<Departure>().is_agreed.load(Ordering::Relaxed)
}

pub fn ask_to_quit<R: Runtime>(app: &AppHandle<R>) {
    ask(app, Leaving::Waiting, false);
}

#[cfg(target_os = "macos")]
pub fn answer_termination<R: Runtime>(app: &AppHandle<R>, termination: Termination) -> Answer {
    match termination {
        Termination::Requested if must_ask(app) => {
            ask_to_quit(app);
            Answer::Cancel
        }
        Termination::SessionEnding if must_stop_agents(app) => {
            ask(app, Leaving::Login, true);
            Answer::Later
        }
        _ => Answer::Now,
    }
}

#[cfg(target_os = "macos")]
fn must_stop_agents<R: Runtime>(app: &AppHandle<R>) -> bool {
    !has_agreed(app) && app.state::<AgentRuntime>().supervisor.has_running()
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
            stop(&app, leaving);
        }
        if app.state::<Departure>().finish() {
            answer_system(&app, is_agreed);
        } else if is_agreed {
            quit(&app);
        }
    });
}

#[cfg(target_os = "macos")]
fn answer_system<R: Runtime>(app: &AppHandle<R>, is_agreed: bool) {
    if is_agreed && must_stop_agents(app) {
        ask(app, Leaving::Login, true);
    } else {
        reply_to_system(app, is_agreed);
    }
}

#[cfg(not(target_os = "macos"))]
fn answer_system<R: Runtime>(_: &AppHandle<R>, _: bool) {}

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
        .set_title(language.pick("FLOW cannot ask before you log out", "FLOW không hỏi được trước khi đăng xuất"))
        .set_description(language.pick(
            format!("Logging out, restarting or shutting down stops running agents without asking. Quitting from the Dock cancels agents that have not started without asking; ⌘Q still asks.\n\nCause: {error}"),
            format!("Đăng xuất, khởi động lại hoặc tắt máy sẽ dừng agent đang chạy mà không hỏi. Thoát từ Dock sẽ huỷ agent chưa bắt đầu mà không hỏi; ⌘Q vẫn hỏi.\n\nNguyên nhân: {error}"),
        ))
        .set_buttons(MessageButtons::OkCustom(language.pick("Got It", "Đã hiểu").into()));
    over_main(app, warning)
}

pub fn stop<R: Runtime>(app: &AppHandle<R>, leaving: Leaving) {
    let agents = app.state::<AgentRuntime>();
    match leaving {
        Leaving::Waiting => agents.supervisor.stop_waiting(),
        Leaving::Login => agents.supervisor.stop_all(),
        Leaving::Everything => {
            agents.supervisor.stop_all();
            if let Err(error) = app.state::<Terminals>().close_all() {
                eprintln!("error: {error}");
            }
        }
    }
}

fn quit<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Departure>().agree();
    app.exit(0);
}

pub fn report_unread_sessions<R: Runtime>(app: &AppHandle<R>, missing: &NotRestored) {
    let language = Language::of(app);
    let Some(warning) = missing_sessions(missing, language) else {
        return;
    };
    let warning = MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(language.pick(
            "Some sessions could not be restored",
            "Có phiên không khôi phục được",
        ))
        .set_description(warning)
        .set_buttons(MessageButtons::OkCustom(
            language.pick("Got It", "Đã hiểu").into(),
        ));
    let warning = over_main(app, warning);
    thread::spawn(move || warning.show());
}

fn missing_sessions(missing: &NotRestored, language: Language) -> Option<String> {
    let ended = missing.has_ended.then(|| {
        language.pick(
            "FLOW Agents stopped while FLOW was closed, so the agents and terminals in it have ended. Logging out or another program can stop it.",
            "FLOW Agents đã dừng lúc FLOW đang đóng, nên agent và terminal trong đó đã kết thúc. Đăng xuất hoặc chương trình khác có thể dừng nó.",
        )
        .to_owned()
    });
    let unread = (!missing.failures.is_empty()).then(|| {
        let causes = missing.failures.join("\n");
        language.pick(
            format!("They may still be running without a tab in FLOW.\n\nCause: {causes}"),
            format!("Các phiên này có thể vẫn đang chạy mà không có tab trong FLOW.\n\nNguyên nhân: {causes}"),
        )
    });
    let parts: Vec<_> = ended.into_iter().chain(unread).collect();
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

pub fn stop_question<R: Runtime>(
    app: &AppHandle<R>,
    leaving: Leaving,
    language: Language,
) -> MessageDialog {
    let question = MessageDialog::new()
        .set_title(leaving.title(language))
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
        application.append(&MenuItem::with_id(
            app,
            STOP_ALL,
            "Stop All Agents and Quit",
            true,
            Some("CmdOrCtrl+Alt+Q"),
        )?)?;
    }
    Ok(menu)
}

pub fn on_menu<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    if event.id() == QUIT {
        app.exit(0);
    } else if event.id() == STOP_ALL {
        ask(app, Leaving::Everything, false);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phiên_đã_kết_thúc_khác_với_phiên_không_đọc_được() {
        let missing = |has_ended, failures: &[&str]| {
            let failures = failures.iter().map(ToString::to_string).collect();
            let missing = NotRestored {
                failures,
                has_ended,
            };
            missing_sessions(&missing, Language::English)
        };
        assert_eq!(missing(false, &[]), None);
        let ended = missing(true, &[]).unwrap();
        assert!(ended.contains("have ended") && !ended.contains("still be running"));
        let unread = missing(false, &["cannot read x"]).unwrap();
        assert!(unread.contains("still be running") && unread.contains("cannot read x"));
        assert_eq!(
            missing(true, &["cannot read x"]).unwrap(),
            format!("{ended}\n\n{unread}")
        );
    }
}
