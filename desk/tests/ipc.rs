use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flow_desk::folder::Selection;
use flow_desk::language::Language;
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
            home.path().to_path_buf(),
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
fn ipc_trả_trạng_thái_hook_từ_cấu_hình_agent() {
    let statuses = Desk::open(None)
        .call("list_agent_hooks", json!({ "versions": false }))
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(statuses.len(), 2);
    assert!(statuses.iter().any(|status| status["agent"] == "claude"));
    assert!(statuses.iter().any(|status| status["agent"] == "codex"));
    assert!(statuses.iter().all(|status| {
        ["installed", "missing", "error"].contains(&status["status"].as_str().unwrap())
    }));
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
}

#[test]
fn lỗi_cấu_hình_khi_mở_agent_không_đề_nghị_chạy_lại() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(Some(root.path()));
    let failed = desk
        .call(
            "create_agent_session",
            json!({"worktree":".","agent":"missing","place":{"kind":"here"}}),
        )
        .unwrap_err();
    assert_eq!(failed["error"]["code"], "invalid_argument");
    assert_eq!(failed["meta"]["command"], "create_agent_session");
    assert_eq!(failed["recovery"]["action"], "review_launch");
    assert_eq!(failed["recovery"]["retry_delays_seconds"], json!([]));
    assert_eq!(
        desk.call("list_agent_sessions", json!({})).unwrap(),
        json!([])
    );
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

#[test]
fn agent_trong_thư_mục_thường_chạy_tại_chỗ_dù_nhận_lựa_chọn_worktree_mới() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(Some(root.path()));
    let marker = root.path().join("ran");
    let settings = desk.home.path().join("settings.json");
    fs::write(&settings, json!({ "agents": [{ "name": "fake", "program": "/usr/bin/touch", "arguments": [marker], "provider": "local", "enabled": true }] }).to_string()).unwrap();
    let session = desk.call("create_agent_session", json!({ "worktree": ".", "agent": "fake", "place": { "kind": "new_worktree", "name": "agent/test", "base": "main" } })).unwrap();
    assert_eq!(
        session["worktree"],
        root.path()
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .as_ref()
    );
    assert_eq!(session["owns_worktree"], false);
    let ended = Instant::now();
    while ended.elapsed() < Duration::from_secs(10) && !marker.exists() {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(marker.exists());
}

#[cfg(test)]
fn claude_program(desk: &Desk) -> String {
    let program = desk.home.path().join("claude");
    symlink("/bin/echo", &program).unwrap();
    program.to_string_lossy().into_owned()
}

#[cfg(test)]
fn launch_change(program: &str) -> Value {
    json!({ "change": {
        "kind": "agent",
        "name": "claude",
        "program": program,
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
            seen.lock().unwrap().push(review.text(Language::Vietnamese));
            answer.load(Ordering::Relaxed)
        }),
    );
    let program = claude_program(&desk);
    let settings = desk.home.path().join("settings.json");
    let failure = desk
        .call("save_agent_launch", launch_change(&program))
        .unwrap_err();
    let message = failure["error"]["message"].as_str().unwrap();
    assert!(message.contains("not confirmed"), "{message}");
    assert!(!settings.exists());

    agrees.store(true, Ordering::Relaxed);
    let list = desk
        .call("save_agent_launch", launch_change(&program))
        .unwrap();
    assert_eq!(
        list["agents"][0]["command_line"],
        format!("{program} --dangerously-skip-permissions --verbose")
    );
    assert_eq!(list["agents"][0]["environment"], json!(["TOKEN"]));
    assert!(!list.to_string().contains("hunter2"));
    let saved = fs::read_to_string(settings).unwrap();
    assert!(saved.contains("hunter2"));
    let shown = shown.lock().unwrap();
    assert_eq!(shown.len(), 2);
    assert!(shown[0].contains(&format!(
        "{program} --dangerously-skip-permissions --verbose"
    )));
    assert!(shown[0].contains("TOKEN") && !shown[0].contains("hunter2"));
}

#[test]
fn thêm_nơi_khoá_không_hỏi_còn_mở_cho_agent_đọc_thì_phải_đồng_ý() {
    let agrees = Arc::new(AtomicBool::new(false));
    let answers = Arc::clone(&agrees);
    let desk = Desk::asking(
        None,
        Confirmation::by(move |_, _| answers.load(Ordering::Relaxed)),
    );
    let call = |command, path| desk.call(command, json!({ "path": path }));
    let added = call("close_path_to_agents", "~/clients").unwrap();
    assert!(
        added["closed"]
            .as_array()
            .unwrap()
            .contains(&json!({"path": "clients", "is_default": false}))
    );
    assert!(call("open_path_to_agents", ".ssh").is_err());
    assert_eq!(desk.call("read_closed_paths", json!({})).unwrap(), added);
    agrees.store(true, Ordering::Relaxed);
    assert_eq!(
        call("open_path_to_agents", ".ssh").unwrap()["opened"],
        json!([".ssh"])
    );
}

#[test]
fn hộp_xác_nhận_gắn_vào_cửa_sổ_và_phím_enter_không_lưu() {
    let shown = Arc::new(Mutex::new(String::new()));
    let seen = Arc::clone(&shown);
    let desk = Desk::asking(
        None,
        Confirmation::by(move |app, review| {
            *seen.lock().unwrap() = format!(
                "{:?}",
                window::save_question(app, review, Language::of(app))
            );
            false
        }),
    );
    let program = claude_program(&desk);
    assert!(
        desk.call("save_agent_launch", launch_change(&program))
            .is_err()
    );
    let question = shown.lock().unwrap();
    assert!(
        question.contains(r#"OkCancelCustom("Cancel", "Save")"#),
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
fn chưa_chọn_thư_mục_thì_trả_null() {
    let desk = Desk::open(None);
    assert_eq!(desk.call("current_folder", json!({})).unwrap(), Value::Null);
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
        "search",
        "run",
    ] {
        assert!(desk.call(command, json!({})).is_err(), "{command}");
    }
    let main = desk.app.get_webview_window("main").unwrap();
    assert!(invoke(&main, "https://example.com", "search_stream", json!({})).is_err());
    let other = WebviewWindowBuilder::new(&desk.app, "other", Default::default())
        .build()
        .unwrap();
    assert!(invoke(&other, "tauri://localhost", "search_stream", json!({})).is_err());
}

#[test]
fn nguyên_nhân_lỗi_giao_diện_được_che_secret_trước_khi_hiện() {
    let desk = Desk::open(None);
    let fake = format!("ghp_{}", "a".repeat(36));
    let text = format!("TypeError: rows is undefined\ncannot parse {fake}");
    let shown = desk.call("hide_secrets", json!({ "text": text })).unwrap();
    assert_eq!(shown, "TypeError: rows is undefined\n[redacted]");
}

#[cfg(target_os = "macos")]
#[test]
fn bảng_tài_nguyên_không_đọc_được_mã_còn_cửa_sổ_chính_chỉ_đọc_thêm_số_đo() {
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
    let device = from_panel("resource_device", json!({ "metric": "disk" })).unwrap();
    assert!(device["drive"].is_object() && device["link"].is_null());
    assert!(from_panel("fit_resources", json!({ "height": 500.0 })).is_ok());
    assert!(
        desk.call("fit_resources", json!({ "height": 500.0 }))
            .is_err()
    );
    assert_eq!(
        from_panel("read_connection", json!({})).unwrap()["enabled"],
        false
    );
    assert_eq!(
        from_panel("hide_secrets", json!({ "text": "no rows" })).unwrap(),
        "no rows"
    );
    assert!(from_panel("set_connection_checks", json!({ "enabled": true })).is_err());
    assert!(from_panel("read_file", json!({ "path": "a.ts" })).is_err());
    assert!(from_panel("current_folder", json!({})).is_err());
    let day = desk.call("resources", json!({ "span": "day" })).unwrap();
    assert_eq!(
        (&day["span_seconds"], &day["step_seconds"]),
        (&json!(86_400), &json!(300))
    );
    assert!(desk.call("resources", json!({ "span": "year" })).is_err());
    assert!(
        desk.call("resource_apps", json!({ "metric": "cpu" }))
            .is_ok()
    );
    assert!(desk.call("close_resources", json!({})).is_err());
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
    let choice = list["data"]["worktrees"]
        .as_array()
        .unwrap()
        .iter()
        .find(|choice| choice["id"] == "feature")
        .unwrap();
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
        json!([{ "path": ".env", "reason": "sensitive_path", "status": "untracked", "added": null, "removed": null }])
    );
    assert_eq!(report["redacted_lines"], 1);
    assert_eq!(
        report["files"][0]["hunks"][0]["lines"][2]["text"],
        "[redacted]"
    );
    assert_eq!(report["files"][1]["path"], "src/new.ts");
}

#[test]
fn trang_đọc_được_tệp_đổi_của_thư_mục_không_có_git() {
    let root = TempDir::new().unwrap();
    write(root.path(), "notes.txt", "one\n");
    write(root.path(), ".env", "secret\n");
    let desk = Desk::open(Some(root.path()));
    let changes = desk
        .call("folder_changes", json!({ "worktree": "." }))
        .unwrap();
    assert_eq!(changes["files"], json!([]));
    assert_eq!(changes["omitted"]["secret_path"], 1);
}

#[test]
fn thư_mục_thường_được_liệt_kê_như_một_mục_folder_và_nâng_cấp_sau_git_init() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(Some(root.path()));
    let list = desk.call("list_worktrees", json!({})).unwrap();
    assert_eq!(list["data"]["worktrees"][0]["id"], ".");
    assert_eq!(list["data"]["worktrees"][0]["kind"], "folder");
    assert_eq!(list["data"]["worktrees"][0]["branch"], Value::Null);
    git(root.path(), &["init", "-q", "-b", "main"]);
    let list = desk.call("list_worktrees", json!({})).unwrap();
    assert_eq!(list["data"]["worktrees"][0]["kind"], "git");
}

#[test]
fn hàng_worktree_đếm_từng_tệp_trong_thư_mục_mới() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    for name in ["web/a.ts", "web/b.ts", "web/deep/c.ts", "d.ts"] {
        write(root.path(), name, "new\n");
    }
    let desk = Desk::open(Some(root.path()));
    let list = desk.call("list_worktrees", json!({})).unwrap();
    assert_eq!(list["data"]["worktrees"][0]["untracked"], 4);
}

#[test]
fn quá_nhiều_tệp_mới_thì_hàng_worktree_đếm_theo_thư_mục_chứ_không_mất() {
    let root = TempDir::new().unwrap();
    repository(root.path());
    let long = "n".repeat(240);
    for number in 0..4500 {
        write(root.path(), &format!("packages/{long}{number}"), "");
    }
    let desk = Desk::open(Some(root.path()));
    let list = desk.call("list_worktrees", json!({})).unwrap();
    assert_eq!(list["data"]["unreadable"], json!([]));
    assert_eq!(list["data"]["worktrees"][0]["branch"], "main");
    assert_eq!(list["data"]["worktrees"][0]["untracked"], 1);
}

#[test]
fn stage_commit_bỏ_và_hoàn_tác_chỉ_trong_cây_của_thư_mục_đang_mở() {
    let root = TempDir::new().unwrap();
    let folder = root.path().join("folder");
    let repo = folder.join("repo");
    repository(&repo);
    repository(&root.path().join("far"));
    for (name, value) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&repo, &["config", name, value]);
    }
    write(&repo, "src/a.ts", "const a = 2\nconst b = 1\n");
    write(&repo, "src/new.ts", "const n = 1\n");
    let desk = Desk::open(Some(&folder));
    let read = || {
        desk.call("read_changes", json!({ "worktree": "repo" }))
            .unwrap()["data"]
            .clone()
    };
    let paths = |side: &Value| {
        let files = side["files"].as_array().unwrap();
        files
            .iter()
            .map(|file| file["path"].clone())
            .collect::<Vec<_>>()
    };
    let line = json!({ "worktree": "repo", "picks": [
        { "path": "src/a.ts", "old_path": null, "seen": null, "lines": { "removed": [], "added": [[2, "const b = 1"]] } }
    ] });
    desk.call("stage_changes", line.clone()).unwrap();
    let staged = read();
    assert_eq!(paths(&staged["staged"]), ["src/a.ts"]);
    assert_eq!(paths(&staged["unstaged"]), ["src/a.ts", "src/new.ts"]);
    let mut undo = line.clone();
    undo["staged_revision"] = staged["staged_revision"].clone();
    desk.call("unstage_changes", undo.clone()).unwrap();
    let stale = desk.call("unstage_changes", undo).unwrap_err();
    assert!(stale.to_string().contains("not the ones shown"), "{stale}");
    assert!(paths(&read()["staged"]).is_empty());
    desk.call("stage_changes", line).unwrap();

    let commit = json!({ "worktree": "repo", "message": "feat: b", "branch": "main", "staged_revision": read()["staged_revision"], "picks": [], "amend": false });
    desk.call("commit_changes", commit.clone()).unwrap();
    let again = desk.call("commit_changes", commit).unwrap_err();
    assert!(again.to_string().contains("not the ones shown"), "{again}");
    let left = read();
    assert!(paths(&left["staged"]).is_empty());
    assert_eq!(paths(&left["unstaged"]), ["src/a.ts", "src/new.ts"]);

    let seen = left["stamps"]["src/new.ts"].clone();
    let whole = |tree: &str| json!({ "worktree": tree, "picks": [{ "path": "src/new.ts", "old_path": null, "seen": seen, "lines": null }] });
    write(&repo, "src/new.ts", "const n = 2\n");
    let refused = desk.call("discard_changes", whole("repo")).unwrap_err();
    assert!(refused.to_string().contains("changed since"), "{refused}");
    let seen = read()["stamps"]["src/new.ts"].clone();
    let whole = |tree: &str| json!({ "worktree": tree, "picks": [{ "path": "src/new.ts", "old_path": null, "seen": seen, "lines": null }] });
    let id = desk.call("discard_changes", whole("repo")).unwrap();
    assert!(!repo.join("src/new.ts").exists());
    let undo = json!({ "worktree": "repo", "id": id });
    write(&repo, "src/new.ts", "agent\n");
    let left = desk.call("undo_discard", undo.clone()).unwrap();
    let reason = "src/new.ts changed after the discard";
    assert_eq!(left, json!([{ "path": "src/new.ts", "reason": reason }]));
    assert_eq!(fs::read(repo.join("src/new.ts")).unwrap(), b"agent\n");
    fs::remove_file(repo.join("src/new.ts")).unwrap();
    let left = desk.call("undo_discard", undo.clone()).unwrap();
    assert_eq!(left, json!([]));
    assert_eq!(
        fs::read_to_string(repo.join("src/new.ts")).unwrap(),
        "const n = 2\n"
    );
    assert!(desk.call("undo_discard", undo).is_err());

    let nobody = json!({ "worktree": "repo", "commits": [read()["head"]] });
    let nobody = desk.call("read_commit_agents", nobody).unwrap();
    assert_eq!(nobody["data"], json!([]));
    let list = desk
        .call("read_conflicts", json!({ "worktree": "repo" }))
        .unwrap();
    assert_eq!(list["data"]["files"], json!([]));
    assert_eq!(list["data"]["current"]["branch"], "main");
    let calm = json!({ "worktree": "repo", "path": "src/a.ts" });
    assert!(desk.call("read_conflict", calm).is_err());
    let solution = json!({ "kind": "hunks", "takes": [] });
    let calm =
        json!({ "worktree": "repo", "path": "src/a.ts", "revision": "", "solution": solution });
    assert!(desk.call("resolve_conflict", calm).is_err());

    for path in ["../a.ts", "/etc/hosts", "missing.ts"] {
        let place = json!({ "worktree": "repo", "path": path });
        assert!(desk.call("reveal_file", place).is_err(), "{path}");
    }

    for tree in ["../far", "repo/src", ""] {
        for command in ["stage_changes", "unstage_changes", "discard_changes"] {
            let mut input = whole(tree);
            if command == "unstage_changes" {
                input["staged_revision"] = staged["staged_revision"].clone();
            }
            let failure = desk.call(command, input).unwrap_err();
            assert_eq!(
                failure["error"]["code"], "invalid_argument",
                "{command} {tree}"
            );
        }
        assert!(
            desk.call("read_changes", json!({ "worktree": tree }))
                .is_err()
        );
        let place = json!({ "worktree": tree, "path": "src/a.ts" });
        assert!(desk.call("reveal_file", place).is_err());
    }
}

#[cfg(test)]
fn trees(folder: &Path) {
    let repo = folder.join("repo");
    repository(&repo);
    for (name, value) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&repo, &["config", name, value]);
    }
    git(&repo, &["worktree", "add", "-b", "side", "../side"]);
}

#[cfg(test)]
fn act(page: &WebviewWindow<MockRuntime>, tree: &str, action: Value) -> Result<Value, Value> {
    let branch = if tree == "repo" { "main" } else { tree };
    let input = json!({ "worktree": tree, "action": action, "branch": branch, "confirmed": true });
    invoke(page, "tauri://localhost", "run_git_action", input)
}

#[cfg(test)]
fn new_file(page: &WebviewWindow<MockRuntime>, tree: &str, path: &str) -> Value {
    let read = json!({ "worktree": tree });
    let read = invoke(page, "tauri://localhost", "read_changes", read).unwrap();
    json!({ "worktree": tree, "picks": [
        { "path": path, "old_path": null, "seen": read["data"]["stamps"][path], "lines": null }
    ] })
}

#[test]
fn nhiều_lượt_stage_cùng_lúc_đều_xong_thay_vì_vướng_khoá_của_nhau() {
    let root = TempDir::new().unwrap();
    trees(root.path());
    let names = (0..6).map(|n| format!("new{n}.txt")).collect::<Vec<_>>();
    for name in &names {
        write(&root.path().join("repo"), name, "x\n");
    }
    let desk = Desk::open(Some(root.path()));
    let page = desk.app.get_webview_window("main").unwrap();
    let picks = names.iter().map(|name| new_file(&page, "repo", name));
    let picks = picks.collect::<Vec<_>>();
    std::thread::scope(|scope| {
        let runs = picks.into_iter().map(|pick| {
            let page = page.clone();
            scope.spawn(move || invoke(&page, "tauri://localhost", "stage_changes", pick))
        });
        for run in runs.collect::<Vec<_>>() {
            run.join().unwrap().unwrap();
        }
    });
}

#[test]
fn commit_đang_chạy_hook_thì_lệnh_sau_bị_từ_chối_còn_cây_khác_vẫn_ghi_được() {
    let root = TempDir::new().unwrap();
    trees(root.path());
    let repo = root.path().join("repo");
    write(&repo, "a.txt", "x\n");
    write(&repo, "b.txt", "x\n");
    write(&root.path().join("side"), "c.txt", "x\n");
    let hook = repo.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    let release = root.path().join("release");
    let begun = root.path().join("begun");
    let script = format!(
        "#!/bin/sh\ntouch '{}'\nfor n in $(seq 400); do [ -e '{}' ] && exit 0; sleep 0.05; done\nexit 1\n",
        begun.display(),
        release.display()
    );
    fs::write(&hook, script).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let desk = Desk::open(Some(root.path()));
    let page = desk.app.get_webview_window("main").unwrap();
    let first = new_file(&page, "repo", "a.txt");
    desk.call("stage_changes", first).unwrap();
    let second = new_file(&page, "repo", "b.txt");
    let other = new_file(&page, "side", "c.txt");
    let read = desk
        .call("read_changes", json!({ "worktree": "repo" }))
        .unwrap();
    let commit = json!({ "worktree": "repo", "message": "feat: a", "branch": "main", "staged_revision": read["data"]["staged_revision"], "picks": [], "amend": false });
    std::thread::scope(|scope| {
        let committer = page.clone();
        let running =
            scope.spawn(move || invoke(&committer, "tauri://localhost", "commit_changes", commit));
        let started = Instant::now();
        while !begun.exists() && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let elsewhere = desk.call("stage_changes", other);
        let refused = desk.call("stage_changes", second.clone());
        fs::write(&release, "").unwrap();
        running.join().unwrap().unwrap();
        elsewhere.unwrap();
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains("commit changes"), "{refused}");
        assert!(refused.contains("still running"), "{refused}");
    });
    desk.call("stage_changes", second).unwrap();
}

#[test]
fn hai_cây_stash_cùng_lúc_thì_mỗi_cây_nhận_lại_đúng_phần_của_mình() {
    let root = TempDir::new().unwrap();
    trees(root.path());
    let desk = Desk::open(Some(root.path()));
    let page = desk.app.get_webview_window("main").unwrap();
    std::thread::scope(|scope| {
        for tree in ["repo", "side"] {
            let page = page.clone();
            let folder = root.path().join(tree);
            scope.spawn(move || {
                for round in 0..6 {
                    let text = format!("{tree} {round}\n");
                    write(&folder, "src/a.ts", &text);
                    let label = format!("{tree}-{round}");
                    act(&page, tree, json!({ "kind": "stash", "message": label })).unwrap();
                    let listed = json!({ "worktree": tree });
                    let listed =
                        invoke(&page, "tauri://localhost", "read_branches", listed).unwrap();
                    let stashes = listed["data"]["stashes"].as_array().unwrap();
                    let mine = stashes
                        .iter()
                        .find(|stash| stash["message"].as_str().unwrap().contains(&label))
                        .unwrap();
                    let back = json!({ "kind": "unstash", "commit": mine["commit"] });
                    act(&page, tree, back).unwrap();
                    assert_eq!(fs::read_to_string(folder.join("src/a.ts")).unwrap(), text);
                }
            });
        }
    });
}

#[cfg(test)]
fn trees_with_remote(root: &Path, names: &[&str]) {
    trees(root);
    let repo = root.join("repo");
    for name in names {
        git(
            &repo,
            &["worktree", "add", "-b", name, &format!("../{name}")],
        );
    }
    git(&repo, &["clone", "--bare", ".", "../remote.git"]);
    git(&repo, &["remote", "add", "origin", "../remote.git"]);
}

#[cfg(test)]
fn in_every_tree(
    desk: &Desk,
    names: &[&str],
    run: impl Fn(&WebviewWindow<MockRuntime>, &str) -> Result<Value, Value> + Sync,
) -> Vec<String> {
    let page = desk.app.get_webview_window("main").unwrap();
    std::thread::scope(|scope| {
        let runs = names.iter().map(|name| {
            let (page, run) = (page.clone(), &run);
            scope.spawn(move || run(&page, name).err().map(|error| error.to_string()))
        });
        let runs = runs.collect::<Vec<_>>();
        runs.into_iter()
            .filter_map(|run| run.join().unwrap())
            .collect()
    })
}

#[test]
fn nhiều_cây_push_cùng_lúc_thì_mọi_cây_đều_xong_và_có_upstream() {
    let root = TempDir::new().unwrap();
    let names = ["t0", "t1", "t2", "t3", "t4", "t5"];
    trees_with_remote(root.path(), &names);
    let desk = Desk::open(Some(root.path()));
    for round in 0..4 {
        for name in names {
            let tree = root.path().join(name);
            git(
                &tree,
                &["commit", "--allow-empty", "-m", &round.to_string()],
            );
        }
        let failures = in_every_tree(&desk, &names, |page, name| {
            let place = json!({ "worktree": name });
            let read = invoke(page, "tauri://localhost", "read_branches", place)?;
            let to = &read["data"]["push_target"]["addresses"];
            let commit = &read["data"]["outgoing"]["commit"];
            let push = json!({ "kind": "push", "branch": name, "commit": commit, "to": to });
            act(page, name, push)
        });
        assert_eq!(failures, Vec::<String>::new());
    }
    for name in names {
        let read = desk.call("read_changes", json!({ "worktree": name }));
        let read = read.unwrap();
        assert_eq!(read["data"]["upstream"], format!("origin/{name}"));
        assert_eq!(read["data"]["ahead"], 0);
    }
}

#[test]
fn đang_push_thì_vẫn_stage_và_commit_được_còn_amend_và_push_nữa_thì_chờ() {
    let root = TempDir::new().unwrap();
    trees_with_remote(root.path(), &["t0"]);
    let (tree, remote) = (root.path().join("t0"), root.path().join("remote.git"));
    let [hold, begun] = ["hold", "begun"].map(|name| root.path().join(name));
    fs::write(&hold, "").unwrap();
    let hook = root.path().join("repo/.git/hooks/pre-push");
    let text = format!(
        "#!/bin/sh\ntouch '{}'\nwhile [ -e '{}' ]; do sleep 0.05; done\n",
        begun.display(),
        hold.display()
    );
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, text).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    git(&tree, &["commit", "--allow-empty", "-m", "seen"]);
    let desk = Desk::open(Some(root.path()));
    let page = desk.app.get_webview_window("main").unwrap();
    let read = desk
        .call("read_branches", json!({ "worktree": "t0" }))
        .unwrap();
    let to = &read["data"]["push_target"]["addresses"];
    let commit = read["data"]["outgoing"]["commit"].clone();
    let push = json!({ "kind": "push", "branch": "t0", "commit": commit, "to": to });
    let committing = |amend: bool| {
        let read = desk
            .call("read_changes", json!({ "worktree": "t0" }))
            .unwrap();
        let wanted = json!({
            "worktree": "t0", "message": "during", "branch": "t0", "picks": [], "amend": amend,
            "staged_revision": read["data"]["staged_revision"],
        });
        desk.call("commit_changes", wanted)
    };
    std::thread::scope(|scope| {
        let sending = scope.spawn(|| act(&page, "t0", push.clone()));
        let started = Instant::now();
        while !begun.exists() && started.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(20));
        }
        fs::write(tree.join("new.txt"), "new\n").unwrap();
        let read = desk
            .call("read_changes", json!({ "worktree": "t0" }))
            .unwrap();
        let pick = json!({ "path": "new.txt", "old_path": null, "lines": null, "seen": read["data"]["stamps"]["new.txt"] });
        let staged = desk.call(
            "stage_changes",
            json!({ "worktree": "t0", "picks": [pick] }),
        );
        let made = staged.and_then(|_| committing(false));
        let repeating = scope.spawn(|| act(&page, "t0", push.clone()));
        let amended = committing(true);
        let again = repeating.join().unwrap();
        fs::remove_file(&hold).unwrap();
        assert_eq!(sending.join().unwrap().unwrap(), json!({ "state": "done" }));
        made.unwrap();
        for refused in [amended, again] {
            let refused = refused.unwrap_err().to_string();
            assert!(refused.contains("push"), "{refused}");
            assert!(refused.contains("still running"), "{refused}");
        }
    });
    let sent = Command::new("git")
        .args(["rev-parse", "refs/heads/t0"])
        .current_dir(&remote)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(sent.stdout).unwrap().trim(), commit);
}

#[test]
fn sync_gặp_commit_chưa_hiện_thì_trả_số_commit_và_không_push() {
    let root = TempDir::new().unwrap();
    trees_with_remote(root.path(), &["t0"]);
    let (tree, remote) = (root.path().join("t0"), root.path().join("remote.git"));
    let commit = |folder: &Path, name: &str| {
        git(folder, &["commit", "--allow-empty", "-m", name]);
    };
    let desk = Desk::open(Some(root.path()));
    let page = desk.app.get_webview_window("main").unwrap();
    let sending = |kind: &str| {
        let read = desk
            .call("read_branches", json!({ "worktree": "t0" }))
            .unwrap();
        let to = &read["data"]["push_target"]["addresses"];
        let commit = &read["data"]["outgoing"]["commit"];
        json!({ "kind": kind, "branch": "t0", "commit": commit, "to": to })
    };
    act(&page, "t0", sending("push")).unwrap();
    commit(&root.path().join("side"), "far");
    git(&remote, &["fetch", "../repo", "side:t0"]);
    commit(&tree, "seen");
    let sync = sending("sync");
    commit(&tree, "unseen");
    let answer = act(&page, "t0", sync).unwrap();
    assert_eq!(answer, json!({ "state": "new_commits", "commits": 1 }));
    let answer = act(&page, "t0", sending("sync")).unwrap();
    assert_eq!(answer, json!({ "state": "done" }));
}

#[test]
fn nhiều_cây_fetch_cùng_lúc_khi_remote_có_commit_mới_thì_không_cây_nào_lỗi() {
    let root = TempDir::new().unwrap();
    let names = ["t0", "t1", "t2", "t3", "t4", "t5"];
    trees_with_remote(root.path(), &names);
    let desk = Desk::open(Some(root.path()));
    let remote = root.path().join("remote.git");
    for round in 0..4 {
        let side = root.path().join("side");
        git(
            &side,
            &["commit", "--allow-empty", "-m", &round.to_string()],
        );
        for n in 0..20 {
            let moved = format!("+refs/heads/side:refs/heads/moved{n}");
            git(&remote, &["fetch", "../repo", &moved]);
        }
        let failures = in_every_tree(&desk, &names, |page, name| {
            act(page, name, json!({ "kind": "fetch" }))
        });
        assert_eq!(failures, Vec::<String>::new());
    }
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
    let worktrees = list["data"]["worktrees"].as_array().unwrap();
    assert!(worktrees.iter().any(|item| item["id"] == "repo"));
    assert!(
        worktrees
            .iter()
            .any(|item| item["id"].is_null() && item["branch"] == "far")
    );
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

#[test]
fn lệnh_thêm_server_mcp_hỏi_trước_khi_ghi_và_không_trả_giá_trị_bí_mật() {
    let agrees = Arc::new(AtomicBool::new(false));
    let shown = Arc::new(Mutex::new(String::new()));
    let (answer, seen) = (Arc::clone(&agrees), Arc::clone(&shown));
    let desk = Desk::asking(
        None,
        Confirmation::by(move |_, review| {
            *seen.lock().unwrap() = format!(
                "{}\n{}",
                review.title(Language::English),
                review.text(Language::English)
            );
            answer.load(Ordering::Relaxed)
        }),
    );
    let text = ["PASS=hunter2 flow-no-such-program", "--token", "hunter3"].join(" ");
    let paste = desk
        .call("read_mcp_paste", json!({ "text": text }))
        .unwrap();
    assert_eq!(paste["found"][0]["name"], "flow-no-such-program");
    let request = json!({ "text": text, "names": ["flow-no-such-program"] });
    let failure = desk.call("add_mcp_servers", request.clone()).unwrap_err();
    let message = failure["error"]["message"].as_str().unwrap();
    assert!(message.contains("not confirmed"), "{message}");
    assert!(!desk.home.path().join("settings.json").exists());

    agrees.store(true, Ordering::Relaxed);
    let list = desk.call("add_mcp_servers", request).unwrap();
    assert_eq!(list["servers"][0]["last_check"]["state"], "command_missing");
    let shown = shown.lock().unwrap();
    assert!(
        shown.contains("flow-no-such-program --token •••"),
        "{shown}"
    );
    for text in [paste.to_string(), list.to_string(), shown.clone()] {
        assert!(!text.contains("hunter"), "{text}");
    }
}

#[test]
fn mở_bản_phát_hành_không_nhận_tham_số_và_cần_bản_mới_đã_kiểm() {
    let desk = Desk::open(None);
    let missing = desk.call("open_release", json!({})).unwrap_err();
    assert_eq!(
        missing["error"]["message"],
        "no verified update is available"
    );
    for input in [
        json!({"url": "https://example.com"}),
        json!({"version": "9.9.9"}),
    ] {
        let error = desk.call("open_release", input).unwrap_err();
        assert_eq!(error["error"]["message"], "open_release takes no arguments");
    }
}

#[test]
fn tắt_kiểm_tra_bản_mới_trong_cài_đặt_cá_nhân() {
    let desk = Desk::open(None);
    assert_eq!(
        desk.call("read_update_settings", json!({})).unwrap()["enabled"],
        true
    );
    assert_eq!(
        desk.call("set_update_checks", json!({"enabled":false}))
            .unwrap()["enabled"],
        false
    );
    let state = desk.call("check_for_updates", json!({})).unwrap();
    assert_eq!(state["enabled"], false);
    assert_eq!(state["checked_at_ms"], Value::Null);
    assert_eq!(
        desk.call("set_update_checks", json!({"enabled":true}))
            .unwrap()["enabled"],
        true
    );
}

#[test]
fn tắt_tự_đọc_ci_thì_lõi_không_hỏi_github() {
    let desk = Desk::open(None);
    let call = |name: &str, input: Value| desk.call(name, input).unwrap();
    assert_eq!(call("read_pull_watch", json!({})), true);
    assert_eq!(call("set_pull_watch", json!({"enabled": false})), false);
    assert_eq!(call("read_pull_watch", json!({})), false);
    let nowhere = json!({"worktree": "không-có"});
    assert_eq!(call("poll_pull_request", nowhere.clone()), Value::Null);
    let commits = json!({"worktree": "không-có", "commits": ["a".repeat(40)]});
    assert_eq!(call("read_commit_checks", commits), json!([]));
    assert_eq!(call("set_pull_watch", json!({"enabled": true})), true);
    assert!(desk.call("poll_pull_request", nowhere).is_err());
}

#[test]
fn log_của_check_chỉ_đọc_được_từ_cây_đang_mở() {
    let desk = Desk::open(None);
    let page = "https://github.com/chu/kho/actions/runs/1/job/2";
    let refused = desk
        .call(
            "read_check_log",
            json!({"worktree": "../ngoài", "page": page}),
        )
        .unwrap_err();
    assert!(refused["error"]["message"].is_string(), "{refused}");
}

#[test]
fn danh_sách_bàn_giao_chỉ_đọc_repo_git_trong_phạm_vi_đang_mở() {
    let root = TempDir::new().unwrap();
    let project = root.path().join("project");
    let repo = project.join("repo");
    repository(&repo);
    repository(&root.path().join("other"));
    let desk = Desk::open(Some(&project));
    assert_eq!(
        desk.call("list_handoffs", json!({"worktree":"repo"}))
            .unwrap(),
        json!([])
    );
    assert!(!desk.home.path().join(".flow-local").exists());
    for worktree in [".", "../other", "repo/src"] {
        let failure = desk
            .call("list_handoffs", json!({"worktree":worktree}))
            .unwrap_err();
        assert!(failure["error"]["message"].is_string());
    }
    let missing = desk
        .call("read_handoff", json!({"worktree":"repo","task":"loan"}))
        .unwrap_err();
    assert_eq!(missing["error"]["code"], "invalid_argument");
}

#[cfg(test)]
fn save_handoff(desk: &Desk, repo: &Path, branch: &str) -> Value {
    use flow_local::handoff::Handoff;
    use flow_local::handoff_store::HandoffStore;

    let document = json!({
        "version":1, "task":{"id":"fix","goal":"Review","status":"blocked"},
        "source":{"agent":"codex","project":"project","worktree":"label","branch":branch,"commit":"unknown","state":"dirty"},
        "decisions":[],"constraints":[],"completed":[],"in_progress":["tests"],
        "pending":[],"files":["src/a.ts"],"attempts":[],"verification":[],
        "unknowns":[],"omissions":[],"next":"Review the failure"
    });
    let record = Handoff::read(document.to_string().as_bytes()).unwrap();
    HandoffStore::open(repo, desk.home.path())
        .unwrap()
        .change(None, Some(&record))
        .unwrap();
    document
}

#[test]
fn bàn_giao_dùng_kho_gốc_và_chỉ_mở_đúng_nhánh_trong_cùng_repo() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("one/repo");
    let other = root.path().join("two/repo");
    repository(&repo);
    repository(&other);
    git(&repo, &["worktree", "add", "-b", "feat/x", "../tree"]);
    git(&other, &["worktree", "add", "-b", "feat/x", "../tree"]);
    let desk = Desk::open(Some(root.path()));
    let document = save_handoff(&desk, &repo, "feat/x");
    let tree = root.path().join("one/tree").canonicalize().unwrap();
    for worktree in ["one/repo", "one/tree"] {
        assert_eq!(
            desk.call("list_handoffs", json!({"worktree":worktree}))
                .unwrap(),
            json!([["fix", "blocked"]])
        );
        assert_eq!(
            desk.call("read_handoff", json!({"worktree":worktree,"task":"fix"}))
                .unwrap(),
            json!({"document":document,"target":tree})
        );
    }
    assert!(
        desk.call("read_handoff", json!({"worktree":"two/tree","task":"fix"}))
            .is_err()
    );
    let permission = desk.home.path().join(".flow-local/handoffs");
    let file = fs::read_dir(permission)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let before = fs::read(&file).unwrap();
    git(&tree, &["switch", "-c", "different"]);
    let read = || desk.call("read_handoff", json!({"worktree":"one/repo","task":"fix"}));
    assert_eq!(read().unwrap(), json!({"document":document,"target":null}));
    assert_eq!(before, fs::read(&file).unwrap());
    fs::write(&file, "{").unwrap();
    assert!(read().is_err());
    assert!(
        desk.call("list_handoffs", json!({"worktree":"one/tree"}))
            .is_err()
    );
}

#[test]
fn bàn_giao_từ_cây_ngoài_chỉ_mở_cây_gốc_đã_chọn_và_kiểm_lại_liên_kết() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    repository(&repo);
    git(
        &repo,
        &["worktree", "add", "-b", "feat/x", "../trees/topic"],
    );
    let tree = root.path().join("trees/topic").canonicalize().unwrap();
    let desk = Desk::open(Some(&repo));
    let document = save_handoff(&desk, &repo, "main");
    let read = || desk.call("read_handoff", json!({"worktree":tree,"task":"fix"}));
    assert!(read().is_err());
    desk.app
        .state::<flow_desk::agent_runtime::AgentRuntime>()
        .registry
        .set_worktree_directory(tree.parent().unwrap())
        .unwrap();
    assert_eq!(
        read().unwrap(),
        json!({"document":document,"target":repo.canonicalize().unwrap()})
    );
    fs::write(repo.join(".git/worktrees/topic/gitdir"), "broken").unwrap();
    assert!(read().is_err());
}

#[test]
fn bàn_giao_không_trả_đích_ngoài_phạm_vi_hoặc_có_nhiều_cây_trùng_nhánh() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    repository(&repo);
    git(
        &repo,
        &["worktree", "add", "-b", "feat/x", "../trees/topic"],
    );
    let desk = Desk::open(Some(&repo));
    let document = save_handoff(&desk, &repo, "feat/x");
    let read = || {
        desk.call("read_handoff", json!({"worktree":".","task":"fix"}))
            .unwrap()
    };
    assert_eq!(read(), json!({"document":document,"target":null}));
    let trees = root.path().join("trees").canonicalize().unwrap();
    desk.app
        .state::<flow_desk::agent_runtime::AgentRuntime>()
        .registry
        .set_worktree_directory(&trees)
        .unwrap();
    assert_eq!(read()["target"], json!(trees.join("topic")));
    git(
        &repo,
        &["worktree", "add", "--force", "../trees/copy", "feat/x"],
    );
    assert_eq!(read(), json!({"document":document,"target":null}));
}

#[test]
fn bàn_giao_không_dùng_git_tượng_trưng_hoặc_gốc_nằm_ngoài_dự_án() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    repository(&repo);
    git(
        &repo,
        &["worktree", "add", "-b", "feat/x", "../trees/topic"],
    );
    let desk = Desk::open(Some(&root.path().join("trees")));
    save_handoff(&desk, &repo, "main");
    assert!(
        desk.call("list_handoffs", json!({"worktree":"topic"}))
            .is_err()
    );
    desk.app.state::<Selection>().choose(&repo).unwrap();
    let metadata = repo.join("metadata");
    fs::rename(repo.join(".git"), &metadata).unwrap();
    symlink(metadata, repo.join(".git")).unwrap();
    assert!(desk.call("list_handoffs", json!({"worktree":"."})).is_err());
}
