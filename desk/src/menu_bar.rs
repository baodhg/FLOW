use std::cell::RefCell;
use std::collections::HashMap;

use flow_local::monitor::{Pressure, Rates, Sample, Volume};
use objc2::rc::Retained;
use objc2::{AllocAnyThread, MainThreadOnly};
use objc2_app_kit::{
    NSBox, NSBoxType, NSColor, NSFont, NSImage, NSTextAlignment, NSTextField, NSView,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Rect, Runtime};

use crate::language::Language;
use crate::window;

const HEIGHT: f64 = 22.0;
const DENSITY: f64 = 2.0;
const INSET: f64 = 4.0;
const CORNER: f64 = 5.0;
const OPEN_SHADE: f64 = 0.22;
const BOLD: f64 = 0.4;
const MEDIUM: f64 = 0.23;
const OPEN: &str = "open";
const QUIT: &str = "quit";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Cpu,
    Memory,
    Disk,
    Network,
}

impl Tab {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Memory => "memory",
            Self::Disk => "disk",
            Self::Network => "network",
        }
    }
}

pub type OnClick<R> = fn(&AppHandle<R>, Rect, Tab) -> tauri::Result<()>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Face {
    Usage {
        label: &'static str,
        value: String,
        is_tight: bool,
    },
    Traffic {
        sent: String,
        received: String,
    },
}

#[derive(Default, Clone)]
struct Look {
    face: Option<Face>,
    is_open: bool,
}

thread_local! {
    static LOOKS: RefCell<HashMap<Tab, Look>> = RefCell::default();
}

pub type Faces = [(Tab, Face); 4];

pub struct MenuBar<R: Runtime> {
    items: Vec<(Tab, TrayIcon<R>, Option<Face>)>,
}

pub fn unknown() -> Faces {
    faces(None, None, None, None, None)
}

pub fn read(sample: &Sample, volume: Option<Volume>, pressure: Option<Pressure>) -> Faces {
    faces(
        sample
            .cpu
            .as_ref()
            .map(|cpu| f64::from(cpu.user + cpu.system)),
        sample
            .memory
            .as_ref()
            .filter(|memory| memory.total > 0)
            .map(|memory| 100.0 * memory.used as f64 / memory.total as f64),
        volume.filter(|volume| volume.total > 0).map(|volume| {
            100.0 * volume.total.saturating_sub(volume.free) as f64 / volume.total as f64
        }),
        sample.network,
        pressure,
    )
}

fn faces(
    cpu: Option<f64>,
    memory: Option<f64>,
    disk: Option<f64>,
    network: Option<Rates>,
    pressure: Option<Pressure>,
) -> Faces {
    let percent =
        |value: Option<f64>| value.map_or_else(|| "—".into(), |value| format!("{value:.0}%"));
    let rate = |value: Option<f64>| value.map_or_else(|| "—".into(), speed);
    [
        (
            Tab::Cpu,
            Face::Usage {
                label: "CPU",
                value: percent(cpu),
                is_tight: false,
            },
        ),
        (
            Tab::Memory,
            Face::Usage {
                label: "RAM",
                value: percent(memory),
                is_tight: matches!(pressure, Some(Pressure::Warning | Pressure::Critical)),
            },
        ),
        (
            Tab::Disk,
            Face::Usage {
                label: "SSD",
                value: percent(disk),
                is_tight: false,
            },
        ),
        (
            Tab::Network,
            Face::Traffic {
                sent: format!("{} ↑", rate(network.map(|network| network.sent))),
                received: format!("{} ↓", rate(network.map(|network| network.received))),
            },
        ),
    ]
}

struct Choices<R: Runtime> {
    open: MenuItem<R>,
    quit: MenuItem<R>,
}

fn choices(language: Language) -> [&'static str; 2] {
    [
        language.pick("Open FLOW", "Mở FLOW"),
        language.pick("Quit FLOW", "Thoát FLOW"),
    ]
}

pub fn translate<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let Some(shown) = app.try_state::<Choices<R>>() else {
        return Ok(());
    };
    let [open, quit] = choices(Language::of(app));
    shown.open.set_text(open)?;
    shown.quit.set_text(quit)
}

impl<R: Runtime> MenuBar<R> {
    pub fn build(app: &AppHandle<R>, on_click: OnClick<R>) -> tauri::Result<Self> {
        let [open, quit] = choices(Language::of(app));
        let open = MenuItem::with_id(app, OPEN, open, true, None::<&str>)?;
        let quit = MenuItem::with_id(app, QUIT, quit, true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &quit])?;
        app.manage(Choices { open, quit });
        app.on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => {
                if let Err(error) = window::show_main(app) {
                    eprintln!("cannot open the FLOW window: {error}");
                }
            }
            QUIT => app.exit(0),
            _ => {}
        });
        let mut items = Vec::new();
        for (tab, _) in unknown().into_iter().rev() {
            items.push((tab, add(app, &menu, tab, on_click)?, None));
        }
        let mut bar = Self { items };
        bar.show(unknown())?;
        Ok(bar)
    }

    pub fn show(&mut self, faces: Faces) -> tauri::Result<()> {
        for (tab, face) in faces {
            for (_, tray, shown) in self.items.iter_mut().filter(|item| item.0 == tab) {
                if shown.as_ref() != Some(&face) {
                    let next = face.clone();
                    paint(tray, tab, move |look| look.face = Some(next))?;
                    *shown = Some(face.clone());
                }
            }
        }
        Ok(())
    }
}

pub fn highlight<R: Runtime>(app: &AppHandle<R>, tab: Tab, is_open: bool) {
    if let Some(tray) = app.tray_by_id(id(tab))
        && let Err(error) = paint(&tray, tab, move |look| look.is_open = is_open)
    {
        eprintln!("cannot highlight the menu bar item: {error}");
    }
}

fn id(tab: Tab) -> &'static str {
    match tab {
        Tab::Cpu => "flow-cpu",
        Tab::Memory => "flow-memory",
        Tab::Disk => "flow-disk",
        Tab::Network => "flow-network",
    }
}

fn add<R: Runtime>(
    app: &AppHandle<R>,
    menu: &Menu<R>,
    tab: Tab,
    on_click: OnClick<R>,
) -> tauri::Result<TrayIcon<R>> {
    TrayIconBuilder::with_id(id(tab))
        .autosave_name(id(tab))
        .menu(menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
                && let Err(error) = on_click(tray.app_handle(), rect, tab)
            {
                eprintln!("cannot open the resource panel: {error}");
            }
        })
        .build(app)
}

fn paint<R: Runtime>(
    tray: &TrayIcon<R>,
    tab: Tab,
    change: impl FnOnce(&mut Look) + Send + 'static,
) -> tauri::Result<()> {
    let is_resized = tray.with_inner_tray_icon(move |tray| {
        let look = LOOKS.with_borrow_mut(|looks| {
            let look = looks.entry(tab).or_default();
            change(look);
            look.clone()
        });
        if let (Some(face), Some(thread), Some(item)) =
            (look.face, MainThreadMarker::new(), tray.ns_status_item())
            && let Some(button) = item.button(thread)
        {
            button.setImage(draw(&face, look.is_open, thread).as_deref());
            let width = width(&face);
            let is_resized = item.length() != width;
            if is_resized {
                item.setLength(width);
            }
            return is_resized;
        }
        false
    })?;
    if is_resized {
        tray.set_title(Some(""))?;
    }
    Ok(())
}

fn width(face: &Face) -> f64 {
    match face {
        Face::Usage { .. } => 46.0,
        Face::Traffic { .. } => 70.0,
    }
}

fn draw(face: &Face, is_open: bool, thread: MainThreadMarker) -> Option<Retained<NSImage>> {
    let width = width(face);
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, HEIGHT));
    let canvas = NSView::initWithFrame(NSView::alloc(thread), frame);
    if is_open {
        let shade = NSBox::initWithFrame(NSBox::alloc(thread), frame);
        shade.setBoxType(NSBoxType::Custom);
        shade.setBorderWidth(0.0);
        shade.setCornerRadius(CORNER);
        shade.setFillColor(&NSColor::colorWithWhite_alpha(0.0, OPEN_SHADE));
        canvas.addSubview(&shade);
    }
    let write = |text: &str, x: f64, y: f64, size: f64, weight: f64| {
        let field = NSTextField::labelWithString(&NSString::from_str(text), thread);
        field.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            size, weight,
        )));
        field.setTextColor(Some(&NSColor::blackColor()));
        field.setFrame(NSRect::new(
            NSPoint::new(INSET + x, y),
            NSSize::new(width - 2.0 * INSET - x, size + 4.0),
        ));
        canvas.addSubview(&field);
        field
    };
    match face {
        Face::Usage {
            label,
            value,
            is_tight,
        } => {
            write(label, 0.0, 10.0, 8.5, BOLD);
            write(value, 0.0, -1.0, 11.5, BOLD);
            if *is_tight {
                write("▲", 26.0, 9.0, 8.5, BOLD);
            }
        }
        Face::Traffic { sent, received } => {
            for (text, y) in [(sent, 9.5), (received, -1.0)] {
                write(text, 0.0, y, 9.5, MEDIUM).setAlignment(NSTextAlignment::Right);
            }
        }
    }
    let mut picture = canvas.bitmapImageRepForCachingDisplayInRect(frame)?;
    if (picture.pixelsWide() as f64) < DENSITY * width {
        canvas.setFrameSize(NSSize::new(DENSITY * width, DENSITY * HEIGHT));
        canvas.setBoundsSize(frame.size);
        picture = canvas.bitmapImageRepForCachingDisplayInRect(frame)?;
    }
    canvas.cacheDisplayInRect_toBitmapImageRep(frame, &picture);
    picture.setSize(frame.size);
    let image = NSImage::initWithSize(NSImage::alloc(), frame.size);
    image.addRepresentation(&picture);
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
    use std::time::SystemTime;

    use flow_local::monitor::{Cpu, MemoryUse};

    use super::*;

    fn usage(faces: &Faces, tab: Tab) -> (&str, bool) {
        match faces.iter().find(|face| face.0 == tab) {
            Some((
                _,
                Face::Usage {
                    value, is_tight, ..
                },
            )) => (value, *is_tight),
            other => panic!("{other:?}"),
        }
    }

    fn traffic(faces: &Faces) -> (&str, &str) {
        match faces.iter().find(|face| face.0 == Tab::Network) {
            Some((_, Face::Traffic { sent, received })) => (sent, received),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn hiện_gạch_ngang_khi_không_đọc_được_số_đo() {
        let sample = Sample {
            at: SystemTime::now(),
            cpu: None,
            memory: None,
            network: None,
            gpu: None,
            disk: None,
        };
        let faces = read(&sample, None, None);
        assert_eq!(usage(&faces, Tab::Cpu), ("—", false));
        assert_eq!(usage(&faces, Tab::Memory), ("—", false));
        assert_eq!(usage(&faces, Tab::Disk), ("—", false));
        assert_eq!(traffic(&faces), ("— ↑", "— ↓"));
    }

    #[test]
    fn mỗi_mục_ghi_số_đo_của_riêng_nó_và_chỉ_ram_báo_căng() {
        let sample = Sample {
            at: SystemTime::now(),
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
            gpu: None,
            disk: None,
        };
        let faces = read(
            &sample,
            Some(Volume {
                total: 1000,
                free: 440,
            }),
            Some(Pressure::Warning),
        );
        assert_eq!(usage(&faces, Tab::Disk), ("56%", false));
        assert_eq!(usage(&faces, Tab::Cpu), ("38%", false));
        assert_eq!(usage(&faces, Tab::Memory), ("83%", true));
        assert_eq!(traffic(&faces), ("24 KB/s ↑", "1,5 MB/s ↓"));
    }
}
