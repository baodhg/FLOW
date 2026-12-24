use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use objc2_app_kit::{NSApplication, NSWindowAnimationBehavior, NSWindowButton};
use objc2_foundation::MainThreadMarker;
use tauri::{
    AppHandle, Manager, Rect, Runtime, TitleBarStyle, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::monitor::Monitor;
use crate::window::confine;

const LABEL: &str = "resources";
const TITLE: &str = "FLOW · Tài nguyên";
const WIDTH: f64 = 356.0;
const HEIGHT: f64 = 532.0;
const GAP: f64 = 6.0;
const SAME_CLICK: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Cpu,
    Memory,
    Network,
}

#[derive(Default)]
pub struct Panel {
    shown: Mutex<Option<Tab>>,
    closed: Mutex<Option<(Instant, Tab)>>,
}

impl Tab {
    fn page(self) -> &'static str {
        match self {
            Self::Cpu => "resources.html#cpu",
            Self::Memory => "resources.html#memory",
            Self::Network => "resources.html#network",
        }
    }
}

pub fn is_open<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window(LABEL).is_some()
}

pub fn close<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(LABEL)
        && let Err(error) = window.close()
    {
        eprintln!("cannot close the resource panel: {error}");
    }
}

pub fn toggle<R: Runtime>(
    app: &AppHandle<R>,
    anchor: Rect,
    tab_at: impl FnOnce(f64) -> Tab,
) -> tauri::Result<()> {
    let corner = anchor.position.to_physical::<f64>(1.0);
    let monitor = app.monitor_from_point(corner.x, corner.y)?;
    let scale = monitor.as_ref().map_or(1.0, |found| found.scale_factor());
    let tab = tab_at(scale);
    let panel = app.state::<Panel>();
    if is_open(app) {
        close(app);
        return Ok(());
    }
    let closed = *panel.closed.lock().unwrap_or_else(PoisonError::into_inner);
    if closes_on_click(closed, tab, Instant::now()) {
        return Ok(());
    }
    let position = anchor.position.to_logical::<f64>(scale);
    let size = anchor.size.to_logical::<f64>(scale);
    let screen = monitor.map(|found| {
        let left = found.position().to_logical::<f64>(scale).x;
        (left, left + found.size().to_logical::<f64>(scale).width)
    });
    let x = beside(position.x + size.width / 2.0, screen);
    *panel.shown.lock().unwrap_or_else(PoisonError::into_inner) = Some(tab);
    let window = confine(WebviewWindowBuilder::new(
        app,
        LABEL,
        WebviewUrl::App(tab.page().into()),
    ))
    .title(TITLE)
    .title_bar_style(TitleBarStyle::Overlay)
    .hidden_title(true)
    .inner_size(WIDTH, HEIGHT)
    .position(x, position.y + size.height + GAP)
    .resizable(false)
    .minimizable(false)
    .maximizable(false)
    .always_on_top(true)
    .visible(false)
    .build()?;
    follow(&window);
    dress();
    window.show()?;
    window.set_focus()
}

fn follow<R: Runtime>(window: &WebviewWindow<R>) {
    let app = window.app_handle().clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => close(&app),
        WindowEvent::Destroyed => {
            app.state::<Monitor>().forget_transfers();
            let panel = app.state::<Panel>();
            let tab = panel
                .shown
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            *panel.closed.lock().unwrap_or_else(PoisonError::into_inner) =
                tab.map(|tab| (Instant::now(), tab));
        }
        _ => {}
    });
}

fn dress() {
    let Some(thread) = MainThreadMarker::new() else {
        return;
    };
    for window in NSApplication::sharedApplication(thread).windows() {
        if window.title().to_string() != TITLE {
            continue;
        }
        window.setAnimationBehavior(NSWindowAnimationBehavior::UtilityWindow);
        for kind in [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ] {
            if let Some(button) = window.standardWindowButton(kind) {
                button.setHidden(true);
            }
        }
    }
}

fn closes_on_click(closed: Option<(Instant, Tab)>, tab: Tab, now: Instant) -> bool {
    closed.is_some_and(|(at, last)| last == tab && now.duration_since(at) < SAME_CLICK)
}

fn beside(center: f64, screen: Option<(f64, f64)>) -> f64 {
    let x = center - WIDTH / 2.0;
    match screen {
        Some((left, right)) => x.min(right - WIDTH - GAP).max(left + GAP),
        None => x,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bấm_lại_đúng_chỉ_số_đang_mở_thì_bảng_đóng_hẳn() {
        let now = Instant::now();
        let closed = Some((now, Tab::Cpu));
        let click = now + Duration::from_millis(120);
        assert!(closes_on_click(closed, Tab::Cpu, click));
        assert!(!closes_on_click(closed, Tab::Memory, click));
        assert!(!closes_on_click(closed, Tab::Cpu, now + SAME_CLICK));
        assert!(!closes_on_click(None, Tab::Cpu, now));
    }

    #[test]
    fn bảng_không_tràn_ra_ngoài_mép_màn_hình() {
        let screen = Some((0.0, 1512.0));
        assert_eq!(beside(800.0, screen), 622.0);
        assert_eq!(beside(1500.0, screen), 1512.0 - WIDTH - GAP);
        assert_eq!(beside(10.0, screen), GAP);
    }
}
