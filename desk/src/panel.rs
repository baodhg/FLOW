use std::sync::Mutex;
use std::time::{Duration, Instant};

use flow_local::error::{Error, ErrorCode};
use objc2_app_kit::{
    NSApplication, NSWindowAnimationBehavior, NSWindowButton, NSWindowCollectionBehavior,
};
use objc2_foundation::MainThreadMarker;
use serde_json::{Map, Value};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Rect, Runtime, TitleBarStyle, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::answer::{Answer, answer};
use crate::language::Language;
use crate::menu_bar::{self, Tab};
use crate::monitor::{Monitor, held};
use crate::settings::SettingsFile;
use crate::window::confine;

const LABEL: &str = "resources";
const TITLES: [&str; 2] = ["FLOW · Resources", "FLOW · Tài nguyên"];
const WIDTH: f64 = 356.0;
const HEIGHT: f64 = 488.0;
const LOWEST: f64 = 200.0;
const GAP: f64 = 6.0;
const SAME_CLICK: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Panel {
    shown: Mutex<Option<Tab>>,
    closed: Mutex<Option<(Instant, Tab)>>,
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

#[tauri::command]
pub fn close_resources<R: Runtime>(app: AppHandle<R>) {
    close(&app);
}

#[tauri::command]
pub fn fit_resources<R: Runtime>(height: f64, app: AppHandle<R>) -> Answer<()> {
    answer("fit_resources", |_| {
        let Some(window) = app.get_webview_window(LABEL) else {
            return Ok(());
        };
        fit(&window, height).map_err(|error| {
            Error::new(
                ErrorCode::Internal,
                format!("cannot resize the resource panel: {error}"),
            )
        })
    })
}

fn fit<R: Runtime>(window: &WebviewWindow<R>, height: f64) -> tauri::Result<()> {
    let room = window.current_monitor()?.map_or(HEIGHT, |screen| {
        let scale = screen.scale_factor();
        let bottom = screen.position().to_logical::<f64>(scale).y
            + screen.size().to_logical::<f64>(scale).height;
        let top = window
            .outer_position()
            .map_or(0.0, |place| place.to_logical::<f64>(scale).y);
        bottom - top - GAP
    });
    window.set_size(LogicalSize::new(WIDTH, fitting(height, room)))
}

fn fitting(height: f64, room: f64) -> f64 {
    if height.is_finite() {
        height.ceil().min(room).max(LOWEST)
    } else {
        HEIGHT
    }
}

pub fn toggle<R: Runtime>(app: &AppHandle<R>, anchor: Rect, tab: Tab) -> tauri::Result<()> {
    let panel = app.state::<Panel>();
    let place = place(app, anchor)?;
    let shown = *held(&panel.shown);
    if let (Some(window), Some(shown)) = (app.get_webview_window(LABEL), shown) {
        if shown == tab {
            close(app);
            return Ok(());
        }
        window.eval(format!("location.hash = \"{}\"", tab.name()))?;
        window.set_position(place)?;
        *held(&panel.shown) = Some(tab);
        menu_bar::highlight(app, shown, false);
        menu_bar::highlight(app, tab, true);
        return window.set_focus();
    }
    if closes_on_click(*held(&panel.closed), tab, Instant::now()) {
        return Ok(());
    }
    *held(&panel.shown) = Some(tab);
    let look = app
        .state::<SettingsFile>()
        .interface()
        .unwrap_or_else(|error| {
            eprintln!("cannot read the look for the resource panel: {error}");
            Map::new()
        });
    let window = confine(WebviewWindowBuilder::new(
        app,
        LABEL,
        WebviewUrl::App(page(tab, &look).into()),
    ))
    .title(Language::chosen_in(&look).pick(TITLES[0], TITLES[1]))
    .title_bar_style(TitleBarStyle::Overlay)
    .hidden_title(true)
    .inner_size(WIDTH, HEIGHT)
    .position(place.x, place.y)
    .resizable(false)
    .minimizable(false)
    .maximizable(false)
    .always_on_top(true)
    .visible(false)
    .build()?;
    follow(&window);
    dress();
    window.show()?;
    window.set_position(place)?;
    menu_bar::highlight(app, tab, true);
    window.set_focus()
}

fn page(tab: Tab, look: &Map<String, Value>) -> String {
    let chosen = |name: &str| look.get("settings")?.get(name)?.as_str();
    let mut query = Vec::new();
    if let Some(theme @ ("dark" | "light")) = chosen("appearance.theme") {
        query.push(format!("theme={theme}"));
    }
    if chosen("appearance.motion") == Some("reduce") {
        query.push("motion=reduce".to_owned());
    }
    if Language::chosen_in(look) == Language::Vietnamese {
        query.push("language=vi".to_owned());
    }
    let mark = if query.is_empty() { "" } else { "?" };
    format!("resources.html{mark}{}#{}", query.join("&"), tab.name())
}

fn place<R: Runtime>(app: &AppHandle<R>, anchor: Rect) -> tauri::Result<LogicalPosition<f64>> {
    let corner = anchor.position.to_physical::<f64>(1.0);
    let monitor = app.available_monitors()?.into_iter().find(|screen| {
        let (at, size) = (screen.position(), screen.size());
        holds(
            (f64::from(at.x), f64::from(at.y)),
            (f64::from(size.width), f64::from(size.height)),
            (corner.x, corner.y),
        )
    });
    let scale = monitor.as_ref().map_or(1.0, |found| found.scale_factor());
    let position = anchor.position.to_logical::<f64>(scale);
    let size = anchor.size.to_logical::<f64>(scale);
    let screen = monitor.map(|found| {
        let left = found.position().to_logical::<f64>(scale).x;
        (left, left + found.size().to_logical::<f64>(scale).width)
    });
    Ok(LogicalPosition::new(
        beside(position.x + size.width / 2.0, screen),
        position.y + size.height + GAP,
    ))
}

fn holds(at: (f64, f64), size: (f64, f64), point: (f64, f64)) -> bool {
    (at.0..at.0 + size.0).contains(&point.0) && (at.1..at.1 + size.1).contains(&point.1)
}

fn follow<R: Runtime>(window: &WebviewWindow<R>) {
    let app = window.app_handle().clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => close(&app),
        WindowEvent::Destroyed => {
            app.state::<Monitor>().forget_transfers();
            let panel = app.state::<Panel>();
            let tab = held(&panel.shown).take();
            if let Some(tab) = tab {
                menu_bar::highlight(&app, tab, false);
            }
            *held(&panel.closed) = tab.map(|tab| (Instant::now(), tab));
        }
        _ => {}
    });
}

fn dress() {
    let Some(thread) = MainThreadMarker::new() else {
        return;
    };
    for window in NSApplication::sharedApplication(thread).windows() {
        if !TITLES.contains(&window.title().to_string().as_str()) {
            continue;
        }
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::MoveToActiveSpace
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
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
    use serde_json::json;

    use super::*;

    #[test]
    fn bảng_theo_nền_và_chuyển_động_đã_chọn_và_bỏ_giá_trị_lạ() {
        let page_for = |settings: Value| {
            let look = Map::from_iter([("settings".to_owned(), settings)]);
            page(Tab::Memory, &look)
        };
        assert_eq!(page(Tab::Cpu, &Map::new()), "resources.html#cpu");
        assert_eq!(
            page_for(json!({ "appearance.theme": "light", "appearance.motion": "reduce" })),
            "resources.html?theme=light&motion=reduce#memory"
        );
        assert_eq!(
            page_for(json!({ "appearance.theme": "x&y#z", "appearance.motion": 1 })),
            "resources.html#memory"
        );
    }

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
    fn mục_ở_nửa_phải_màn_hình_hai_điểm_ảnh_vẫn_tìm_ra_màn_hình() {
        let size = (3024.0, 1964.0);
        assert!(holds((0.0, 0.0), size, (1602.0, 0.0)));
        assert!(!holds((0.0, 0.0), size, (3024.0, 0.0)));
        assert!(holds((-1920.0, 0.0), (1920.0, 1080.0), (-5.0, 0.0)));
    }

    #[test]
    fn bảng_cao_theo_nội_dung_nhưng_không_vượt_màn_hình() {
        assert_eq!(fitting(612.3, 900.0), 613.0);
        assert_eq!(fitting(1400.0, 900.0), 900.0);
        assert_eq!(fitting(20.0, 900.0), LOWEST);
        assert_eq!(fitting(f64::NAN, 900.0), HEIGHT);
    }

    #[test]
    fn bảng_không_tràn_ra_ngoài_mép_màn_hình() {
        let screen = Some((0.0, 1512.0));
        assert_eq!(beside(800.0, screen), 622.0);
        assert_eq!(beside(1500.0, screen), 1512.0 - WIDTH - GAP);
        assert_eq!(beside(10.0, screen), GAP);
    }

    #[test]
    fn bảng_mở_theo_nền_và_ngôn_ngữ_đã_chọn() {
        let look = |settings: Value| Map::from_iter([("settings".to_owned(), settings)]);
        assert_eq!(page(Tab::Cpu, &Map::new()), "resources.html#cpu");
        assert_eq!(
            page(
                Tab::Memory,
                &look(
                    serde_json::json!({ "appearance.theme": "dark", "appearance.language": "vi" })
                )
            ),
            "resources.html?theme=dark&language=vi#memory"
        );
        let unknown = look(serde_json::json!({ "appearance.language": "fr" }));
        assert_eq!(page(Tab::Cpu, &unknown), "resources.html#cpu");
    }
}
