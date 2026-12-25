use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flow_desk::folder::Selection;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_desk::terminals::Terminals;
use flow_desk::window::{self, Confirmation};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;

struct Desk {
    app: App<MockRuntime>,
    home: TempDir,
}

#[cfg(test)]
impl Desk {
    fn open(root: Option<&Path>) -> Self {
        Self::asking(root, Confirmation::by(|_, _| false))
    }

    fn asking(root: Option<&Path>, confirmation: Confirmation<MockRuntime>) -> Self {
        let selection = Selection::default();
        if let Some(root) = root {
            selection.choose(root).unwrap();
        }
        let home = TempDir::new().unwrap();
        let settings = SettingsFile::new(home.path().join("settings.json"));
        let terminals = Terminals::new(None, None);
        let app = flow_desk::configure(
            mock_builder(),
            selection,
            terminals,
            settings,
            SearchPath::inherited(),
            confirmation,
        )
        .build(flow_desk::context())
        .unwrap();
        flow_desk::window::open(app.handle()).unwrap();
        Self { app, home }
    }

    fn call(&self, command: &str, input: Value) -> Result<Value, Value> {
        let page = self.app.get_webview_window("main").unwrap();
        invoke(&page, "tauri://localhost", command, input)
    }
}

#[cfg(test)]
fn invoke(
    page: &WebviewWindow<MockRuntime>,
    origin: &str,
    command: &str,
    input: Value,
) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: command.to_owned(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: origin.parse().unwrap(),
        body: InvokeBody::Json(input),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_owned(),
    };
    get_ipc_response(page, request).map(|body| body.deserialize().unwrap())
}

#[cfg(test)]
fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

#[cfg(test)]
fn find(query: &str) -> Value {
    json!({ "query": query, "limit": 5, "cursor": null, "options": { "case": false, "word": false, "regex": false } })
}

#[test]
fn tìm_mã_trong_thư_mục_đã_chọn_và_đếm_phần_bị_bỏ() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/session.ts",
        "export function revokeSessions() {}",
    );
    write(root.path(), ".env", "KEY=1");
    let answer = Desk::open(Some(root.path()))
        .call("search", find("revokeSessions"))
        .unwrap();
    assert_eq!(answer["data"][0]["path"], "src/session.ts");
    assert_eq!(answer["meta"]["page"]["total"], 1);
    assert_eq!(answer["meta"]["workspace"]["skipped"]["secret_path"], 1);
    assert_eq!(answer["warnings"][0]["code"], "files_skipped");
}

#[test]
fn tìm_mã_đếm_đủ_dòng_bí_mật_dù_trang_dừng_sớm() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "a.rs",
        "needle apiKey = \"abcdefghijklmnopqrst\"\n",
    );
    write(root.path(), "b.rs", "needle needle\n");
    write(
        root.path(),
        "c.rs",
        "needle apiKey = \"abcdefghijklmnopqrst\"\n",
    );
    let answer = Desk::open(Some(root.path()))
        .call(
            "search",
            json!({"query":"needle", "limit":1, "cursor":null, "options":{"case":false, "word":false, "regex":false}}),
        )
        .unwrap();
    assert_eq!(answer["meta"]["page"]["total_exact"], false);
    assert_eq!(answer["meta"]["workspace"]["redacted_lines"], 2);
    assert_eq!(answer["meta"]["workspace"]["redacted_lines_exact"], true);
}

#[test]
fn mở_cả_tệp_và_che_dòng_giống_bí_mật() {
    let root = TempDir::new().unwrap();
    let value = "z".repeat(20);
    write(
        root.path(),
        "a.ts",
        &format!("const a = 1\nconst apiKey = \"{value}\""),
    );
    let answer = Desk::open(Some(root.path()))
        .call("read_file", json!({ "path": "a.ts" }))
        .unwrap();
    assert_eq!(
        answer["data"]["lines"],
        json!(["const a = 1", "[redacted]"])
    );
    assert_eq!(answer["data"]["redacted_lines"], 1);
}

#[test]
fn từ_chối_đường_dẫn_ngoài_thư_mục_đã_chọn() {
    let parent = TempDir::new().unwrap();
    write(parent.path(), "private.ts", "outsideSymbol");
    write(parent.path(), "repo/src/a.ts", "inside");
    let desk = Desk::open(Some(&parent.path().join("repo")));
    let absolute = parent.path().join("private.ts");
    for path in [
        "../private.ts",
        "src/../../private.ts",
        absolute.to_str().unwrap(),
    ] {
        let failure = desk.call("read_file", json!({ "path": path })).unwrap_err();
        assert_eq!(failure["error"]["code"], "invalid_argument", "{path}");
        assert!(!failure.to_string().contains("outsideSymbol"));
    }
}

#[test]
fn từ_chối_đường_dẫn_đi_qua_liên_kết_tượng_trưng() {
    let outside = TempDir::new().unwrap();
    write(outside.path(), "private.ts", "outsideSymbol");
    let root = TempDir::new().unwrap();
    symlink(outside.path(), root.path().join("linked")).unwrap();
    symlink(outside.path().join("private.ts"), root.path().join("a.ts")).unwrap();
    let desk = Desk::open(Some(root.path()));
    for path in ["linked/private.ts", "a.ts"] {
        let failure = desk.call("read_file", json!({ "path": path })).unwrap_err();
        let message = failure["error"]["message"].as_str().unwrap();
        assert!(message.contains("symbolic link"), "{message}");
    }
    let answer = desk.call("search", find("outsideSymbol")).unwrap();
    assert_eq!(answer["data"], json!([]));
}

#[test]
fn tìm_mã_không_trả_thân_khoá_riêng_nhiều_dòng() {
    let root = TempDir::new().unwrap();
    let body = format!("MIIE{}", "aB3x9Zk1".repeat(7));
    let text = format!(
        "const key = `\n-----BEGIN {0}-----\n{body}\n{body}\n-----END {0}-----`;\nconst after = 1;\n",
        "PRIVATE KEY"
    );
    write(root.path(), "key.ts", &text);
    let desk = Desk::open(Some(root.path()));
    let answer = desk.call("search", find("MIIE")).unwrap();
    assert_eq!(answer["data"], json!([]));
    assert!(answer["meta"]["workspace"]["redacted_lines"].as_u64() >= Some(2));
    let kept = desk.call("search", find("after")).unwrap();
    assert_eq!(kept["data"][0]["start_line"], 6);
}

#[test]
fn trang_không_chọn_được_thư_mục_qua_tham_số() {
    let outside = TempDir::new().unwrap();
    write(outside.path(), "a.ts", "outsideSymbol");
    let root = TempDir::new().unwrap();
    write(root.path(), "a.ts", "inside");
    let desk = Desk::open(Some(root.path()));
    let mut input = find("outsideSymbol");
    for name in ["root", "repo", "repository", "selection", "folder"] {
        input[name] = json!(outside.path());
    }
    assert_eq!(desk.call("search", input).unwrap()["data"], json!([]));
}

#[test]
fn trang_không_chọn_được_chương_trình_hoặc_tham_số_agent() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(Some(root.path()));
    assert!(
        desk.call(
            "create_agent_session",
            json!({"program": "/bin/sh", "arguments": ["-c", "echo unsafe"]}),
        )
        .is_err()
    );
    assert!(desk.call("plugin:shell|execute", json!({})).is_err());

    git(root.path(), &["init", "-q", "-b", "main"]);
    let marker = root.path().join("ran");
    let settings = desk.home.path().join("settings.json");
    let before = json!({ "agents": [{ "name": "fake", "program": "/usr/bin/true", "arguments": [], "provider": "local", "enabled": true }] });
    fs::write(&settings, before.to_string()).unwrap();
    desk.call(
        "create_agent_session",
        json!({
            "worktree": ".",
            "agent": "fake",
            "place": { "kind": "here" },
            "program": "/usr/bin/touch",
            "arguments": [marker],
            "environment": { "A": "1" },
        }),
    )
    .unwrap();
    let ended = Instant::now();
    while ended.elapsed() < Duration::from_secs(10)
        && desk.call("list_agent_sessions", json!({})).unwrap()[0]["state"] != "exited"
    {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!marker.exists());
    let saved: Value = serde_json::from_str(&fs::read_to_string(settings).unwrap()).unwrap();
    assert_eq!(saved, before);
}

#[cfg(test)]
fn launch_change() -> Value {
    json!({ "change": {
        "kind": "agent",
        "name": "claude",
        "program": "/bin/echo",
        "model": null,
        "effort": null,
        "permission": "full_access",
        "arguments": ["--verbose"],
        "environment": [{ "name": "TOKEN", "value": "hunter2" }],
    } })
}

#[test]
fn lệnh_lưu_cách_chạy_agent_chỉ_ghi_sau_khi_người_dùng_xác_nhận() {
    let agrees = Arc::new(AtomicBool::new(false));
    let shown = Arc::new(Mutex::new(Vec::new()));
    let (answer, seen) = (Arc::clone(&agrees), Arc::clone(&shown));
    let desk = Desk::asking(
        None,
        Confirmation::by(move |_, review| {
            seen.lock().unwrap().push(review.to_string());
            answer.load(Ordering::Relaxed)
        }),
    );
    let settings = desk.home.path().join("settings.json");
    let failure = desk.call("save_agent_launch", launch_change()).unwrap_err();
    let message = failure["error"]["message"].as_str().unwrap();
    assert!(message.contains("not confirmed"), "{message}");
    assert!(!settings.exists());

    agrees.store(true, Ordering::Relaxed);
    let list = desk.call("save_agent_launch", launch_change()).unwrap();
    assert_eq!(
        list["agents"][0]["command_line"],
        "/bin/echo --dangerously-skip-permissions --verbose"
    );
    assert_eq!(list["agents"][0]["environment"], json!(["TOKEN"]));
    assert!(!list.to_string().contains("hunter2"));
    let saved = fs::read_to_string(settings).unwrap();
    assert!(saved.contains("hunter2"));
    let shown = shown.lock().unwrap();
    assert_eq!(shown.len(), 2);
    assert!(shown[0].contains("/bin/echo --dangerously-skip-permissions --verbose"));
    assert!(shown[0].contains("TOKEN") && !shown[0].contains("hunter2"));
}

#[test]
fn hộp_xác_nhận_gắn_vào_cửa_sổ_và_phím_enter_không_lưu() {
    let shown = Arc::new(Mutex::new(String::new()));
    let seen = Arc::clone(&shown);
    let desk = Desk::asking(
        None,
        Confirmation::by(move |app, review| {
            *seen.lock().unwrap() = format!("{:?}", window::save_question(app, review));
            false
        }),
    );
    assert!(desk.call("save_agent_launch", launch_change()).is_err());
    let question = shown.lock().unwrap();
    assert!(
        question.contains(r#"OkCancelCustom("Huỷ", "Lưu")"#),
        "{question}"
    );
    assert!(!question.contains("parent: None"), "{question}");
    assert!(question.contains("Warning"), "{question}");
    assert!(!question.contains("hunter2"), "{question}");
}

#[test]
fn chỉ_một_thay_đổi_được_chờ_xác_nhận_mỗi_lần() {
    let confirmation = Confirmation::<MockRuntime>::by(|_, _| true);
    let first = confirmation.turn().unwrap();
    let refusal = confirmation.turn().unwrap_err().to_string();
    assert!(refusal.contains("still waiting"), "{refusal}");
    drop(first);
    assert!(confirmation.turn().is_ok());
}

#[test]
fn tham_số_tạo_agent_giao_diện_gửi_tới_được_lệnh() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(Some(root.path()));
    let failure = desk
        .call(
            "create_agent_session",
            json!({ "worktree": ".", "agent": "not-configured", "place": { "kind": "new_worktree", "name": "try", "base": "main" } }),
        )
        .unwrap_err();
    assert!(
        failure["error"]["message"]
            .as_str()
            .unwrap()
            .contains("agent is not configured"),
        "{failure}"
    );
}

#[test]
fn chưa_chọn_thư_mục_hoặc_tham_số_sai_thì_báo_lỗi_có_nguyên_nhân() {
    let desk = Desk::open(None);
    assert_eq!(desk.call("current_folder", json!({})).unwrap(), Value::Null);
    let failure = desk.call("search", find("token")).unwrap_err();
    assert_eq!(failure["error"]["code"], "workspace_unreadable");
    let root = TempDir::new().unwrap();
    let desk = Desk::open(Some(root.path()));
    for limit in [0, 101] {
        let input = json!({ "query": "token", "limit": limit, "cursor": null, "options": { "case": false, "word": false, "regex": false } });
        let failure = desk.call("search", input).unwrap_err();
        assert_eq!(failure["error"]["code"], "invalid_argument");
    }
    assert!(desk.call("search", json!({ "query": 1 })).is_err());
}

#[test]
fn lệnh_ngoài_capability_cửa_sổ_khác_và_trang_lạ_bị_từ_chối() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.ts", "inside");
    let desk = Desk::open(Some(root.path()));
    for command in [
        "plugin:webview|create_webview_window",
        "plugin:window|close",
        "plugin:event|listen",
        "plugin:path|resolve_directory",
        "plugin:shell|execute",
        "run",
    ] {
        assert!(desk.call(command, json!({})).is_err(), "{command}");
    }
    let main = desk.app.get_webview_window("main").unwrap();
    assert!(invoke(&main, "https://example.com", "search", find("inside")).is_err());
    let other = WebviewWindowBuilder::new(&desk.app, "other", Default::default())
        .build()
        .unwrap();
    assert!(invoke(&other, "tauri://localhost", "search", find("inside")).is_err());
}

#[cfg(target_os = "macos")]
#[test]
fn bảng_tài_nguyên_và_cửa_sổ_chính_không_gọi_được_lệnh_của_nhau() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.ts", "inside");
    let desk = Desk::open(Some(root.path()));
    let panel = WebviewWindowBuilder::new(&desk.app, "resources", Default::default())
        .build()
        .unwrap();
    let from_panel = |command, input| invoke(&panel, "tauri://localhost", command, input);
    assert_eq!(
        from_panel("resources", json!({})).unwrap()["samples"],
        json!([])
    );
    let apps = from_panel("resource_apps", json!({ "metric": "cpu" })).unwrap();
    assert!(apps["total"].as_u64().unwrap() > 0);
    assert!(from_panel("read_file", json!({ "path": "a.ts" })).is_err());
    assert!(from_panel("current_folder", json!({})).is_err());
    for command in ["resources", "resource_apps", "close_resources"] {
        assert!(
            desk.call(command, json!({ "metric": "cpu" })).is_err(),
            "{command}"
        );
    }
}

#[cfg(test)]
fn git(directory: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .current_dir(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    let reason = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{reason}");
}

#[cfg(test)]
fn repository(root: &Path) {
    write(root, "src/a.ts", "const a = 1\n");
    git(root, &["init", "-b", "main"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "initial"]);
}

#[test]
fn soát_diff_của_worktree_che_tệp_và_dòng_bí_mật() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    repository(&repo);
    git(&repo, &["worktree", "add", "-b", "feat/x", "../feature"]);
    let value = "z".repeat(20);
    let feature = root.path().join("feature");
    write(
        &feature,
        "src/a.ts",
        &format!("const a = 2\nconst apiKey = \"{value}\"\n"),
    );
    write(&feature, "src/new.ts", "const added = true\n");
    write(&feature, ".env", &format!("KEY={value}"));
    let desk = Desk::open(Some(root.path()));
    let list = desk.call("list_worktrees", json!({})).unwrap();
    let choice = &list["data"]["worktrees"][1];
    assert_eq!(choice["id"], "feature");
    assert_eq!(choice["repository"], "repo");
    assert_eq!(choice["branch"], "feat/x");
    assert_eq!(choice["base_branch"], "main");
    let answer = desk
        .call(
            "read_diff",
            json!({ "worktree": "feature", "mode": "against_base" }),
        )
        .unwrap();
    assert_eq!(answer["data"]["mode"], "against_base");
    let report = &answer["data"]["report"];
    assert!(!answer.to_string().contains(&value));
    assert_eq!(
        report["omitted"],
        json!([{ "path": ".env", "reason": "sensitive_path" }])
    );
    assert_eq!(report["redacted_lines"], 1);
    assert_eq!(
        report["files"][0]["hunks"][0]["lines"][2]["text"],
        "[redacted]"
    );
    assert_eq!(report["files"][1]["path"], "src/new.ts");
}

#[test]
fn không_soát_được_worktree_ngoài_thư_mục_đã_chọn() {
    let root = TempDir::new().unwrap();
    let folder = root.path().join("folder");
    repository(&folder.join("repo"));
    git(
        &folder.join("repo"),
        &["worktree", "add", "-b", "far", "../../far"],
    );
    write(&root.path().join("far"), "src/a.ts", "outsideSymbol\n");
    symlink(root.path().join("far"), folder.join("link")).unwrap();
    let desk = Desk::open(Some(&folder));
    let list = desk.call("list_worktrees", json!({})).unwrap();
    assert_eq!(list["data"]["worktrees"][0]["id"], "repo");
    assert_eq!(list["data"]["worktrees"][1]["id"], Value::Null);
    assert_eq!(list["data"]["worktrees"][1]["branch"], "far");
    let far = root.path().join("far");
    for worktree in [
        "../far",
        "repo/../../far",
        "link",
        "",
        "repo/src",
        far.to_str().unwrap(),
    ] {
        let failure = desk
            .call(
                "read_diff",
                json!({ "worktree": worktree, "mode": "against_base" }),
            )
            .unwrap_err();
        assert_eq!(failure["error"]["code"], "invalid_argument", "{worktree}");
        assert!(!failure.to_string().contains("outsideSymbol"));
    }
    assert!(
        desk.call(
            "read_diff",
            json!({ "worktree": 1, "mode": "against_base" })
        )
        .is_err()
    );
}
