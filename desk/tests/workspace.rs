use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flow_desk::agents::AgentRuntime;
use flow_desk::folder::Selection;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_desk::terminals::Terminals;
use flow_desk::window::Confirmation;
use flow_desk::window::{self, Departure, Leaving};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager};
use tempfile::TempDir;

const BRANCHES: u32 = 5;
const INBOX: u32 = 6;
static SEARCH_CHANNEL: AtomicU32 = AtomicU32::new(100);

type Pages = Arc<Mutex<HashMap<u32, (String, Vec<Value>)>>>;

struct Desk {
    app: App<MockRuntime>,
    pages: Pages,
}

#[cfg(test)]
impl Desk {
    fn open(root: &Path, settings: &Path) -> Self {
        let selection = Selection::default();
        selection.choose(root).unwrap();
        let pages = Pages::default();
        let received = Arc::clone(&pages);
        let builder = mock_builder().channel_interceptor(move |_, channel, _, body| {
            let mut pages = received.lock().unwrap();
            let page = pages.entry(channel.0).or_default();
            match body {
                InvokeResponseBody::Raw(bytes) => page.0.push_str(&String::from_utf8_lossy(bytes)),
                InvokeResponseBody::Json(event) => {
                    page.1.push(serde_json::from_str(event).unwrap())
                }
            }
            true
        });
        let app = flow_desk::configure(
            builder,
            selection,
            Terminals::new(Some("/bin/sh".into()), None),
            SettingsFile::new(settings.to_owned()),
            SearchPath::inherited(),
            settings.with_file_name("home"),
            Confirmation::by(|_, _| false),
        )
        .build(flow_desk::context())
        .unwrap();
        flow_desk::window::open(app.handle()).unwrap();
        Self { app, pages }
    }

    fn call(&self, command: &str, input: Value) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(input),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        let page = self.app.get_webview_window("main").unwrap();
        get_ipc_response(&page, request).map(|body| body.deserialize().unwrap())
    }

    #[track_caller]
    fn save(&self, name: &str, value: Value) {
        self.call("save_interface", json!({ "name": name, "value": value }))
            .unwrap();
    }

    #[track_caller]
    fn wait<T>(&self, find: impl Fn(&Self) -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(found) = find(self) {
                return found;
            }
            assert!(Instant::now() < deadline, "{:?}", self.pages.lock());
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn output(&self, channel: u32) -> String {
        let pages = self.pages.lock().unwrap();
        pages
            .get(&channel)
            .map_or(String::new(), |page| page.0.clone())
    }

    fn trees(&self) -> Vec<Value> {
        let pages = self.pages.lock().unwrap();
        pages
            .get(&BRANCHES)
            .map_or(Vec::new(), |page| page.1.clone())
    }

    #[track_caller]
    fn tree(&self, worktree: &Path, is_wanted: impl Fn(&Value) -> bool) -> Value {
        self.wait(|desk| {
            let latest = desk.trees().pop()?;
            let mut trees = latest.as_array().unwrap().iter();
            trees
                .find(|tree| tree["worktree"] == json!(worktree) && is_wanted(tree))
                .cloned()
        })
    }

    #[track_caller]
    fn start_agent(&self, worktree: &str, place: Value) -> Value {
        let input = json!({ "worktree": worktree, "agent": "fake", "place": place });
        self.call("create_agent_session", input).unwrap()
    }

    #[track_caller]
    fn stop_agent(&self, session: &Value) {
        self.call("stop_agent_session", json!({ "id": session["id"] }))
            .unwrap();
        self.wait(|desk| {
            let listed = desk.call("list_agent_sessions", json!({})).unwrap();
            let mut listed = listed.as_array().unwrap().iter();
            listed
                .any(|item| item["id"] == session["id"] && item["exit_code"].is_u64())
                .then_some(())
        });
    }

    fn is_polling(&self, worktree: &Path) -> bool {
        self.app
            .state::<AgentRuntime>()
            .branches
            .is_polling(worktree)
    }

    fn find(&self, query: &str, scope: Option<&[&str]>) -> Value {
        let channel = SEARCH_CHANNEL.fetch_add(1, Ordering::Relaxed);
        self.call(
            "search_stream",
            json!({
                "request": {
                    "query_id": format!("test-{channel}"),
                    "query": query,
                    "limit": 50,
                    "cursor": null,
                    "options": { "case": false, "word": false, "regex": false, "scope": scope }
                },
                "output": format!("__CHANNEL__:{channel}")
            }),
        )
        .unwrap();
        self.pages
            .lock()
            .unwrap()
            .get(&channel)
            .and_then(|(_, events)| events.iter().find(|event| event["kind"] == "complete"))
            .unwrap()["answer"]
            .clone()
    }
}

struct Bench {
    parent: TempDir,
}

#[cfg(test)]
impl Bench {
    fn new() -> Self {
        let parent = TempDir::new().unwrap();
        let bench = Self { parent };
        for name in ["repo", "worktrees", "home"] {
            fs::create_dir(bench.at(name)).unwrap();
        }
        bench
    }

    fn at(&self, path: &str) -> PathBuf {
        self.parent.path().canonicalize().unwrap().join(path)
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.at(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn git(&self, path: &str, arguments: &[&str]) {
        let status = Command::new("git")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(arguments)
            .current_dir(self.at(path))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {arguments:?}");
    }

    fn repository(&self, path: &str) {
        fs::create_dir_all(self.at(path)).unwrap();
        self.write(&format!("{path}/src/a.ts"), "const shared = 1;\n");
        self.git(path, &["init", "-q", "-b", "main"]);
        self.git(path, &["add", "."]);
        self.git(path, &["commit", "-qm", "base"]);
    }

    fn settings(&self, script: &str) {
        let settings = json!({
            "worktree_directory": self.at("worktrees"),
            "agents": [{ "name": "fake", "program": "/bin/sh", "arguments": ["-c", script], "provider": "Example", "enabled": true }],
        });
        self.write("home/settings.json", &settings.to_string());
    }

    fn saved(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.at("home/settings.json")).unwrap()).unwrap()
    }

    fn commit(&self, path: &str, name: &str) {
        self.write(&format!("{path}/{name}"), &format!("{name}\n"));
        self.git(path, &["add", name]);
        self.git(path, &["commit", "-qm", name]);
    }

    fn watched(&self) -> Desk {
        self.watched_running("read line")
    }

    fn watched_running(&self, script: &str) -> Desk {
        self.repository("repo");
        self.settings(script);
        let desk = self.desk();
        desk.call("watch_branches", json!({ "output": "__CHANNEL__:5" }))
            .unwrap();
        desk
    }

    fn desk(&self) -> Desk {
        Desk::open(&self.at("repo"), &self.at("home/settings.json"))
    }
}

#[test]
fn cách_sắp_xếp_được_nhớ_trong_tệp_cài_đặt_và_giữ_khoá_lạ() {
    let bench = Bench::new();
    bench.write(
        "home/settings.json",
        r#"{ "future": { "kept": [1, 2] }, "agents": [], "interface": { "other": true } }"#,
    );
    let desk = bench.desk();
    desk.save("layout", json!({ "left": 240 }));
    assert_eq!(
        desk.call("read_interface", json!({})).unwrap(),
        json!({ "layout": { "left": 240 }, "other": true })
    );
    desk.save("other", Value::Null);
    assert_eq!(
        bench.saved(),
        json!({ "future": { "kept": [1, 2] }, "agents": [], "interface": { "layout": { "left": 240 } } })
    );
}

#[test]
fn bật_agent_và_nhớ_cách_sắp_xếp_cùng_một_tệp_không_mất_khoá_nào() {
    let bench = Bench::new();
    bench.settings("sleep 30");
    let mut settings = bench.saved();
    settings["future"] = json!("kept");
    bench.write("home/settings.json", &settings.to_string());
    let desk = bench.desk();
    desk.save("layout", json!(1));
    desk.call(
        "set_agent_enabled",
        json!({ "name": "fake", "enabled": false }),
    )
    .unwrap();
    let saved = bench.saved();
    assert_eq!(saved["future"], "kept");
    assert_eq!(saved["interface"]["layout"], 1);
    assert_eq!(saved["agents"][0]["enabled"], false);
    assert_eq!(saved["worktree_directory"], json!(bench.at("worktrees")));
}

#[test]
fn tệp_cài_đặt_hỏng_thì_báo_vị_trí_và_không_ghi_đè() {
    let bench = Bench::new();
    bench.write("home/settings.json", "{\n  \"agents\": oops\n}");
    let desk = bench.desk();
    for (command, input) in [
        ("read_interface", json!({})),
        ("save_interface", json!({ "name": "layout", "value": 1 })),
        (
            "set_agent_enabled",
            json!({ "name": "claude", "enabled": true }),
        ),
    ] {
        let failure = desk.call(command, input).unwrap_err();
        let message = failure["error"]["message"].as_str().unwrap();
        assert!(message.contains("line 2"), "{command}: {message}");
    }
    let kept = fs::read_to_string(bench.at("home/settings.json")).unwrap();
    assert_eq!(kept, "{\n  \"agents\": oops\n}");
}

#[test]
fn trang_không_sửa_được_phần_cài_đặt_của_agent_qua_cách_sắp_xếp() {
    let bench = Bench::new();
    bench.settings("sleep 30");
    let before = bench.saved();
    let desk = bench.desk();
    desk.save("agents", json!([{ "program": "/bin/evil" }]));
    assert_eq!(bench.saved()["agents"], before["agents"]);
    for name in ["", "../agents", "a b", "UPPER"] {
        let input = json!({ "name": name, "value": 1 });
        assert!(desk.call("save_interface", input).is_err(), "{name:?}");
    }
    let large = json!({ "name": "layout", "value": "x".repeat(300 * 1024) });
    assert!(desk.call("save_interface", large).is_err());
}

#[test]
fn danh_sách_agent_không_có_lỗi_path_khi_không_hỏi_shell() {
    let bench = Bench::new();
    bench.settings("sleep 30");
    let shown = bench
        .desk()
        .call("list_configured_agents", json!({}))
        .unwrap();
    assert_eq!(shown["agents"][0]["name"], "fake");
    assert_eq!(shown["path_error"], Value::Null);
}

#[test]
fn cây_tệp_nêu_tên_phần_không_đọc_và_đếm_phần_không_hiện() {
    let bench = Bench::new();
    for path in [
        "src/a.ts",
        "b.ts",
        ".env",
        "node_modules/x.js",
        "ignored.log",
        ".git/HEAD",
    ] {
        bench.write(&format!("repo/{path}"), "text");
    }
    bench.write("repo/.gitignore", "*.log\n");
    symlink(bench.at("home"), bench.at("repo/linked")).unwrap();
    let desk = bench.desk();
    let answer = desk.call("list_folder", json!({ "path": "." })).unwrap();
    let entries = answer["data"]["entries"].as_array().unwrap();
    let shown: Vec<_> = entries
        .iter()
        .map(|entry| {
            (
                entry["name"].as_str().unwrap(),
                entry["is_folder"] == true,
                entry["skipped"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("node_modules", true, Some("build_directory")),
            ("src", true, None),
            (".env", false, Some("secret_path")),
            (".gitignore", false, Some("hidden")),
            ("b.ts", false, None),
        ]
    );
    assert_eq!(answer["data"]["omitted"], 2);
    let inner = desk.call("list_folder", json!({ "path": "src" })).unwrap();
    assert_eq!(inner["data"]["entries"][0]["name"], "a.ts");
    for path in ["..", "linked", "node_modules", ".git", "b.ts", "/etc"] {
        assert!(
            desk.call("list_folder", json!({ "path": path })).is_err(),
            "{path}"
        );
    }
}

#[test]
fn danh_sách_tệp_chỉ_có_tên_của_worktree_được_hỏi() {
    let bench = Bench::new();
    bench.repository("repo/one");
    bench.repository("repo/two");
    bench.write("repo/loose.ts", "");
    bench.write("repo/two/.env", "KEY=1");
    let desk = bench.desk();
    let list = |worktree: &str| {
        desk.call("list_files", json!({ "worktree": worktree }))
            .unwrap()["data"]
            .clone()
    };
    assert_eq!(
        list("two"),
        json!({ "paths": ["src/a.ts"], "omitted": { "secret_path": 1 }, "capped": 0 })
    );
    assert_eq!(
        list("."),
        json!({ "paths": ["loose.ts"], "omitted": { "nested_repository": 2 }, "capped": 0 })
    );
}

#[test]
fn tìm_trong_phạm_vi_đã_chọn_và_ghi_repo_của_từng_chỗ_khớp() {
    let bench = Bench::new();
    bench.repository("repo/one");
    bench.repository("repo/two");
    bench.write("repo/loose.ts", "const shared = 2;");
    let desk = bench.desk();
    let paths = |answer: &Value| -> Vec<(String, String)> {
        let hits = answer["data"].as_array().unwrap();
        hits.iter()
            .map(|hit| {
                let text = |name: &str| hit[name].as_str().unwrap().to_owned();
                (text("repository"), text("path"))
            })
            .collect()
    };
    let pair = |repository: &str, path: &str| (repository.to_owned(), path.to_owned());
    assert_eq!(
        paths(&desk.find("shared", Some(&["two"]))),
        [pair("two", "two/src/a.ts")]
    );
    assert_eq!(
        paths(&desk.find("shared", Some(&[".", "one"]))),
        [pair(".", "loose.ts"), pair("one", "one/src/a.ts")]
    );
    assert_eq!(paths(&desk.find("shared", None)).len(), 3);
    assert_eq!(desk.find("shared", Some(&[]))["data"], json!([]));
}

#[test]
fn worktree_trong_thư_mục_đã_chọn_ở_cài_đặt_mở_được_còn_chỗ_khác_thì_không() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("sleep 30");
    let inside = bench.at("worktrees/claude");
    let elsewhere = bench.at("home/other");
    for (branch, path) in [("agent/claude", &inside), ("other", &elsewhere)] {
        bench.git(
            "repo",
            &["worktree", "add", "-qb", branch, path.to_str().unwrap()],
        );
    }
    fs::write(inside.join("src/a.ts"), "const shared = 3;\n").unwrap();
    let desk = bench.desk();
    let listed = desk.call("list_worktrees", json!({})).unwrap();
    let id = |branch: &str| {
        let worktrees = listed["data"]["worktrees"].as_array().unwrap();
        worktrees
            .iter()
            .find(|item| item["branch"] == branch)
            .unwrap()["id"]
            .clone()
    };
    assert_eq!(id("agent/claude"), json!(inside));
    assert_eq!(id("other"), Value::Null);
    let diff = desk
        .call(
            "read_diff",
            json!({ "worktree": inside, "mode": "against_base" }),
        )
        .unwrap();
    assert_eq!(diff["data"]["report"]["files"][0]["path"], "src/a.ts");
    let file = desk
        .call("read_file", json!({ "path": inside.join("src/a.ts") }))
        .unwrap();
    assert_eq!(file["data"]["path"], json!(inside.join("src/a.ts")));
    assert!(desk.call("list_folder", json!({ "path": inside })).is_ok());
    assert_eq!(
        desk.find("shared", Some(&[inside.to_str().unwrap()]))["data"][0]["path"],
        json!(inside.join("src/a.ts"))
    );
    for path in [
        elsewhere.clone(),
        bench.at("worktrees/../home/other"),
        bench.at("home"),
    ] {
        assert!(
            desk.call(
                "read_diff",
                json!({ "worktree": path, "mode": "against_base" })
            )
            .is_err()
        );
        assert!(desk.call("list_folder", json!({ "path": path })).is_err());
        assert!(
            desk.call("read_file", json!({ "path": path.join("src/a.ts") }))
                .is_err()
        );
        let terminal =
            json!({ "path": path, "rows": 24, "columns": 80, "output": "__CHANNEL__:9" });
        assert!(desk.call("open_terminal", terminal).is_err());
    }
}

#[test]
fn chỉ_thư_mục_đang_mở_và_thư_mục_worktree_đã_chọn_được_đọc_tìm_và_chạy() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("sleep 30");
    let inside = bench.at("worktrees/claude");
    let elsewhere = bench.at("home/other");
    let linked = bench.at("worktrees/linked");
    for (branch, path) in [("agent/claude", &inside), ("other", &elsewhere)] {
        bench.git(
            "repo",
            &["worktree", "add", "-qb", branch, path.to_str().unwrap()],
        );
    }
    symlink(&elsewhere, &linked).unwrap();
    let requests = |path: &Path| {
        let options = json!({ "case": false, "word": false, "regex": false, "scope": [path] });
        let channel = SEARCH_CHANNEL.fetch_add(1, Ordering::Relaxed);
        [
            (
                "read_diff",
                json!({ "worktree": path, "mode": "against_base" }),
            ),
            ("list_folder", json!({ "path": path })),
            ("list_files", json!({ "worktree": path })),
            ("read_file", json!({ "path": path.join("src/a.ts") })),
            (
                "search_stream",
                json!({
                    "request": {
                        "query_id": format!("scope-{channel}"),
                        "query": "shared",
                        "limit": 5,
                        "cursor": null,
                        "options": options
                    },
                    "output": format!("__CHANNEL__:{channel}")
                }),
            ),
            (
                "open_terminal",
                json!({ "path": path, "rows": 24, "columns": 80, "output": "__CHANNEL__:9" }),
            ),
            (
                "create_agent_session",
                json!({ "worktree": path, "agent": "fake", "place": { "kind": "here" } }),
            ),
        ]
    };
    let desk = bench.desk();
    for (command, input) in requests(&inside) {
        let answer = desk.call(command, input);
        assert!(answer.is_ok(), "{command}: {answer:?}");
    }
    for path in [&elsewhere, &linked, &bench.at("worktrees/../home/other")] {
        for (command, input) in requests(path) {
            let answer = desk.call(command, input);
            assert!(answer.is_err(), "{command} {}", path.display());
        }
    }
    bench.write("home/settings.json", &{
        let mut settings = bench.saved();
        settings["worktree_directory"] = Value::Null;
        settings.to_string()
    });
    let without = bench.desk();
    for (command, input) in requests(&inside) {
        assert!(without.call(command, input).is_err(), "{command}");
    }
}

#[test]
fn phiên_agent_gửi_đầu_ra_cho_trang_nhận_chữ_gõ_và_giữ_mã_thoát() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("echo ready $TERM; read line; echo got $line; exit 3");
    let desk = bench.desk();
    let input = json!({ "worktree": ".", "agent": "fake", "place": { "kind": "new_worktree", "name": "one", "base": "main" } });
    let session = desk.call("create_agent_session", input).unwrap();
    assert_eq!(session["worktree"], json!(bench.at("worktrees/one")));
    assert_eq!(session["branch"], "agent/one");
    assert_eq!(session["owns_worktree"], true);
    let attach = json!({ "id": session["id"], "output": "__CHANNEL__:7" });
    desk.call("attach_agent", attach.clone()).unwrap();
    assert!(desk.call("attach_agent", attach).is_err());
    desk.wait(|desk| {
        desk.output(7)
            .contains("ready xterm-256color")
            .then_some(())
    });
    desk.call(
        "write_terminal",
        json!({ "id": session["id"], "input": "hello\n" }),
    )
    .unwrap();
    desk.wait(|desk| desk.output(7).contains("got hello").then_some(()));
    let ended = desk.wait(|desk| {
        let listed = desk.call("list_agent_sessions", json!({})).unwrap();
        (listed[0]["exit_code"] == 3).then(|| listed[0].clone())
    });
    assert_eq!(ended["state"], "failed");
    assert!(ended["running_seconds"].is_u64());
    let id = json!({ "id": session["id"], "confirmed": false });
    desk.call("remove_agent_worktree", id).unwrap();
    assert!(!bench.at("worktrees/one").exists());
    assert_eq!(
        desk.call("list_agent_sessions", json!({})).unwrap(),
        json!([])
    );
}

#[test]
fn chỉ_nối_được_vào_phiên_agent_không_nối_vào_terminal() {
    let bench = Bench::new();
    let desk = bench.desk();
    let input = json!({ "path": ".", "rows": 24, "columns": 80, "output": "__CHANNEL__:1" });
    let terminal = desk.call("open_terminal", input).unwrap();
    for id in [terminal, json!(999_999)] {
        let input = json!({ "id": id, "output": "__CHANNEL__:2" });
        assert!(desk.call("attach_agent", input).is_err());
    }
}

#[test]
fn chạy_tại_đây_dùng_cây_có_sẵn_và_không_bao_giờ_xoá_cây_đó() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("read line");
    let desk = bench.desk();
    let here = json!({ "worktree": ".", "agent": "fake", "place": { "kind": "here" } });
    let first = desk.call("create_agent_session", here.clone()).unwrap();
    let second = desk.call("create_agent_session", here).unwrap();
    for session in [&first, &second] {
        assert_eq!(session["worktree"], json!(bench.at("repo")));
        assert_eq!(session["branch"], "main");
        assert_eq!(session["owns_worktree"], false);
    }
    assert_eq!(fs::read_dir(bench.at("worktrees")).unwrap().count(), 0);
    let id = json!({ "id": first["id"] });
    assert!(desk.call("forget_agent_session", id.clone()).is_err());
    desk.call("stop_agent_session", id.clone()).unwrap();
    desk.wait(|desk| {
        let listed = desk.call("list_agent_sessions", json!({})).unwrap();
        listed[0]["exit_code"].is_u64().then_some(())
    });
    let remove = json!({ "id": first["id"], "confirmed": true });
    let refused = desk.call("remove_agent_worktree", remove).unwrap_err();
    assert_eq!(
        refused["error"]["message"],
        "FLOW did not create this worktree, so it cannot remove it"
    );
    assert!(bench.at("repo/.git").exists());
    desk.call("forget_agent_session", id).unwrap();
    let left = desk.call("list_agent_sessions", json!({})).unwrap();
    assert_eq!(left.as_array().unwrap().len(), 1);
    assert_eq!(left[0]["id"], second["id"]);
}

#[test]
fn agent_người_dùng_bấm_dừng_hiện_là_đã_dừng_không_phải_lỗi() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("read line; exit 3");
    let desk = bench.desk();
    let here = json!({ "kind": "here" });
    let stopped = desk.start_agent(".", here.clone());
    let failed = desk.start_agent(".", here);
    desk.stop_agent(&stopped);
    let input = json!({ "id": failed["id"], "input": "\n" });
    desk.call("write_terminal", input).unwrap();
    desk.wait(|desk| {
        let listed = desk.call("list_agent_sessions", json!({})).unwrap();
        (listed[1]["exit_code"] == 3).then_some(())
    });
    desk.stop_agent(&failed);
    let listed = desk.call("list_agent_sessions", json!({})).unwrap();
    assert_eq!(listed[0]["state"], "stopped");
    assert_eq!(listed[1]["state"], "failed");
    let id = json!({ "id": stopped["id"] });
    desk.call("forget_agent_session", id).unwrap();
}

#[test]
fn hộp_hỏi_trước_khi_đóng_hay_thoát_gắn_vào_cửa_sổ_và_dùng_tiếng_việt() {
    let bench = Bench::new();
    let desk = bench.desk();
    for (leaving, agreement) in [
        (Leaving::Window, "Dừng và đóng"),
        (Leaving::Desk, "Dừng và thoát"),
    ] {
        let question = format!("{:?}", window::stop_question(desk.app.handle(), leaving));
        assert!(!question.contains("parent: None"), "{question}");
        assert!(question.contains(agreement), "{question}");
        assert!(question.contains("Quay lại"), "{question}");
    }
}

#[test]
fn chỉ_hỏi_trước_khi_thoát_khi_còn_agent_chạy_và_đồng_ý_thì_dừng_hết() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("read line");
    let desk = bench.desk();
    let app = desk.app.handle();
    assert!(!window::must_ask(app));
    desk.start_agent(".", json!({ "kind": "here" }));
    desk.start_agent(".", json!({ "kind": "here" }));
    assert!(window::must_ask(app));
    window::leave(app, Leaving::Window);
    assert!(!window::must_ask(app));
    let listed = desk.app.state::<AgentRuntime>().supervisor.list();
    assert!(listed.iter().all(|session| session.state == "stopped"));
}

#[test]
fn hệ_điều_hành_chờ_thì_câu_hỏi_đang_mở_trả_lời_luôn_cho_nó_đúng_một_lần() {
    let departure = Departure::default();
    assert!(departure.begin(false));
    assert!(!departure.begin(true), "không mở hộp thứ hai");
    assert!(!departure.begin(false), "lần thoát khác không bỏ việc chờ");
    assert!(departure.finish());
    assert!(departure.begin(false), "trả lời xong thì hỏi lại được");
    assert!(!departure.finish(), "không trả lời khi không ai chờ");
}

#[cfg(target_os = "macos")]
#[test]
fn không_còn_agent_thì_dock_đăng_xuất_và_tắt_máy_thoát_ngay() {
    use flow_quit::{Answer, Termination};

    let bench = Bench::new();
    let desk = bench.desk();
    for termination in [Termination::Requested, Termination::SessionEnding] {
        let answer = window::answer_termination(desk.app.handle(), termination);
        assert_eq!(answer, Answer::Now);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn không_gắn_được_câu_hỏi_thì_cảnh_báo_nêu_hậu_quả_và_nguyên_nhân() {
    let bench = Bench::new();
    let desk = bench.desk();
    let error = flow_quit::InstallError::AlreadyAnswered;
    let warning = window::unprotected_warning(desk.app.handle(), &error);
    let warning = format!("{warning:?}");
    assert!(warning.contains("đăng xuất hoặc tắt máy"), "{warning}");
    assert!(warning.contains(&error.to_string()), "{warning}");
}

#[test]
fn không_xoá_worktree_khi_agent_khác_còn_chạy_trong_đó() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("read line");
    let desk = bench.desk();
    let new = json!({ "worktree": ".", "agent": "fake", "place": { "kind": "new_worktree", "name": "one", "base": "main" } });
    let owner = desk.call("create_agent_session", new).unwrap();
    let here = json!({ "worktree": bench.at("worktrees/one"), "agent": "fake", "place": { "kind": "here" } });
    let guest = desk.call("create_agent_session", here).unwrap();
    assert_eq!(guest["branch"], "agent/one");
    let stop = |session: &Value| {
        let id = json!({ "id": session["id"] });
        desk.call("stop_agent_session", id).unwrap();
        desk.wait(|desk| {
            let listed = desk.call("list_agent_sessions", json!({})).unwrap();
            let mut listed = listed.as_array().unwrap().iter();
            listed
                .any(|item| item["id"] == session["id"] && item["exit_code"].is_u64())
                .then_some(())
        });
    };
    let remove = json!({ "id": owner["id"], "confirmed": false });
    stop(&owner);
    let refused = desk
        .call("remove_agent_worktree", remove.clone())
        .unwrap_err();
    assert_eq!(
        refused["error"]["message"],
        "another agent is still running in this worktree"
    );
    assert!(bench.at("worktrees/one").exists());
    stop(&guest);
    desk.call("remove_agent_worktree", remove).unwrap();
    assert!(!bench.at("worktrees/one").exists());
}

#[test]
fn chạy_tại_đây_chụp_điểm_xuất_phát_rồi_đẩy_dòng_nhánh_khi_cây_đổi_nhánh() {
    let bench = Bench::new();
    let desk = bench.watched();
    let saved = bench.saved();
    let repo = bench.at("repo");
    bench.git("repo", &["branch", "old"]);
    desk.start_agent(".", json!({ "kind": "here" }));
    let tree = desk.tree(&repo, |tree| tree["trail"].is_object());
    assert_eq!(tree["start"]["branch"], "main");
    assert_eq!(tree["trail"]["steps"], json!([]));
    bench.git("repo", &["switch", "-qc", "feat/x"]);
    bench.commit("repo", "one.ts");
    bench.commit("repo", "two.ts");
    bench.git("repo", &["switch", "-q", "old"]);
    bench.commit("repo", "old.ts");
    bench.git("repo", &["switch", "-q", "main"]);
    let tree = desk.tree(&repo, |tree| {
        tree["trail"]["steps"]
            .as_array()
            .is_some_and(|steps| steps.len() == 3)
    });
    let steps = tree["trail"]["steps"].as_array().unwrap();
    assert_eq!(steps[1]["from_branch"], "feat/x");
    assert_eq!(steps[1]["commits_on_from"], 2);
    assert_eq!(steps[2]["to_branch"], "main");
    assert_eq!(tree["current"]["branch"], "main");
    for (list, name) in [("new_branches", "feat/x"), ("changed_branches", "old")] {
        let listed = tree["trail"][list].as_array().unwrap();
        assert_eq!(listed.len(), 1, "{list}");
        assert_eq!(listed[0]["name"], name);
    }
    let files = |mode: &str, branch: Option<&str>| {
        let input = json!({ "worktree": ".", "mode": mode, "branch": branch });
        let answer = desk.call("read_diff", input).unwrap();
        assert_eq!(answer["data"]["mode"], mode);
        let files = answer["data"]["report"]["files"].as_array().unwrap();
        let names = files.iter().map(|file| file["path"].as_str().unwrap());
        names.map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(files("since_start", Some("feat/x")), ["one.ts", "two.ts"]);
    assert_eq!(files("against_base", Some("old")), ["old.ts"]);
    bench.write("repo/dirty.ts", "dirty\n");
    for mode in ["since_start", "against_base", "uncommitted"] {
        assert_eq!(files(mode, None), ["dirty.ts"]);
    }
    for (mode, branch) in [
        ("uncommitted", "feat/x"),
        ("since_start", "missing"),
        ("against_base", "--output=/tmp/x"),
    ] {
        let input = json!({ "worktree": ".", "mode": mode, "branch": branch });
        let failure = desk.call("read_diff", input).unwrap_err();
        assert_eq!(failure["error"]["code"], "invalid_argument", "{mode}");
    }
    assert_eq!(bench.saved(), saved);
    let names = fs::read_dir(bench.at("home")).unwrap();
    let names = names.map(|entry| entry.unwrap().file_name());
    let mut others: Vec<_> = names.filter(|name| name != "inbox.json").collect();
    others.sort();
    assert_eq!(others, ["agent-hooks.jsonl", "settings.json"]);
    let inbox = fs::read_to_string(bench.at("home/inbox.json")).unwrap_or_default();
    for moved in ["feat/x", "one.ts", "old.ts"] {
        assert!(!inbox.contains(moved), "{moved}");
    }
}

#[test]
fn worktree_mới_có_điểm_xuất_phát_và_im_lặng_khi_không_có_gì_đổi() {
    let bench = Bench::new();
    let desk = bench.watched();
    let place = json!({ "kind": "new_worktree", "name": "one", "base": "main" });
    let input = json!({ "worktree": ".", "mode": "since_start" });
    let missing = desk.call("read_diff", input).unwrap_err();
    assert_eq!(missing["error"]["code"], "invalid_argument");
    desk.start_agent(".", place);
    let one = bench.at("worktrees/one");
    let tree = desk.tree(&one, |tree| tree["trail"].is_object());
    assert_eq!(tree["start"]["branch"], "agent/one");
    let before = desk.trees().len();
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(desk.trees().len(), before);
    assert!(desk.is_polling(&one));
}

#[test]
fn agent_dừng_thì_đọc_lần_cuối_rồi_thôi_theo_dõi_và_đóng_phiên_thì_quên() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    let session = desk.start_agent(".", json!({ "kind": "here" }));
    desk.tree(&repo, |tree| tree["trail"].is_object());
    bench.git("repo", &["switch", "-qc", "last"]);
    desk.stop_agent(&session);
    desk.wait(|desk| (!desk.is_polling(&repo)).then_some(()));
    desk.tree(&repo, |tree| tree["current"]["branch"] == "last");
    let before = desk.trees().len();
    bench.git("repo", &["switch", "-qc", "after"]);
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(desk.trees().len(), before);
    desk.call("forget_agent_session", json!({ "id": session["id"] }))
        .unwrap();
    assert_eq!(desk.trees().pop(), Some(json!([])));
}

#[test]
fn đóng_desk_thì_thôi_theo_dõi_nhánh() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    desk.start_agent(".", json!({ "kind": "here" }));
    assert!(desk.is_polling(&repo));
    flow_desk::on_event(desk.app.handle(), tauri::RunEvent::Exit);
    assert!(!desk.is_polling(&repo));
    let before = desk.trees().len();
    bench.git("repo", &["switch", "-qc", "after"]);
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(desk.trees().len(), before);
}

#[test]
fn hai_agent_chung_cây_dùng_một_điểm_xuất_phát_sớm_nhất() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    let first = desk.start_agent(".", json!({ "kind": "here" }));
    bench.git("repo", &["switch", "-qc", "side"]);
    desk.tree(&repo, |tree| tree["current"]["branch"] == "side");
    desk.start_agent(".", json!({ "kind": "here" }));
    let latest = desk.trees().pop().unwrap();
    assert_eq!(latest.as_array().unwrap().len(), 1);
    assert_eq!(latest[0]["start"]["branch"], "main");
    assert!(latest[0].get("session").is_none());
    desk.stop_agent(&first);
    assert!(desk.is_polling(&repo));
    desk.call("forget_agent_session", json!({ "id": first["id"] }))
        .unwrap();
    let tree = desk.tree(&repo, |tree| tree["trail"].is_object());
    assert_eq!(tree["start"]["branch"], "side");
    assert_eq!(tree["trail"]["steps"], json!([]));
}

#[test]
fn không_chụp_được_điểm_xuất_phát_thì_agent_vẫn_chạy_và_nêu_lý_do() {
    let bench = Bench::new();
    bench.settings("read line");
    bench.git("repo", &["init", "-q", "-b", "main"]);
    let desk = bench.desk();
    desk.call("watch_branches", json!({ "output": "__CHANNEL__:5" }))
        .unwrap();
    let session = desk.start_agent(".", json!({ "kind": "here" }));
    assert_eq!(session["state"], "running");
    let tree = desk.tree(&bench.at("repo"), |tree| tree["error"].is_object());
    assert_eq!(tree["start"], Value::Null);
    assert!(!tree["error"]["causes"].as_array().unwrap().is_empty());
}

fn listed<'a>(tree: &'a Value, path: &str) -> Option<&'a Value> {
    let mut files = tree["files"].as_array()?.iter();
    files.find(|file| file["path"] == path)
}

fn has_file(tree: &Value, path: &str) -> bool {
    listed(tree, path).is_some()
}

#[test]
fn tệp_agent_đổi_gán_cho_agent_còn_tệp_bẩn_từ_trước_thì_không() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.write("repo/before.ts", "before\n");
    bench.write("repo/.env.local", "TOKEN=1\n");
    bench.settings("sleep 0.3; echo work > made.ts; echo done; read line");
    let desk = bench.desk();
    desk.call("watch_branches", json!({ "output": "__CHANNEL__:5" }))
        .unwrap();
    let session = desk.start_agent(".", json!({ "kind": "here" }));
    let repo = bench.at("repo");
    let tree = desk.tree(&repo, |tree| has_file(tree, "before.ts"));
    assert_eq!(listed(&tree, "before.ts").unwrap()["sessions"], json!([]));
    thread::sleep(Duration::from_millis(600));
    desk.stop_agent(&session);
    let tree = desk.tree(&repo, |tree| has_file(tree, "made.ts"));
    let made = listed(&tree, "made.ts").unwrap();
    assert_eq!(made["status"], "untracked");
    assert_eq!(made["sessions"], json!([session["id"]]));
    assert!(made["changed_at"].as_u64().unwrap() > 0);
    assert_eq!(listed(&tree, "before.ts").unwrap()["sessions"], json!([]));
    assert!(!has_file(&tree, ".env.local"));
    assert_eq!(tree["files_omitted"], 1);
    assert_eq!(tree["files_error"], Value::Null);
}

#[test]
fn tệp_đã_commit_và_tệp_bị_xoá_vẫn_hiện_dưới_agent() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    let session = desk.start_agent(".", json!({ "kind": "here" }));
    desk.tree(&repo, |tree| tree["trail"].is_object());
    bench.commit("repo", "kept.ts");
    let tree = desk.tree(&repo, |tree| has_file(tree, "kept.ts"));
    let kept = listed(&tree, "kept.ts").unwrap();
    assert_eq!(kept["status"], "added");
    assert_eq!(kept["sessions"], json!([session["id"]]));
    fs::remove_file(bench.at("repo/src/a.ts")).unwrap();
    desk.stop_agent(&session);
    let tree = desk.tree(&repo, |tree| has_file(tree, "src/a.ts"));
    let gone = listed(&tree, "src/a.ts").unwrap();
    assert_eq!(gone["status"], "deleted");
    assert_eq!(gone["sessions"], json!([session["id"]]));
    assert!(has_file(&tree, "kept.ts"));
}

#[test]
fn tệp_sửa_tay_sau_khi_agent_dừng_không_gán_và_agent_cũ_giữ_tệp_của_nó() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    let first = desk.start_agent(".", json!({ "kind": "here" }));
    bench.commit("repo", "first.ts");
    desk.stop_agent(&first);
    desk.wait(|desk| (!desk.is_polling(&repo)).then_some(()));
    bench.write("repo/by-hand.ts", "me\n");
    fs::remove_file(bench.at("repo/src/a.ts")).unwrap();
    let second = desk.start_agent(".", json!({ "kind": "here" }));
    let tree = desk.tree(&repo, |tree| has_file(tree, "by-hand.ts"));
    assert_eq!(listed(&tree, "by-hand.ts").unwrap()["sessions"], json!([]));
    assert_eq!(listed(&tree, "src/a.ts").unwrap()["sessions"], json!([]));
    assert_eq!(
        listed(&tree, "first.ts").unwrap()["sessions"],
        json!([first["id"]])
    );
    bench.write("repo/both.ts", "both\n");
    desk.stop_agent(&second);
    let tree = desk.tree(&repo, |tree| has_file(tree, "both.ts"));
    assert_eq!(
        listed(&tree, "both.ts").unwrap()["sessions"],
        json!([second["id"]])
    );
    desk.call("forget_agent_session", json!({ "id": second["id"] }))
        .unwrap();
    let tree = desk.tree(&repo, |tree| {
        listed(tree, "both.ts").is_some_and(|file| file["sessions"] == json!([]))
    });
    assert_eq!(
        listed(&tree, "first.ts").unwrap()["sessions"],
        json!([first["id"]])
    );
}

#[test]
fn hai_agent_cùng_có_đầu_ra_thì_tệp_gán_cho_cả_hai() {
    let bench = Bench::new();
    let desk = bench.watched_running("while :; do echo working; sleep 0.2; done");
    let repo = bench.at("repo");
    let first = desk.start_agent(".", json!({ "kind": "here" }));
    let second = desk.start_agent(".", json!({ "kind": "here" }));
    bench.write("repo/shared.ts", "shared\n");
    desk.stop_agent(&first);
    let tree = desk.tree(&repo, |tree| has_file(tree, "shared.ts"));
    assert_eq!(
        listed(&tree, "shared.ts").unwrap()["sessions"],
        json!([first["id"], second["id"]])
    );
}

#[test]
fn agent_chuyển_sang_chờ_thì_đọc_lại_tệp_ngay() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    let session = desk.start_agent(".", json!({ "kind": "here" }));
    desk.tree(&repo, |tree| tree["trail"].is_object());
    bench.write("repo/quiet.ts", "quiet\n");
    thread::sleep(Duration::from_secs(9));
    let tree = desk.tree(&repo, |tree| has_file(tree, "quiet.ts"));
    assert_eq!(
        listed(&tree, "quiet.ts").unwrap()["sessions"],
        json!([session["id"]])
    );
}

#[test]
fn không_đọc_được_tệp_đã_đổi_thì_nêu_nguyên_nhân() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    let session = desk.start_agent(".", json!({ "kind": "here" }));
    desk.tree(&repo, |tree| tree["trail"].is_object());
    fs::write(bench.at("repo/.git/index"), "broken").unwrap();
    desk.stop_agent(&session);
    let tree = desk.tree(&repo, |tree| tree["files_error"].is_object());
    assert_eq!(tree["files"], json!([]));
    assert!(!tree["files_error"]["causes"].as_array().unwrap().is_empty());
}

#[test]
fn agent_lỗi_vào_hộp_tin_mở_được_phiên_và_đánh_dấu_đã_đọc() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("exit 3");
    let desk = bench.desk();
    let latest = |desk: &Desk| {
        let pages = desk.pages.lock().unwrap();
        pages.get(&INBOX).and_then(|page| page.1.last().cloned())
    };
    desk.call("watch_inbox", json!({ "output": "__CHANNEL__:6" }))
        .unwrap();
    assert_eq!(
        desk.wait(latest),
        json!({ "items": [], "dropped": 0, "problems": [] })
    );

    let session = desk.start_agent(".", json!({ "kind": "here" }));
    let item = desk.wait(|desk| latest(desk)?["items"].get(0).cloned());
    assert_eq!(item["kind"], "failed");
    assert_eq!(item["session"], session["id"]);
    assert_eq!(item["worktree"], json!(bench.at("repo")));
    assert_eq!(item["read"], false);
    desk.wait(|desk| {
        let inbox = &desk.app.state::<AgentRuntime>().inbox;
        (!inbox.is_following()).then_some(())
    });

    desk.call("mark_inbox_read", json!({ "ids": [item["id"]] }))
        .unwrap();
    desk.wait(|desk| (latest(desk)?["items"][0]["read"] == true).then_some(()));
    let kept = fs::read_to_string(bench.at("home/inbox.json")).unwrap();
    let kept: Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(kept["items"].as_array().unwrap().len(), 1);
    assert_eq!(kept["items"][0]["read"], true);
}

#[test]
fn cài_đặt_hộp_tin_lưu_qua_ipc_và_giữ_cài_đặt_agent() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("read line");
    let before = bench.saved();
    let desk = bench.desk();
    let mut wanted = desk.call("inbox_settings", json!({})).unwrap();
    assert_eq!(
        wanted,
        json!({ "waiting": true, "done": true, "failed": true, "muted_worktrees": [] })
    );
    wanted["waiting"] = json!(false);
    let saved = desk
        .call("save_inbox_settings", json!({ "settings": wanted }))
        .unwrap();
    assert_eq!(saved, wanted);
    assert_eq!(bench.saved()["inbox"], json!({ "waiting": false }));
    assert_eq!(bench.saved()["agents"], before["agents"]);
}
