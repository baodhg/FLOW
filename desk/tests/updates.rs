use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use flow_desk::agents::AgentSupervisor;
use flow_desk::inbox::{Inbox, InboxKind};
use flow_desk::settings::SettingsFile;
use flow_desk::updates::{Updates, is_newer};
use tempfile::TempDir;

struct Desk {
    home: TempDir,
    settings: SettingsFile,
    updates: Updates,
    inbox: Inbox,
}

#[cfg(test)]
impl Desk {
    fn new(script: &str) -> Self {
        let home = TempDir::new().unwrap();
        let settings = SettingsFile::new(home.path().join("settings.json"));
        let inbox = Inbox::over(settings.clone(), Arc::new(AgentSupervisor::default()));
        let program = |name: &str, body: &str| {
            let path = home.path().join(name);
            fs::write(
                &path,
                format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.args\"\n{body}\n"),
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            path
        };
        let updates = Updates::with_programs(
            program("curl", script),
            program("open", "exit 0"),
            Duration::from_secs(1),
        );
        Self {
            home,
            settings,
            updates,
            inbox,
        }
    }

    fn args(&self, program: &str) -> PathBuf {
        self.home.path().join(format!("{program}.args"))
    }

    fn check(&self) -> flow_desk::updates::UpdateStatus {
        self.updates.check(&self.settings, &self.inbox).unwrap()
    }
}

#[test]
fn so_từng_phần_bằng_số_và_không_gợi_ý_bản_thử() {
    for (current, latest, expected) in [
        ("1.9.9", "1.10.0", true),
        ("1.9.9", "1.9.10", true),
        ("1.9.9", "1.9.9", false),
        ("1.10.0", "1.9.99", false),
        ("2.0.0-rc.1", "2.0.0", true),
        ("1.0.0", "2.0.0-rc.2", false),
        ("1.0.0-rc.3", "1.0.0-rc.12", false),
    ] {
        assert_eq!(
            is_newer(current, latest).unwrap(),
            expected,
            "{current} {latest}"
        );
    }
    for bad in [
        "",
        "1.2",
        "+1.2.3",
        "01.2.3",
        "1.2.03",
        "1.2.3.4",
        "1.2.3-rc.01",
        "1.2.3-beta",
        "1.2.3?x",
        "1.2.3/",
    ] {
        assert!(is_newer("1.0.0", bad).is_err(), "{bad}");
    }
}

#[test]
fn tắt_thì_không_tạo_curl_và_cài_đặt_hỏng_cũng_không_gọi_mạng() {
    let desk = Desk::new("exit 1");
    assert!(desk.settings.update_checks().unwrap());
    desk.updates
        .set_enabled(&desk.settings, &desk.inbox, false)
        .unwrap();
    assert!(!desk.check().enabled);
    assert!(!desk.args("curl").exists());
    assert_eq!(
        fs::metadata(desk.settings.path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    desk.updates
        .set_enabled(&desk.settings, &desk.inbox, true)
        .unwrap();
    assert!(desk.settings.read().unwrap().is_empty());
    fs::write(desk.settings.path(), r#"{"update_checks":"false"}"#).unwrap();
    assert!(desk.updates.check(&desk.settings, &desk.inbox).is_err());
    assert!(!desk.args("curl").exists());
}

#[test]
fn chỉ_gửi_head_tới_một_địa_chỉ_và_chỉ_mở_bản_đã_kiểm() {
    let desk = Desk::new(
        "printf 'HTTP/2 302\\r\\nlOcAtIoN: https://github.com/baodhg/FLOW/releases/tag/v99.8.7\\r\\n\\r\\n'",
    );
    assert!(desk.updates.open_release().is_err());
    assert!(!desk.args("open").exists());
    let status = desk.check();
    assert!(status.available, "{status:?}");
    assert_eq!(status.latest.as_deref(), Some("99.8.7"));
    let args = fs::read_to_string(desk.args("curl")).unwrap();
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "--disable",
            "--silent",
            "--show-error",
            "--head",
            "--proto",
            "=https",
            "--noproxy",
            "*",
            "--max-redirs",
            "0",
            "--max-time",
            "1",
            "--user-agent",
            "FLOW-Desk",
            "--header",
            "Accept:",
            "https://github.com/baodhg/FLOW/releases/latest",
        ]
    );
    let item = &desk.inbox.state().items[0];
    assert_eq!(item.kind, InboxKind::Release);
    assert_eq!(item.version.as_deref(), Some("99.8.7"));
    desk.inbox.mark_read(&[item.id]);
    desk.check();
    let state = desk.inbox.state();
    assert_eq!(state.items.len(), 1);
    assert!(state.items[0].read);
    desk.updates.open_release().unwrap();
    assert_eq!(
        fs::read_to_string(desk.args("open")).unwrap(),
        "https://github.com/baodhg/FLOW/releases/tag/v99.8.7\n"
    );
    fs::remove_file(desk.home.path().join("open")).unwrap();
    assert!(
        desk.updates
            .open_release()
            .unwrap_err()
            .to_string()
            .contains("cannot open")
    );
    desk.updates
        .set_enabled(&desk.settings, &desk.inbox, false)
        .unwrap();
    assert!(desk.inbox.state().items.is_empty());
    assert!(desk.updates.open_release().is_err());
}

#[test]
fn chưa_phát_hành_và_bản_thử_không_làm_phát_sinh_thông_báo() {
    for headers in [
        "HTTP/1.1 404 Not Found",
        "HTTP/2 302\\r\\nlocation: https://github.com/baodhg/FLOW/releases",
        "HTTP/2 302\\r\\nLocation: https://github.com/baodhg/FLOW/releases/tag/v99.1.2-rc.1",
    ] {
        let desk = Desk::new(&format!("printf '{headers}\\r\\n\\r\\n'"));
        let status = desk.check();
        assert!(status.reason.is_none(), "{status:?}");
        assert!(!status.available);
        assert!(status.checked_at_ms.is_some());
        assert!(desk.inbox.state().items.is_empty());
        assert!(desk.updates.open_release().is_err());
    }
}

#[test]
fn lỗi_mạng_quá_hạn_quá_lớn_và_chuyển_hướng_lạ_đều_có_lý_do() {
    for (script, reason) in [
        (
            "echo 'cannot resolve host' >&2; exit 6",
            "cannot resolve host",
        ),
        ("sleep 5", "timed out"),
        ("printf '%70000s' x", "exceeded"),
        ("printf 'HTTP/2 503\\r\\n\\r\\n'", "503"),
        ("printf 'HTTP/2 302\\r\\n\\r\\n'", "Location"),
        (
            "printf 'HTTP/2 302\\r\\nLocation: /login\\r\\n\\r\\n'",
            "Location",
        ),
        (
            "printf 'HTTP/2 302\\r\\nLocation: https://example.com/baodhg/FLOW/releases/tag/v2.0.0\\r\\n\\r\\n'",
            "Location",
        ),
        (
            "printf 'HTTP/2 302\\r\\nLocation: https://github.com/baodhg/FLOW/releases/tag/v2.0.0?x\\r\\n\\r\\n'",
            "version",
        ),
        (
            "printf 'HTTP/2 302\\r\\nLocation: https://github.com/baodhg/FLOW/releases/tag/v2.0.0\\r\\nLocation: /login\\r\\n\\r\\n'",
            "Location",
        ),
    ] {
        let desk = Desk::new(script);
        let status = desk.check();
        assert!(
            status.reason.as_deref().unwrap().contains(reason),
            "{script} {status:?}"
        );
        assert!(desk.inbox.state().items.is_empty());
        assert!(!desk.args("open").exists());
    }
}

#[test]
fn tắt_khi_đang_kiểm_thì_dừng_và_không_báo_kết_quả_muộn() {
    let desk = Desk::new("sleep 5");
    std::thread::scope(|scope| {
        let pending = scope.spawn(|| desk.check());
        let start = std::time::Instant::now();
        while !desk.args("curl").exists() {
            assert!(start.elapsed() < Duration::from_secs(1));
            std::thread::sleep(Duration::from_millis(5));
        }
        desk.updates
            .set_enabled(&desk.settings, &desk.inbox, false)
            .unwrap();
        assert!(!pending.join().unwrap().enabled);
        assert!(desk.inbox.state().items.is_empty());
    });
}

#[test]
fn không_mở_bản_cũ_khi_cài_đặt_không_còn_đọc_được() {
    let desk = Desk::new(
        "printf 'HTTP/2 302\\r\\nLocation: https://github.com/baodhg/FLOW/releases/tag/v99.8.7\\r\\n\\r\\n'",
    );
    assert!(desk.check().available);
    fs::write(desk.settings.path(), "{").unwrap();
    assert!(desk.updates.check(&desk.settings, &desk.inbox).is_err());
    assert!(desk.inbox.state().items.is_empty());
    assert!(desk.updates.open_release().is_err());
    assert!(!desk.args("open").exists());
}
