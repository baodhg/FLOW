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

#[cfg(test)]
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let rest = text.split_once(start).unwrap().1;
    rest.split_once(end).unwrap().0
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
fn mỗi_cửa_sổ_chỉ_được_cấp_đúng_lệnh_của_nó() {
    assert_eq!(
        config()["app"]["security"]["capabilities"],
        json!(["main", "resources"])
    );
    assert_eq!(capabilities().len(), 2);
    for (window, expected) in [
        (
            "main",
            BTreeSet::from([
                "allow-acknowledge-terminal",
                "allow-set-terminal-shown",
                "allow-add-mcp-servers",
                "allow-attach-agent",
                "allow-change-mcp-server",
                "allow-check-mcp-servers",
                "allow-choose-folder",
                "allow-choose-worktree-directory",
                "allow-close-terminal",
                "allow-create-agent-session",
                "allow-current-folder",
                "allow-forget-agent-session",
                "allow-list-agent-sessions",
                "allow-read-session-diff",
                "allow-list-agent-hooks",
                "allow-list-configured-agents",
                "allow-list-files",
                "allow-list-folder",
                "allow-list-handoffs",
                "allow-list-mcp-servers",
                "allow-read-mcp-access",
                "allow-read-harness-status",
                "allow-list-past-sessions",
                "allow-list-worktrees",
                "allow-read-agent-usage",
                "allow-set-usage-source",
                "allow-move-agent-mcp-server",
                "allow-read-past-session",
                "allow-resume-past-session",
                "allow-resources",
                "allow-resource-apps",
                "allow-resource-device",
                "allow-read-connection",
                "allow-set-connection-checks",
                "allow-read-update-settings",
                "allow-check-for-updates",
                "allow-set-update-checks",
                "allow-open-release",
                "allow-open-terminal",
                "allow-paste-terminal",
                "allow-list-terminals",
                "allow-folder-changes",
                "allow-read-diff",
                "allow-read-changes",
                "allow-read-changes-revision",
                "allow-stage-changes",
                "allow-unstage-changes",
                "allow-discard-changes",
                "allow-undo-discard",
                "allow-read-commit-agents",
                "allow-read-conflicts",
                "allow-read-conflict",
                "allow-resolve-conflict",
                "allow-commit-changes",
                "allow-draft-commit-message",
                "allow-stop-commit-draft",
                "allow-read-branches",
                "allow-run-git-action",
                "allow-read-history",
                "allow-read-commit",
                "allow-read-check-log",
                "allow-read-version",
                "allow-read-image",
                "allow-read-blame",
                "allow-read-file-diff",
                "allow-ignore-files",
                "allow-read-pull-request",
                "allow-read-pull-watch",
                "allow-set-pull-watch",
                "allow-poll-pull-request",
                "allow-read-commit-checks",
                "allow-create-pull-request",
                "allow-merge-pull-request",
                "allow-open-pull-request",
                "allow-reveal-file",
                "allow-read-file",
                "allow-read-handoff",
                "allow-read-interface",
                "allow-read-mcp-paste",
                "allow-refresh-agent-models",
                "allow-remove-mcp-server",
                "allow-remove-agent-worktree",
                "allow-resize-terminal",
                "allow-save-interface",
                "allow-hide-secrets",
                "allow-save-agent-launch",
                "allow-read-closed-paths",
                "allow-close-path-to-agents",
                "allow-open-path-to-agents",
                "allow-search-stream",
                "allow-cancel-search",
                "allow-ask-stream",
                "allow-cancel-ask",
                "allow-model-state",
                "allow-set-agent-enabled",
                "allow-set-agent-hook",
                "allow-stop-agent-session",
                "allow-stop-worktree-command",
                "allow-watch-branches",
                "allow-read-worktree-setup",
                "allow-approve-worktree-setup",
                "allow-save-personal-worktree-setup",
                "allow-watch-inbox",
                "allow-mark-inbox-read",
                "allow-inbox-settings",
                "allow-save-inbox-settings",
                "allow-worktree-directory",
                "allow-write-terminal",
            ]),
        ),
        (
            "resources",
            BTreeSet::from([
                "allow-close-resources",
                "allow-fit-resources",
                "allow-hide-secrets",
                "allow-resource-apps",
                "allow-resource-device",
                "allow-read-connection",
                "allow-resources",
            ]),
        ),
    ] {
        let capability: Value =
            serde_json::from_str(&read(&format!("capabilities/{window}.json"))).unwrap();
        assert_eq!(capability["windows"], json!([window]));
        for wider in ["webviews", "remote", "platforms"] {
            assert!(capability.get(wider).is_none(), "{window}: {wider}");
        }
        let granted: BTreeSet<&str> = capability["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|permission| permission.as_str().unwrap())
            .collect();
        assert_eq!(granted, expected, "{window}");
    }
}

#[test]
fn mọi_lệnh_đã_đăng_ký_đều_được_khai_báo_và_cấp_cho_một_cửa_sổ() {
    let library = read("src/lib.rs");
    let registered: BTreeSet<String> = between(&library, "generate_handler![", "])")
        .lines()
        .filter_map(|line| line.trim().strip_suffix(','))
        .map(|command| command.rsplit("::").next().unwrap().to_owned())
        .collect();
    let build = read("build.rs");
    let declared: BTreeSet<String> = between(&build, "COMMANDS: &[&str] = &[", "];")
        .lines()
        .filter_map(|line| line.trim().strip_suffix(','))
        .map(|command| command.trim_matches('"').to_owned())
        .collect();
    let granted: BTreeSet<String> = capabilities()
        .iter()
        .flat_map(|path| {
            let capability: Value =
                serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            capability["permissions"].as_array().unwrap().clone()
        })
        .map(|permission| {
            let permission = permission.as_str().unwrap();
            permission.strip_prefix("allow-").unwrap().replace('-', "_")
        })
        .collect();
    assert!(registered.contains("read_file"));
    assert_eq!(registered, declared);
    assert_eq!(declared, granted);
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

#[test]
fn lệnh_có_tham_số_nhiều_từ_nhận_đúng_tên_trang_gửi() {
    let source = read("src/commands.rs");
    let renamed: Vec<&str> = source
        .split("#[tauri::command")
        .skip(1)
        .filter_map(|command| {
            let (attribute, body) = command.split_once(']').unwrap();
            let signature = body.split_once(" {\n").unwrap().0;
            let (head, arguments) = signature.split_once('(').unwrap();
            let takes_words = arguments
                .split([',', '\n'])
                .filter_map(|argument| argument.split_once(':'))
                .any(|(name, _)| name.trim().contains('_'));
            let name = head.split("fn ").last().unwrap();
            if takes_words {
                assert!(
                    attribute.contains("rename_all = \"snake_case\""),
                    "{name} must take its arguments as snake_case"
                );
            }
            takes_words.then_some(name)
        })
        .collect();
    assert_eq!(renamed.len(), 4, "{renamed:?}");
}
