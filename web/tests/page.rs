use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use flow_desk::folder::Selection;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_desk::terminals::Terminals;
use flow_desk::window::Confirmation;
use flow_web::outbox::Outbox;
use flow_web::page::{context, deliver, policy};
use serde_json::{Value, json};
use tauri::App;
use tauri::test::{INVOKE_KEY, MockRuntime, mock_builder};
use tauri::utils::assets::AssetKey;
use tempfile::TempDir;

struct Desk {
    app: App<MockRuntime>,
    outbox: Arc<Outbox>,
    frames: Receiver<Vec<u8>>,
    home: TempDir,
}

#[cfg(test)]
impl Desk {
    fn open() -> Self {
        let home = TempDir::new().unwrap();
        let selection = Selection::default();
        selection.choose(home.path()).unwrap();
        let app = flow_desk::configure(
            mock_builder(),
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
        let (_, frames) = outbox.open();
        Self {
            app,
            outbox,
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
            5,
        );
    }

    fn answer(&self) -> (u8, Value) {
        let frame = self.frames.recv_timeout(Duration::from_secs(10)).unwrap();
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
