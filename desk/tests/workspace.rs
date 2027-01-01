use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flow_desk::agent_runtime::AgentRuntime;
use flow_desk::folder::Selection;
use flow_desk::language::Language;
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

mod session_host;

const BRANCHES: u32 = 5;
const INBOX: u32 = 6;
static SEARCH_CHANNEL: AtomicU32 = AtomicU32::new(100);

type Pages = Arc<Mutex<HashMap<u32, (String, Vec<Value>)>>>;

type Observations = Arc<Mutex<HashMap<(String, String), Instant>>>;

struct Desk {
    app: App<MockRuntime>,
    pages: Pages,
    first_seen: Observations,
}

#[cfg(test)]
impl Desk {
    fn open(root: &Path, settings: &Path) -> Self {
        let selection = Selection::default();
        selection.choose(root).unwrap();
        let pages = Pages::default();
        let received = Arc::clone(&pages);
        let first_seen = Arc::new(Mutex::new(HashMap::new()));
        let observed = Arc::clone(&first_seen);
        let builder = mock_builder().channel_interceptor(move |_, channel, _, body| {
            let mut pages = received.lock().unwrap();
            let page = pages.entry(channel.0).or_default();
            match body {
                InvokeResponseBody::Raw(bytes) => page.0.push_str(&String::from_utf8_lossy(bytes)),
                InvokeResponseBody::Json(event) => {
                    let value: Value = serde_json::from_str(event).unwrap();
                    if channel.0 == BRANCHES {
                        let mut seen = observed.lock().unwrap();
                        for tree in value.as_array().unwrap() {
                            if let (Some(path), Some(head)) =
                                (tree["worktree"].as_str(), tree["current"]["head"].as_str())
                            {
                                seen.entry((path.to_owned(), head.to_owned()))
                                    .or_insert_with(Instant::now);
                            }
                            for file in tree["files"].as_array().into_iter().flatten() {
                                let (Some(path), Some(file)) =
                                    (tree["worktree"].as_str(), file["path"].as_str())
                                else {
                                    continue;
                                };
                                seen.entry((path.to_owned(), file.to_owned()))
                                    .or_insert_with(Instant::now);
                            }
                        }
                    }
                    page.1.push(value)
                }
            }
            true
        });
        let app = flow_desk::configure(
            builder,
            selection,
            Terminals::over(
                Some("/bin/sh".into()),
                session_host::hosted(settings.parent().unwrap()),
            ),
            SettingsFile::new(settings.to_owned()),
            SearchPath::inherited(),
            settings.with_file_name("home"),
            Confirmation::by(|_, _| false),
        )
        .build(flow_desk::context())
        .unwrap();
        let unread = flow_desk::restore(app.handle());
        assert_eq!(unread, flow_desk::agent_runtime::NotRestored::default());
        flow_desk::window::open(app.handle()).unwrap();
        Self {
            app,
            pages,
            first_seen,
        }
    }

    fn quit(self) {
        flow_desk::on_event(self.app.handle(), tauri::RunEvent::Exit);
    }

    fn sessions(&self) -> Vec<Value> {
        let listed = self.call("list_agent_sessions", json!({})).unwrap();
        listed.as_array().unwrap().clone()
    }

    fn send(&self, id: &Value, input: &str) {
        self.call("write_terminal", json!({ "id": id, "input": input }))
            .unwrap();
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
fn trang_tải_lại_thì_agent_chạy_tiếp_và_nối_lại_được_kể_cả_khi_đã_xong() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("echo ready; read line; echo got $line; read line; exit 3");
    let desk = bench.desk();
    let here = json!({ "worktree": ".", "agent": "fake", "place": { "kind": "here" } });
    let session = desk.call("create_agent_session", here).unwrap();
    let attach = |channel: u32| {
        let input = json!({ "id": session["id"], "output": format!("__CHANNEL__:{channel}") });
        desk.call("attach_agent", input).unwrap();
    };
    let send = |input: &str| {
        let input = json!({ "id": session["id"], "input": input });
        desk.call("write_terminal", input).unwrap();
    };
    attach(7);
    desk.wait(|desk| desk.output(7).contains("ready").then_some(()));
    window::on_page_started(desk.app.handle());
    attach(8);
    desk.wait(|desk| desk.output(8).contains("ready").then_some(()));
    send("hello\n");
    desk.wait(|desk| desk.output(8).contains("got hello").then_some(()));
    assert!(!desk.output(7).contains("got hello"));
    send("bye\n");
    desk.wait(|desk| {
        let listed = desk.call("list_agent_sessions", json!({})).unwrap();
        (listed[0]["exit_code"] == 3).then_some(())
    });
    window::on_page_started(desk.app.handle());
    attach(9);
    desk.wait(|desk| desk.output(9).contains("got hello").then_some(()));
}

#[test]
fn agent_đang_hỏi_nên_nuốt_nội_dung_dán_thì_báo_lỗi_còn_hiện_lại_nội_dung_thì_nhận() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("stty raw -echo; echo asking; read line");
    let desk = bench.desk();
    let start = |channel: u32| {
        let session = desk.start_agent(".", json!({ "kind": "here" }));
        let attach = json!({ "id": session["id"], "output": format!("__CHANNEL__:{channel}") });
        desk.call("attach_agent", attach).unwrap();
        session
    };
    let paste = |session: &Value| {
        let input = json!({ "id": session["id"], "input": "\u{1b}[200~trust me\u{1b}[201~" });
        desk.call("paste_terminal", input)
    };
    let asking = start(7);
    desk.wait(|desk| desk.output(7).contains("asking").then_some(()));
    let refused = paste(&asking).unwrap_err();
    assert!(
        refused.to_string().contains("did not show the pasted text"),
        "{refused}"
    );
    bench.settings("echo ready; read line");
    let ready = start(8);
    desk.wait(|desk| desk.output(8).contains("ready").then_some(()));
    paste(&ready).unwrap();
    desk.stop_agent(&asking);
    desk.stop_agent(&ready);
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
fn hộp_hỏi_trước_khi_đóng_hay_thoát_gắn_vào_cửa_sổ_và_theo_ngôn_ngữ_đang_chọn() {
    let bench = Bench::new();
    let desk = bench.desk();
    for (language, leaving, agreement, back) in [
        (
            Language::English,
            Leaving::Waiting,
            "Cancel Them and Quit",
            "Go Back",
        ),
        (
            Language::English,
            Leaving::Everything,
            "Stop and Quit",
            "Go Back",
        ),
        (
            Language::Vietnamese,
            Leaving::Waiting,
            "Huỷ và thoát",
            "Quay lại",
        ),
        (
            Language::Vietnamese,
            Leaving::Login,
            "Dừng agent",
            "Quay lại",
        ),
    ] {
        let question = window::stop_question(desk.app.handle(), leaving, language);
        let question = format!("{question:?}");
        assert!(!question.contains("parent: None"), "{question}");
        assert!(question.contains(agreement), "{question}");
        assert!(question.contains(back), "{question}");
    }
}

#[test]
fn hộp_thoại_mặc_định_tiếng_anh_và_đổi_theo_cài_đặt_vừa_lưu() {
    let bench = Bench::new();
    let desk = bench.desk();
    let app = desk.app.handle();
    assert_eq!(Language::of(app), Language::English);
    for (chosen, language) in [
        ("vi", Language::Vietnamese),
        ("fr", Language::English),
        ("vi", Language::Vietnamese),
        ("en", Language::English),
    ] {
        let value = json!({ "appearance.language": chosen });
        desk.call(
            "save_interface",
            json!({ "name": "settings", "value": value }),
        )
        .unwrap();
        assert_eq!(Language::of(app), language, "{chosen}");
    }
}

#[test]
fn chỉ_hỏi_trước_khi_thoát_khi_còn_agent_chờ_setup_và_đồng_ý_thì_chỉ_huỷ_nó() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("read line");
    let desk = bench.desk();
    let app = desk.app.handle();
    desk.call(
        "save_personal_worktree_setup",
        json!({ "worktree": ".", "config": { "setup": "sleep 60", "archive": null, "copy": [], "shared": [], "startup": "wait" } }),
    )
    .unwrap();
    let running = desk.start_agent(".", json!({ "kind": "here" }));
    assert!(!window::must_ask(app), "agent đang chạy thì không hỏi");
    let place = json!({ "kind": "new_worktree", "name": "later", "base": "main" });
    let waiting = desk
        .call(
            "create_agent_session",
            json!({ "worktree": ".", "agent": "fake", "place": place, "run_setup": true }),
        )
        .unwrap();
    assert_eq!(waiting["state"], "setup");
    assert!(window::must_ask(app));
    window::stop(app, Leaving::Waiting);
    assert!(!window::must_ask(app));
    let state = |id: &Value| {
        let listed = desk.call("list_agent_sessions", json!({})).unwrap();
        let mut listed = listed.as_array().unwrap().iter();
        listed.find(|item| item["id"] == *id).unwrap()["state"].clone()
    };
    assert_eq!(state(&waiting["id"]), "stopped");
    assert_ne!(state(&running["id"]), "stopped");
    window::stop(app, Leaving::Everything);
    assert_eq!(state(&running["id"]), "stopped");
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
    for (language, consequence) in [
        (Language::English, "restarting or shutting down"),
        (Language::Vietnamese, "khởi động lại hoặc tắt máy"),
    ] {
        let warning = window::unprotected_warning(desk.app.handle(), &error, language);
        let warning = format!("{warning:?}");
        assert!(warning.contains(consequence), "{warning}");
        assert!(warning.contains(&error.to_string()), "{warning}");
    }
}

#[test]
fn trang_bật_lệnh_setup_thì_lệnh_chạy_và_đồng_ý_xoá_dù_archive_lỗi_thì_xoá_được() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.settings("read line");
    let desk = bench.desk();
    let config = json!({
        "copy": [], "shared": [], "setup": "echo ready > .git-setup", "archive": "exit 7", "startup": "wait"
    });
    desk.call(
        "save_personal_worktree_setup",
        json!({ "worktree": ".", "config": config }),
    )
    .unwrap();
    let new = json!({
        "worktree": ".", "agent": "fake", "run_setup": true,
        "place": { "kind": "new_worktree", "name": "one", "base": "main" }
    });
    let session = desk.call("create_agent_session", new).unwrap();
    desk.wait(|desk| {
        let listed = desk.call("list_agent_sessions", json!({})).unwrap();
        (listed[0]["has_started"] == true).then_some(())
    });
    assert!(bench.at("worktrees/one/.git-setup").exists());
    desk.stop_agent(&session);
    let mut remove = json!({ "id": session["id"], "confirmed": true });
    let refused = desk
        .call("remove_agent_worktree", remove.clone())
        .unwrap_err();
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("worktree archive failed"), "{message}");
    remove["archive_failed_confirmed"] = json!(true);
    desk.call("remove_agent_worktree", remove).unwrap();
    assert!(!bench.at("worktrees/one").exists());
}

#[test]
fn nhánh_còn_lại_sau_khi_xoá_worktree_thì_lỗi_nêu_tên_nhánh() {
    let bench = Bench::new();
    bench.repository("repo");
    bench.git("repo", &["branch", "agent/one"]);
    bench.settings("read line");
    let desk = bench.desk();
    let new = json!({ "worktree": ".", "agent": "fake", "place": { "kind": "new_worktree", "name": "one", "base": "main" } });
    let refused = desk.call("create_agent_session", new).unwrap_err();
    assert_eq!(refused["error"]["code"], "invalid_argument");
    assert_eq!(
        refused["error"]["message"],
        "branch agent/one already exists"
    );
    assert!(!bench.at("worktrees/one").exists());
}

#[test]
fn trang_dừng_được_lượt_tìm_và_câu_hỏi_theo_mã_đã_gửi() {
    let bench = Bench::new();
    bench.repository("repo");
    let desk = bench.desk();
    for command in ["cancel_search", "cancel_ask"] {
        desk.call(command, json!({ "query_id": "one" })).unwrap();
    }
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
    assert_eq!(others, ["agent-hooks.jsonl", "hosts", "settings.json"]);
    let hosts: Vec<_> = fs::read_dir(bench.at("home/hosts")).unwrap().collect();
    assert!(
        hosts
            .iter()
            .all(|entry| entry.as_ref().unwrap().file_type().unwrap().is_socket()),
        "{hosts:?}"
    );
    let inbox = fs::read_to_string(bench.at("home/inbox.json")).unwrap_or_default();
    for moved in ["feat/x", "one.ts", "old.ts"] {
        assert!(!inbox.contains(moved), "{moved}");
    }
}

#[test]
fn đổi_nhánh_khi_agent_đang_chạy_trong_cây_phải_xác_nhận_còn_fetch_thì_không() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    let session = desk.start_agent(".", json!({ "kind": "here" }));
    let act = |action: Value, confirmed: bool| {
        let input =
            json!({ "worktree": ".", "action": action, "branch": "main", "confirmed": confirmed });
        desk.call("run_git_action", input)
    };
    let create = json!({ "kind": "create_branch", "name": "feat/new", "from": null });
    let asked = act(create.clone(), false).unwrap();
    assert_eq!(asked["state"], "agents_running");
    assert_eq!(asked["agents"][0]["id"], session["id"]);
    assert_eq!(git_branch(&repo), "main");
    assert_eq!(
        act(json!({ "kind": "fetch" }), false).unwrap()["state"],
        "done"
    );
    assert_eq!(act(create, true).unwrap()["state"], "done");
    assert_eq!(git_branch(&repo), "feat/new");
    let listed = desk
        .call("read_branches", json!({ "worktree": "." }))
        .unwrap();
    let local = listed["data"]["local"].as_array().unwrap();
    assert!(
        local
            .iter()
            .any(|item| item["name"] == "feat/new" && item["worktree"].is_null())
    );
    assert!(act(json!({ "kind": "fetch", "remote": "x" }), true).is_err());
    assert!(act(json!({ "kind": "fetch" }), true).is_err());
    desk.stop_agent(&session);
}

#[cfg(test)]
fn git_branch(repo: &Path) -> String {
    flow_local::git::checked_out_branch(repo).unwrap()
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
fn đọc_lại_diff_sau_khi_dừng_cập_nhật_phiên_bản_mà_không_bật_lại_theo_dõi() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    let session = desk.start_agent(".", json!({ "kind": "here" }));
    bench.write("repo/src/a.ts", "const shared = 2;\n");
    desk.stop_agent(&session);
    desk.wait(|desk| (!desk.is_polling(&repo)).then_some(()));
    let before = desk.tree(&repo, |tree| has_file(tree, "src/a.ts"));
    let read = || {
        desk.call(
            "read_diff",
            json!({ "worktree": ".", "mode": "against_base" }),
        )
        .unwrap()
    };
    let latest = || desk.trees().pop().unwrap()[0].clone();
    let count = desk.trees().len();
    read();
    assert_eq!(desk.trees().len(), count);
    bench.write("repo/src/a.ts", "const shared = 3;\n");
    assert!(
        read()["data"]["report"]["files"]
            .to_string()
            .contains("shared = 3")
    );
    let changed = latest();
    assert_ne!(
        listed(&before, "src/a.ts").unwrap()["changed_at"],
        listed(&changed, "src/a.ts").unwrap()["changed_at"]
    );
    assert_eq!(listed(&changed, "src/a.ts").unwrap()["sessions"], json!([]));
    assert_eq!(before["changed_files"], changed["changed_files"]);
    bench.git("repo", &["commit", "-qam", "manual"]);
    read();
    let expected = flow_local::branch_trail::StartPoint::capture(&repo).unwrap();
    assert_ne!(before["current"]["head"], expected.head);
    assert_eq!(latest()["current"]["head"], expected.head);
    assert!(!desk.is_polling(&repo));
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
    assert!(has_file(&tree, ".env.local"));
    assert_eq!(tree["files_omitted"], 0);
    assert_eq!(tree["files_error"], Value::Null);
}

#[test]
fn secret_vừa_xuất_hiện_được_báo_ngay_khi_agent_còn_chạy_và_hết_khi_đã_ignore() {
    let bench = Bench::new();
    let desk = bench.watched_running("while :; do echo working; sleep 0.2; done");
    let repo = bench.at("repo");
    desk.start_agent(".", json!({ "kind": "here" }));
    let tree = desk.tree(&repo, |tree| tree["trail"].is_object());
    assert_eq!(tree["secrets"], json!([]));
    thread::sleep(Duration::from_millis(1500));
    bench.write("repo/.env.example", "TOKEN=\n");
    bench.write("repo/.env", "TOKEN=1\n");
    desk.tree(&repo, |tree| tree["secrets"] == json!([".env"]));
    desk.call(
        "ignore_files",
        json!({ "worktree": ".", "paths": [".env"] }),
    )
    .unwrap();
    desk.tree(&repo, |tree| tree["secrets"] == json!([]));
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
fn đổi_nhánh_không_gán_tệp_do_git_thay_cho_agent() {
    let bench = Bench::new();
    let desk = bench.watched();
    let repo = bench.at("repo");
    bench.git("repo", &["switch", "-qc", "old"]);
    bench.commit("repo", "old.ts");
    bench.git("repo", &["switch", "-qc", "feat/a", "main"]);
    bench.commit("repo", "before.ts");
    desk.start_agent(".", json!({ "kind": "here" }));
    desk.tree(&repo, |tree| tree["trail"].is_object());
    for branch in [&["old"][..], &["-c", "new", "main"][..]] {
        bench.git("repo", &[&["switch", "-q"], branch].concat());
        let name = json!(branch.iter().rev().find(|name| **name != "main"));
        let tree = desk.tree(&repo, |tree| tree["current"]["branch"] == name);
        assert_eq!(tree["files"], json!([]), "{name}");
        let made = format!("{}.made.ts", branch.len());
        bench.commit("repo", &made);
        let tree = desk.tree(&repo, |tree| has_file(tree, &made));
        assert_eq!(tree["files"].as_array().unwrap().len(), 1, "{name}");
    }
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
fn hook_báo_xong_hoặc_bị_ngắt_thì_đọc_lại_tệp_ngay() {
    let bench = Bench::new();
    let script = r#"emit() {
printf '{"session":"%s","event":"%s","question":null,"at_ms":%s000}\n' "$FLOW_AGENT_HOOK_SESSION" "$1" "$(date +%s)" >>"$FLOW_AGENT_HOOK_STATE"
}
for ended in done interrupted; do
emit working
while [ ! -e "../$ended" ]; do sleep 0.05; done
emit "$ended"
while [ ! -e "../after-$ended" ]; do sleep 0.05; done
done
read line"#;
    let desk = bench.watched_running(script);
    let repo = bench.at("repo");
    desk.start_agent(".", json!({ "kind": "here" }));
    desk.tree(&repo, |tree| tree["trail"].is_object());
    let reaches = |state: &str| {
        desk.wait(|desk| (desk.sessions()[0]["state"] == state).then_some(()));
        thread::sleep(Duration::from_millis(1500));
    };
    for ended in ["done", "interrupted"] {
        reaches("running");
        let name = format!("src/{ended}.ts");
        bench.write(&format!("repo/{name}"), "made\n");
        let since = Instant::now();
        bench.write(ended, "");
        reaches(ended);
        desk.tree(&repo, |tree| has_file(tree, &name));
        let waited = since.elapsed();
        assert!(waited < Duration::from_secs(8), "{ended} {waited:?}");
        bench.write(&format!("after-{ended}"), "");
    }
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

#[test]
fn mẫu_đo_thiếu_lệnh_git_phải_bị_từ_chối() {
    let complete = r#"{"event":"version","sid":"a"}
{"event":"start","sid":"a","argv":["git","--attr-source=tree","diff","--name-status"]}"#;
    assert_eq!(measured_calls(complete, 1), Some(1));
    assert_eq!(measured_calls(complete, 2), None);
    assert_eq!(measured_calls(complete.lines().next().unwrap(), 0), None);
}

#[cfg(test)]
fn measured_calls(trace: &str, expected: usize) -> Option<usize> {
    let mut started = std::collections::BTreeSet::new();
    let mut versions = std::collections::BTreeSet::new();
    let mut calls = 0;
    let mut diffs = 0;
    for line in trace.lines() {
        let record: Value = serde_json::from_str(line).ok()?;
        let sid = record["sid"].as_str()?;
        match record["event"].as_str()? {
            "version" => {
                versions.insert(sid.to_owned());
            }
            "start" => {
                if !started.insert(sid.to_owned()) {
                    return None;
                }
                let args = record["argv"].as_array()?;
                if args.iter().any(|arg| {
                    arg.as_str().is_some_and(|arg| {
                        arg.starts_with("--attr-source=")
                            || matches!(arg, "--git-common-dir" | "config")
                    })
                }) {
                    calls += 1;
                    if args.iter().any(|arg| arg == "--name-status") {
                        diffs += 1;
                    }
                }
            }
            _ => {}
        }
    }
    (started == versions && diffs == expected).then_some(calls)
}

#[test]
#[ignore = "measures idle and active worktrees for two minutes"]
fn đo_độ_trễ_nhận_commit_trên_nhiều_worktree() {
    let count: usize = std::env::var("FLOW_BENCH_AGENTS").unwrap().parse().unwrap();
    assert!(matches!(count, 1 | 4 | 8));
    let bench = Bench::new();
    let desk = bench.watched();
    let mut sessions = Vec::new();
    for index in 0..count {
        let name = format!("bench-{index}");
        let session = desk.start_agent(
            ".",
            json!({"kind":"new_worktree", "name":name,"base":"main"}),
        );
        let path = format!("worktrees/{name}");
        let tree = desk.tree(&bench.at(&path), |tree| tree["trail"].is_object());
        assert_eq!(tree["start"]["branch"], format!("agent/{name}"));
        sessions.push((path, session));
    }
    let check_sessions = || {
        let listed = desk.call("list_agent_sessions", json!({})).unwrap();
        let listed = listed.as_array().unwrap();
        assert_eq!(listed.len(), count);
        for (_, expected) in &sessions {
            let actual = listed.iter().find(|s| s["id"] == expected["id"]).unwrap();
            assert!(actual["exit_code"].is_null());
            assert!(matches!(
                actual["state"].as_str(),
                Some("running" | "waiting")
            ));
        }
    };
    let trace = PathBuf::from(std::env::var_os("GIT_TRACE2_EVENT").unwrap());
    assert!(trace.is_absolute());
    check_sessions();
    let idle = fs::metadata(&trace).unwrap().len() as usize;
    eprintln!("idle agents={count} pid={}", std::process::id());
    thread::sleep(Duration::from_secs(60));
    check_sessions();
    let active = fs::metadata(&trace).unwrap().len() as usize;
    eprintln!("active agents={count}");
    let started = Instant::now();
    let mut times = Vec::new();
    for round in 1..=12 {
        let mut commits = Vec::new();
        for (path, _) in &sessions {
            bench.commit(path, &format!("file-{round}"));
            let committed = Instant::now();
            let output = Command::new("git")
                .args(["rev-parse", "HEAD"])
                .current_dir(bench.at(path))
                .output()
                .unwrap();
            assert!(output.status.success());
            commits.push((path, committed, String::from_utf8(output.stdout).unwrap()));
        }
        for (path, committed, head) in commits {
            let tree = desk.tree(&bench.at(path), |tree| {
                tree["current"]["head"] == head.trim()
            });
            assert!(tree["error"].is_null() && tree["files_error"].is_null());
            let key = (
                tree["worktree"].as_str().unwrap().to_owned(),
                head.trim().to_owned(),
            );
            let observed = desk.first_seen.lock().unwrap()[&key];
            times.push(observed.saturating_duration_since(committed).as_millis());
        }
        let deadline = Duration::from_secs(round * 5);
        assert!(
            started.elapsed() < deadline,
            "missed commit interval {round}"
        );
        thread::sleep(deadline.saturating_sub(started.elapsed()));
    }
    check_sessions();
    let end = fs::metadata(&trace).unwrap().len() as usize;
    times.sort_unstable();
    assert_eq!(times.len(), count * 12);
    eprintln!(
        "finished agents={count} p95_ms={} samples_ms={times:?}",
        times[(times.len() * 95).div_ceil(100) - 1]
    );
    for (_, session) in sessions {
        desk.stop_agent(&session);
    }
    let trace = fs::read_to_string(trace).unwrap();
    let idle_calls = measured_calls(&trace[idle..active], 0).unwrap();
    let active_calls = measured_calls(&trace[active..end], count * 12).unwrap();
    eprintln!("idle_calls={idle_calls} active_calls={active_calls}");
}

#[cfg(test)]
fn processor_time() -> Duration {
    use nix::sys::resource::{UsageWho, getrusage};
    [UsageWho::RUSAGE_SELF, UsageWho::RUSAGE_CHILDREN]
        .into_iter()
        .map(|who| {
            let usage = getrusage(who).unwrap();
            [usage.user_time(), usage.system_time()]
                .into_iter()
                .map(|time| Duration::new(time.tv_sec() as u64, time.tv_usec() as u32 * 1_000))
                .sum::<Duration>()
        })
        .sum()
}

#[cfg(test)]
fn resident_kib() -> u64 {
    let output = Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[cfg(test)]
fn open_descriptors() -> usize {
    fs::read_dir("/dev/fd").unwrap().count()
}

#[test]
#[ignore = "edits files in up to sixteen worktrees for about a minute"]
fn đo_trạng_thái_và_diff_khi_nhiều_cây_cùng_sửa() {
    const ROUNDS: u64 = 6;
    for count in [1, 4, 8, 16] {
        let bench = Bench::new();
        let desk = bench.watched();
        let sessions: Vec<_> = (0..count)
            .map(|index| {
                let name = format!("bench-{index}");
                let place = json!({ "kind": "new_worktree", "name": name, "base": "main" });
                let session = desk.start_agent(".", place);
                let path = format!("worktrees/{name}");
                desk.tree(&bench.at(&path), |tree| tree["trail"].is_object());
                (path, session)
            })
            .collect();
        let descriptors = open_descriptors();
        let mut peak = descriptors;
        let used = processor_time();
        let started = Instant::now();
        let mut shown = Vec::new();
        let mut read = Vec::new();
        for round in 1..=ROUNDS {
            let name = format!("edit-{round}");
            let written: Vec<_> = sessions
                .iter()
                .map(|(path, _)| {
                    bench.write(&format!("{path}/{name}"), &"line\n".repeat(200));
                    (bench.at(path), Instant::now())
                })
                .collect();
            for (path, _) in &written {
                let asked = Instant::now();
                let diff = desk
                    .call(
                        "read_diff",
                        json!({ "worktree": path, "mode": "against_base", "branch": null }),
                    )
                    .unwrap();
                read.push(asked.elapsed().as_millis());
                assert_eq!(
                    diff["data"]["report"]["files"].as_array().unwrap().len(),
                    round as usize
                );
            }
            peak = peak.max(open_descriptors());
            for (path, at) in written {
                let key = (path.to_str().unwrap().to_owned(), name.clone());
                let seen = desk.wait(|desk| desk.first_seen.lock().unwrap().get(&key).copied());
                shown.push(seen.saturating_duration_since(at).as_millis());
            }
            thread::sleep(Duration::from_millis(1_500 * round).saturating_sub(started.elapsed()));
        }
        let used = processor_time().saturating_sub(used);
        let took = started.elapsed();
        shown.sort_unstable();
        read.sort_unstable();
        let at =
            |samples: &[u128], percent: usize| samples[(samples.len() * percent).div_ceil(100) - 1];
        println!(
            "budget worktrees-{count} cpu_ms_per_edit={} cpu_percent={} rss_kib={} descriptors={descriptors} descriptors_peak={peak} shown_p50_ms={} shown_p95_ms={} diff_p50_ms={} diff_p95_ms={}",
            used.as_millis() / u128::from(ROUNDS * count),
            used.as_millis() * 100 / took.as_millis(),
            resident_kib(),
            at(&shown, 50),
            at(&shown, 95),
            at(&read, 50),
            at(&read, 95),
        );
        for (_, session) in sessions {
            desk.stop_agent(&session);
        }
    }
}

#[cfg(test)]
fn stop_and_forget(desk: &Desk, session: &Value, root: &Path) {
    desk.stop_agent(session);
    desk.wait(|desk| (!desk.is_polling(root)).then_some(()));
    desk.call("forget_agent_session", json!({ "id": session["id"] }))
        .unwrap();
}

#[test]
#[ignore = "opens and stops one hundred PTY sessions"]
fn đóng_mở_một_trăm_lần_không_sót_phiên_và_bộ_theo_dõi() {
    let bench = Bench::new();
    let desk = bench.watched();
    let root = bench.at("repo");
    let mut ids = std::collections::BTreeSet::new();
    for _ in 0..100 {
        let session = desk.start_agent(".", json!({"kind":"here"}));
        assert!(ids.insert(session["id"].as_u64().unwrap()));
        desk.tree(&root, |tree| tree["trail"].is_object());
        stop_and_forget(&desk, &session, &root);
        assert_eq!(
            desk.call("list_agent_sessions", json!({})).unwrap(),
            json!([])
        );
        assert_eq!(desk.trees().last(), Some(&json!([])));
    }
}

#[test]
#[ignore = "holds eight PTY sessions for two hours"]
fn tám_phiên_hai_giờ_giữ_đúng_cây_và_dọn_hết_khi_dừng() {
    let bench = Bench::new();
    let desk = bench.watched();
    let mut sessions = Vec::new();
    for index in 0..8 {
        let name = format!("long-{index}");
        let session = desk.start_agent(
            ".",
            json!({"kind":"new_worktree","name":name,"base":"main"}),
        );
        let root = bench.at(&format!("worktrees/{name}"));
        desk.tree(&root, |tree| tree["trail"].is_object());
        sessions.push((session, root));
    }
    let started = Instant::now();
    for minute in 0..=120 {
        thread::sleep(Duration::from_secs(minute * 60).saturating_sub(started.elapsed()));
        let listed = desk.call("list_agent_sessions", json!({})).unwrap();
        let listed = listed.as_array().unwrap();
        assert_eq!(listed.len(), 8);
        for (session, root) in &sessions {
            let current = listed
                .iter()
                .find(|entry| entry["id"] == session["id"])
                .unwrap();
            assert_eq!(current["worktree"], root.to_str().unwrap());
            assert!(matches!(
                current["state"].as_str(),
                Some("waiting" | "running")
            ));
            assert!(desk.is_polling(root));
        }
        eprintln!("minute={minute} pid={}", std::process::id());
    }
    for (session, root) in sessions {
        stop_and_forget(&desk, &session, &root);
    }
    assert_eq!(
        desk.call("list_agent_sessions", json!({})).unwrap(),
        json!([])
    );
    assert_eq!(desk.trees().last(), Some(&json!([])));
}

#[test]
fn hỏi_lại_sau_khi_đổi_repo_bị_chặn_trước_khi_dùng_model() {
    let bench = Bench::new();
    let desk = bench.desk();
    let other = bench.at("other");
    fs::create_dir(&other).unwrap();
    desk.app.state::<Selection>().choose(&other).unwrap();
    let request = json!({
        "root": bench.at("repo"),
        "request": {"query_id": "retry", "question": "old", "worktree": ".", "server": "invalid", "harness": false, "budget_tokens": 32000, "excerpts": 8},
        "output": "__CHANNEL__:12"
    });
    let refusal = desk.call("ask_stream", request.clone()).unwrap_err();
    assert!(
        refusal.to_string().contains("open folder changed"),
        "{refusal}"
    );
    let mut current = request;
    current["root"] = json!(other);
    let invalid = desk.call("ask_stream", current.clone()).unwrap_err();
    assert_eq!(invalid["error"]["code"], "invalid_argument");
    for (field, value) in [
        ("budget_tokens", 7_999),
        ("budget_tokens", 32_001),
        ("excerpts", 0),
        ("excerpts", 21),
    ] {
        let mut outside = current.clone();
        outside["request"][field] = json!(value);
        let refusal = desk.call("ask_stream", outside).unwrap_err();
        assert!(
            refusal
                .to_string()
                .contains(&format!("{field} is {value}; expected")),
            "{refusal}"
        );
    }
    let mut text = current;
    text["request"]["budget_tokens"] = json!("many");
    let refusal = desk.call("ask_stream", text).unwrap_err();
    assert!(refusal.to_string().contains("many"), "{refusal}");
}

#[test]
fn không_cho_chương_trình_khác_mượn_chế_độ_codex_stdio() {
    let bench = Bench::new();
    let desk = bench.watched();
    let input = json!({"worktree":".","agent":"fake","place":{"kind":"here"},"codex_stdio":true});
    let result = desk.call("create_agent_session", input);
    assert!(result.is_err());
    assert_eq!(
        desk.call("list_agent_sessions", json!({})).unwrap(),
        json!([])
    );
}

#[test]
fn hủy_xác_nhận_stdio_trước_khi_tạo_cây() {
    let bench = Bench::new();
    bench.repository("repo");
    let program = bench.at("codex");
    std::os::unix::fs::symlink("/bin/sh", &program).unwrap();
    let settings = json!({"worktree_directory":bench.at("worktrees"),"agents":[{"name":"codex","program":program,"arguments":[],"provider":"OpenAI","enabled":true}]});
    bench.write("home/settings.json", &settings.to_string());
    let desk = bench.desk();
    let input = json!({"worktree":".","agent":"codex","place":{"kind":"new_worktree","name":"cancelled","base":"main"},"codex_stdio":true});
    let failure = desk.call("create_agent_session", input).unwrap_err();
    assert!(
        failure.to_string().contains("launch cancelled"),
        "{failure}"
    );
    assert!(!bench.at("worktrees/cancelled").exists());
}

#[cfg(test)]
fn is_running(pid: &str) -> bool {
    let found = Command::new("/bin/kill").args(["-0", pid]).output();
    found.unwrap().status.success()
}

#[test]
fn thoát_rồi_mở_lại_thì_agent_vẫn_là_tiến_trình_cũ_với_đủ_tên_nhánh_đầu_ra_và_thay_đổi() {
    let bench = Bench::new();
    let desk = bench.watched_running(
        "echo pid=$$=; echo before-$((1+1)); read line; echo got-$line; read line",
    );
    let repo = bench.at("repo");
    let started = desk.start_agent(".", json!({ "kind": "here" }));
    let attach = json!({ "id": started["id"], "output": "__CHANNEL__:7" });
    desk.call("attach_agent", attach.clone()).unwrap();
    let pid: String = desk.wait(|desk| {
        let shown = desk.output(7);
        Some(shown.split("pid=").nth(1)?.split_once('=')?.0.to_owned())
    });
    let start = desk.tree(&repo, |tree| tree["start"].is_object())["start"].clone();
    bench.write("repo/src/early.ts", "early\n");
    desk.quit();
    assert!(is_running(&pid));
    bench.commit("repo", "away.ts");

    let desk = bench.desk();
    let listed = desk.sessions();
    assert_eq!(listed.len(), 1);
    for field in ["id", "name", "provider", "branch", "worktree", "selection"] {
        assert_eq!(listed[0][field], started[field], "{field}");
    }
    assert_eq!(listed[0]["exit_code"], Value::Null);
    desk.call("watch_branches", json!({ "output": "__CHANNEL__:5" }))
        .unwrap();
    let tree = desk.tree(&repo, |tree| {
        ["src/early.ts", "away.ts"].iter().all(|wanted| {
            let mut files = tree["files"].as_array().unwrap().iter();
            files.any(|file| file["path"] == *wanted)
        })
    });
    assert_eq!(tree["start"], start);
    desk.call("attach_agent", attach).unwrap();
    desk.wait(|desk| desk.output(7).contains("before-2").then_some(()));
    desk.send(&started["id"], "again\n");
    desk.wait(|desk| desk.output(7).contains("got-again").then_some(()));
    assert!(is_running(&pid));
    desk.stop_agent(&started);
    assert!(!is_running(&pid));
    desk.quit();
    assert_eq!(bench.desk().sessions(), Vec::<Value>::new());
}

#[test]
fn thoát_rồi_mở_lại_thì_tab_terminal_nối_lại_đúng_shell_cũ() {
    let bench = Bench::new();
    let open = |desk: &Desk, channel: u32| {
        let input = json!({ "path": "", "pane": "terminal-a", "rows": 24, "columns": 80, "output": format!("__CHANNEL__:{channel}") });
        desk.call("open_terminal", input).unwrap()
    };
    let desk = bench.desk();
    let id = open(&desk, 7);
    desk.send(&id, "KEPT=yes; echo before-$((1+1))\n");
    desk.wait(|desk| desk.output(7).contains("before-2").then_some(()));
    desk.quit();
    let desk = bench.desk();
    assert_eq!(open(&desk, 8), id);
    desk.send(&id, "echo after-$KEPT\n");
    desk.wait(|desk| {
        let shown = desk.output(8);
        (shown.contains("before-2") && shown.contains("after-yes")).then_some(())
    });
}

#[test]
fn agent_lỗi_ngay_trước_khi_thoát_desk_thì_mở_lại_vẫn_có_mục_trong_hộp_thư() {
    let bench = Bench::new();
    let script = "while [ ! -e ../finish ]; do sleep 0.02; done; touch ended; exit 3";
    let desk = bench.watched_running(script);
    desk.start_agent(".", json!({ "kind": "here" }));
    bench.write("finish", "");
    desk.wait(|_| bench.at("repo/ended").exists().then_some(()));
    desk.quit();
    thread::sleep(Duration::from_millis(500));
    let desk = bench.desk();
    let kinds = desk.wait(|desk| {
        let items = desk.app.state::<AgentRuntime>().inbox.state().items;
        let kinds: Vec<_> = items.iter().map(|item| item.kind).collect();
        (!kinds.is_empty()).then_some(kinds)
    });
    assert_eq!(kinds, [flow_desk::inbox::InboxKind::Failed]);
}

#[test]
fn trang_thấy_agent_xong_trước_hộp_thư_rồi_thoát_ngay_thì_mở_lại_vẫn_có_mục() {
    let bench = Bench::new();
    let desk = bench.watched_running("while [ ! -e ../finish ]; do sleep 0.02; done; exit 3");
    desk.start_agent(".", json!({ "kind": "here" }));
    let kept = |desk: &Desk| {
        let state = desk.app.state::<AgentRuntime>().inbox.state();
        state.items.iter().map(|item| item.kind).collect::<Vec<_>>()
    };
    bench.write("finish", "");
    let started = Instant::now();
    while desk.sessions()[0]["exit_code"].is_null() {
        assert!(started.elapsed() < Duration::from_secs(20));
    }
    desk.quit();
    thread::sleep(Duration::from_millis(500));
    let desk = bench.desk();
    desk.wait(|desk| (!kept(desk).is_empty()).then_some(()));
    assert_eq!(kept(&desk), [flow_desk::inbox::InboxKind::Failed]);
}

#[test]
fn agent_xong_lúc_desk_vắng_mặt_thì_hộp_thư_báo_đúng_một_lần() {
    let bench = Bench::new();
    let desk = bench.watched_running("while [ ! -e ../finish ]; do sleep 0.05; done; exit 3");
    let started = desk.start_agent(".", json!({ "kind": "here" }));
    desk.quit();
    bench.write("finish", "");
    thread::sleep(Duration::from_millis(500));
    let kept = |desk: &Desk| {
        let state = desk.app.state::<AgentRuntime>().inbox.state();
        let items = state.items.iter();
        items
            .map(|item| (item.session, format!("{:?}", item.kind)))
            .collect::<Vec<_>>()
    };
    let desk = bench.desk();
    desk.wait(|desk| (!kept(desk).is_empty()).then_some(()));
    thread::sleep(Duration::from_millis(1200));
    assert_eq!(kept(&desk), [(started["id"].as_u64(), "Failed".to_owned())]);
    assert_eq!(desk.sessions()[0]["exit_code"], 3);
    desk.quit();
    let desk = bench.desk();
    assert_eq!(desk.sessions(), Vec::<Value>::new());
    assert_eq!(kept(&desk), [(None, "Failed".to_owned())]);
}
