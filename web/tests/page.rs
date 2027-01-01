use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flow_desk::folder::Selection;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_desk::terminals::Terminals;
use flow_desk::window::{self, Confirmation};
use flow_web::outbox::{Frames, Outbox, PageId};
use flow_web::page::{context, deliver, in_browser, policy};
use serde_json::{Value, json};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, MockRuntime, mock_builder};
use tauri::utils::assets::AssetKey;
use tauri::{App, Manager};
use tempfile::TempDir;

struct Desk {
    app: App<MockRuntime>,
    outbox: Arc<Outbox>,
    page: PageId,
    frames: Frames,
    home: TempDir,
}

#[cfg(test)]
impl Desk {
    fn open() -> Self {
        let home = TempDir::new().unwrap();
        let selection = Selection::default();
        selection.choose(home.path()).unwrap();
        let app = flow_desk::configure(
            in_browser(mock_builder()),
            selection,
            Terminals::new(None, None),
            SettingsFile::new(home.path().join("settings.json")),
            SearchPath::inherited(),
            home.path().to_path_buf(),
            Confirmation::by(|_, _| false),
        )
        .build(context())
        .unwrap();
        flow_desk::window::open(app.handle()).unwrap();
        let outbox = Arc::new(Outbox::default());
        let (page, frames) = outbox.open();
        Self {
            app,
            outbox,
            page,
            frames,
            home,
        }
    }

    fn call(&self, key: &str, command: &str, input: Value) {
        deliver(
            self.app.handle(),
            Arc::clone(&self.outbox),
            key.into(),
            command.into(),
            input,
            self.page,
            5,
        );
    }

    fn answer(&self) -> (u8, Value) {
        let frame = self.frames.next(Duration::from_secs(10)).unwrap();
        (frame[4], serde_json::from_slice(&frame[13..]).unwrap())
    }
}

#[test]
fn lệnh_từ_trình_duyệt_đi_qua_đúng_lõi_desk_và_đúng_quyền_của_cửa_sổ_chính() {
    let desk = Desk::open();
    desk.call(INVOKE_KEY, "current_folder", json!({}));
    let (kind, folder) = desk.answer();
    assert_eq!(kind, 2);
    let path = folder["path"].as_str().unwrap();
    assert_eq!(
        Path::new(path).canonicalize().unwrap(),
        desk.home.path().canonicalize().unwrap()
    );
    for refused in ["close_resources", "plugin:window|close", "missing"] {
        desk.call(INVOKE_KEY, refused, json!({}));
        assert_eq!(desk.answer().0, 4, "{refused}");
    }
}

#[test]
fn lệnh_còn_xếp_hàng_khi_trang_bị_thay_thì_không_chạy_và_kết_quả_không_sang_trang_mới() {
    let desk = Desk::open();
    let (current, frames) = desk.outbox.open();
    let call = |page| {
        deliver(
            desk.app.handle(),
            Arc::clone(&desk.outbox),
            INVOKE_KEY.into(),
            "current_folder".into(),
            json!({}),
            page,
            5,
        );
    };
    call(desk.page);
    assert_eq!(desk.answer().0, 5);
    assert!(frames.next(Duration::from_millis(300)).is_err());
    call(current);
    assert_eq!(frames.next(Duration::from_secs(10)).unwrap()[4], 2);
}

#[test]
fn cửa_sổ_ẩn_tải_xong_muộn_thì_terminal_trên_trình_duyệt_vẫn_nhận_đầu_ra() {
    let desk = Desk::open();
    let output = Arc::<Mutex<String>>::default();
    let received = Arc::clone(&output);
    let page = Channel::new(move |body| {
        if let InvokeResponseBody::Raw(bytes) = body {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            received.lock().unwrap().push_str(&text);
        }
        Ok(())
    });
    let terminals = desk.app.state::<Terminals>();
    let id = terminals
        .open(desk.home.path().into(), None, 24, 80, page)
        .unwrap();
    window::on_window_loading(desk.app.handle());
    terminals.write(id, "echo $((40 + 2))-done\n").unwrap();
    let begun = Instant::now();
    while !output.lock().unwrap().contains("42-done") {
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "{:?}",
            output.lock().unwrap()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    terminals.close(id).unwrap();
}

#[test]
fn cửa_sổ_chính_chỉ_để_macos_hỏi_còn_bảng_tài_nguyên_vẫn_là_bản_thật() {
    let mut web = context::<MockRuntime>();
    let shipped = flow_desk::context::<MockRuntime>();
    let page = AssetKey::from("index.html");
    let text = web.assets().get(&page).unwrap().into_owned();
    assert!(!String::from_utf8(text).unwrap().contains("app.js"));
    let panel = AssetKey::from("resources.html");
    assert_eq!(web.assets().get(&panel), shipped.assets().get(&panel));
    assert!(
        web.config_mut()
            .app
            .windows
            .iter()
            .all(|window| !window.visible && !window.resizable)
    );
}

#[test]
fn chính_sách_nội_dung_lấy_từ_desk_và_chỉ_đổi_nơi_gọi_lệnh() {
    let text = policy(&mut context::<MockRuntime>()).unwrap();
    for rule in [
        "default-src 'none'",
        "script-src 'self'",
        "connect-src 'self'",
        "frame-ancestors 'none'",
    ] {
        assert!(text.contains(rule), "{rule}: {text}");
    }
    assert!(!text.contains("ipc:"));
}
