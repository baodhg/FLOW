use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tauri::Url;

#[cfg(test)]
fn read(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

#[cfg(test)]
fn config() -> Value {
    serde_json::from_str(&read("tauri.conf.json")).unwrap()
}

#[cfg(test)]
fn capabilities() -> Vec<PathBuf> {
    fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

#[test]
fn chính_sách_nội_dung_chỉ_cho_nguồn_trong_binary() {
    let security = &config()["app"]["security"];
    assert_eq!(
        security["csp"],
        json!({
            "default-src": "'none'",
            "script-src": "'self'",
            "style-src": "'self' 'unsafe-inline'",
            "font-src": "'self'",
            "connect-src": "ipc://localhost",
            "base-uri": "'none'",
            "form-action": "'none'",
            "frame-ancestors": "'none'"
        })
    );
    for weaker in [
        "devCsp",
        "dangerousDisableAssetCspModification",
        "assetProtocol",
    ] {
        assert!(security.get(weaker).is_none(), "{weaker}");
    }
}

#[test]
fn chỉ_có_một_cửa_sổ_do_lõi_mở_và_không_tải_trang_ngoài() {
    let config = config();
    let windows = config["app"]["windows"].as_array().unwrap();
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0]["label"], "main");
    assert_eq!(windows[0]["create"], false);
    assert!(windows[0].get("url").is_none());
    assert!(windows[0].get("devtools").is_none());
    assert!(config["build"].get("devUrl").is_none());
}

#[test]
fn capability_chỉ_cấp_đúng_lệnh_của_app_cho_cửa_sổ_chính() {
    assert_eq!(config()["app"]["security"]["capabilities"], json!(["main"]));
    assert_eq!(capabilities().len(), 1);
    let capability: Value = serde_json::from_str(&read("capabilities/main.json")).unwrap();
    assert_eq!(capability["windows"], json!(["main"]));
    for wider in ["webviews", "remote", "platforms"] {
        assert!(capability.get(wider).is_none(), "{wider}");
    }
    let granted: BTreeSet<&str> = capability["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|permission| permission.as_str().unwrap())
        .collect();
    let expected = BTreeSet::from([
        "allow-acknowledge-terminal",
        "allow-choose-folder",
        "allow-close-terminal",
        "allow-current-folder",
        "allow-list-configured-agents",
        "allow-set-agent-enabled",
        "allow-worktree-directory",
        "allow-choose-worktree-directory",
        "allow-create-agent-session",
        "allow-list-agent-sessions",
        "allow-stop-agent-session",
        "allow-remove-agent-worktree",
        "allow-forget-agent-session",
        "allow-open-terminal",
        "allow-list-worktrees",
        "allow-read-diff",
        "allow-attach-agent",
        "allow-watch-branches",
        "allow-list-folder",
        "allow-read-interface",
        "allow-save-interface",
        "allow-read-file",
        "allow-resize-terminal",
        "allow-search",
        "allow-write-terminal",
    ]);
    assert_eq!(granted, expected);
}

#[test]
fn không_có_plugin_và_không_bật_devtools_ở_bản_release() {
    let manifest = read("Cargo.toml");
    for forbidden in ["tauri-plugin", "devtools", "dynamic-acl"] {
        assert!(!manifest.contains(forbidden), "{forbidden}");
    }
    assert!(config().get("plugins").is_none());
}

#[test]
fn chỉ_trang_trong_binary_được_điều_hướng_tới() {
    for (url, allowed) in [
        ("tauri://localhost", true),
        ("tauri://localhost/index.html#search", true),
        ("https://example.com", false),
        ("http://localhost:3000", false),
        ("tauri://example.com", false),
        ("file:///etc/hosts", false),
        ("data:text/html,hello", false),
        ("about:blank", false),
    ] {
        let url = Url::parse(url).unwrap();
        assert_eq!(flow_desk::window::is_own_page(&url), allowed, "{url}");
    }
}
