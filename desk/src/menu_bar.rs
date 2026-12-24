use std::cell::RefCell;

use flow_local::monitor::{Pressure, Sample};
use objc2::rc::Retained;
use objc2::{AllocAnyThread, MainThreadOnly};
use objc2_app_kit::{NSColor, NSFont, NSImage, NSTextAlignment, NSTextField, NSView};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Runtime};

use crate::panel::{self, Tab};
use crate::window;

const CPU_WIDTH: f64 = 40.0;
const MEMORY_WIDTH: f64 = 50.0;
const NETWORK_WIDTH: f64 = 70.0;
const WIDTH: f64 = CPU_WIDTH + MEMORY_WIDTH + NETWORK_WIDTH;
const HEIGHT: f64 = 22.0;
const BOLD: f64 = 0.4;
const MEDIUM: f64 = 0.23;
const OPEN: &str = "open";
const QUIT: &str = "quit";

thread_local! {
    static SHOWN: RefCell<Option<Reading>> = const { RefCell::new(None) };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub cpu: String,
    pub memory: String,
    pub is_tight: bool,
    pub sent: String,
    pub received: String,
}

impl Reading {
    fn unknown() -> Self {
        Self {
            cpu: "—".into(),
            memory: "—".into(),
            is_tight: false,
            sent: "— ↑".into(),
            received: "— ↓".into(),
        }
    }

    pub fn new(sample: &Sample, pressure: Option<Pressure>) -> Self {
        let percent =
            |value: Option<f64>| value.map_or_else(|| "—".into(), |value| format!("{value:.0}%"));
        let rate = |value: Option<f64>| value.map_or_else(|| "—".into(), speed);
        Self {
            cpu: percent(
                sample
                    .cpu
                    .as_ref()
                    .map(|cpu| f64::from(cpu.user + cpu.system)),
            ),
            memory: percent(
                sample
                    .memory
                    .as_ref()
                    .filter(|memory| memory.total > 0)
                    .map(|memory| 100.0 * memory.used as f64 / memory.total as f64),
            ),
            is_tight: matches!(pressure, Some(Pressure::Warning | Pressure::Critical)),
            sent: format!("{} ↑", rate(sample.network.map(|network| network.sent))),
            received: format!("{} ↓", rate(sample.network.map(|network| network.received))),
        }
    }
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<TrayIcon<R>> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, OPEN, "Mở FLOW", true, None::<&str>)?,
            &MenuItem::with_id(app, QUIT, "Thoát FLOW", true, None::<&str>)?,
        ],
    )?;
    let tray = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => {
                if let Err(error) = window::show_main(app) {
                    eprintln!("cannot open the FLOW window: {error}");
                }
            }
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                position,
                ..
            } = event
                && let Err(error) = panel::toggle(tray.app_handle(), rect, |scale| {
                    let left = rect.position.to_logical::<f64>(scale).x;
                    let width = rect.size.to_logical::<f64>(scale).width;
                    tab_at(position.to_logical::<f64>(scale).x - left, width)
                })
            {
                eprintln!("cannot open the resource panel: {error}");
            }
        })
        .build(app)?;
    show(&tray, Reading::unknown())?;
    Ok(tray)
}

pub fn show<R: Runtime>(tray: &TrayIcon<R>, reading: Reading) -> tauri::Result<()> {
    tray.with_inner_tray_icon(move |tray| {
        if SHOWN.with_borrow(|shown| shown.as_ref() == Some(&reading)) {
            return;
        }
        let (Some(thread), Some(item)) = (MainThreadMarker::new(), tray.ns_status_item()) else {
            return;
        };
        let Some(button) = item.button(thread) else {
            return;
        };
        button.setImage(draw(&reading, thread).as_deref());
        SHOWN.with_borrow_mut(|shown| *shown = Some(reading));
    })?;
    tray.set_title(Some(""))
}

fn tab_at(x: f64, width: f64) -> Tab {
    let x = x - (width - WIDTH) / 2.0;
    if x < CPU_WIDTH {
        Tab::Cpu
    } else if x < CPU_WIDTH + MEMORY_WIDTH {
        Tab::Memory
    } else {
        Tab::Network
    }
}

fn draw(reading: &Reading, thread: MainThreadMarker) -> Option<Retained<NSImage>> {
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, HEIGHT));
    let canvas = NSView::initWithFrame(NSView::alloc(thread), frame);
    let memory = CPU_WIDTH;
    let network = CPU_WIDTH + MEMORY_WIDTH;
    let write = |text: &str, x: f64, y: f64, width: f64, size: f64, weight: f64| {
        let field = NSTextField::labelWithString(&NSString::from_str(text), thread);
        field.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            size, weight,
        )));
        field.setTextColor(Some(&NSColor::blackColor()));
        field.setFrame(NSRect::new(
            NSPoint::new(x, y),
            NSSize::new(width, size + 4.0),
        ));
        canvas.addSubview(&field);
        field
    };
    write("CPU", 0.0, 10.0, CPU_WIDTH, 8.5, BOLD);
    write(&reading.cpu, 0.0, -1.0, CPU_WIDTH, 11.5, BOLD);
    write("RAM", memory, 10.0, MEMORY_WIDTH, 8.5, BOLD);
    write(&reading.memory, memory, -1.0, MEMORY_WIDTH, 11.5, BOLD);
    if reading.is_tight {
        write("▲", memory + 26.0, 9.0, 14.0, 8.5, BOLD);
    }
    for (text, y) in [(&reading.sent, 9.5), (&reading.received, -1.0)] {
        write(text, network, y, NETWORK_WIDTH, 9.5, MEDIUM).setAlignment(NSTextAlignment::Right);
    }
    let image = NSImage::initWithData(NSImage::alloc(), &canvas.dataWithPDFInsideRect(frame))?;
    image.setTemplate(true);
    Some(image)
}

fn speed(bytes: f64) -> String {
    if bytes < 999_500.0 {
        format!("{:.0} KB/s", bytes / 1e3)
    } else if bytes < 9_950_000.0 {
        format!("{:.1} MB/s", bytes / 1e6).replace('.', ",")
    } else {
        format!("{:.0} MB/s", bytes / 1e6)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use flow_local::monitor::{Cpu, MemoryUse, Rates};

    use super::*;

    #[test]
    fn hiện_gạch_ngang_khi_không_đọc_được_số_đo() {
        let sample = Sample {
            at: Instant::now(),
            cpu: None,
            memory: None,
            network: None,
        };
        let reading = Reading::new(&sample, None);
        assert_eq!((reading.cpu.as_str(), reading.memory.as_str()), ("—", "—"));
        assert_eq!(reading.sent, "— ↑");
        assert!(!reading.is_tight);
    }

    #[test]
    fn thanh_menu_ghi_đúng_số_đo_và_mức_áp_lực() {
        let sample = Sample {
            at: Instant::now(),
            cpu: Some(Cpu {
                user: 22.4,
                system: 15.6,
                cores: Vec::new(),
            }),
            memory: Some(MemoryUse {
                total: 200,
                used: 166,
                app: 66,
                wired: 50,
                compressed: 50,
                swap: None,
            }),
            network: Some(Rates {
                received: 1_540_000.0,
                sent: 24_310.0,
            }),
        };
        let reading = Reading::new(&sample, Some(Pressure::Warning));
        assert_eq!(
            (reading.cpu.as_str(), reading.memory.as_str()),
            ("38%", "83%")
        );
        assert_eq!(reading.sent, "24 KB/s ↑");
        assert_eq!(reading.received, "1,5 MB/s ↓");
        assert!(reading.is_tight);
    }

    #[test]
    fn bấm_vào_chỉ_số_nào_thì_mở_đúng_mục_đó() {
        for (x, tab) in [
            (3.0, Tab::Cpu),
            (44.0, Tab::Cpu),
            (54.0, Tab::Memory),
            (94.0, Tab::Memory),
            (104.0, Tab::Network),
            (175.0, Tab::Network),
        ] {
            assert_eq!(tab_at(x, WIDTH + 18.0), tab);
        }
    }
}
