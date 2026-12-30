use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use flow_desk::folder::Selection;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_desk::terminals::Terminals;
use flow_desk::window::Confirmation;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager};
use tempfile::TempDir;

const CLAUDE_ID: &str = "5b1c7e02-0000-4000-8000-000000000001";
const CODEX_ID: &str = "01998f3a-0000-7000-8000-000000000002";
const GONE_ID: &str = "5b1c7e02-0000-4000-8000-000000000003";
const PLAIN_ID: &str = "5b1c7e02-0000-4000-8000-000000000004";

struct Desk {
    app: App<MockRuntime>,
    base: PathBuf,
    _parent: TempDir,
}

#[cfg(test)]
impl Desk {
    fn open() -> Self {
        let parent = TempDir::new().unwrap();
        let base = parent.path().canonicalize().unwrap();
        for folder in ["home", "open/repo/ui", "open/plain", "trees"] {
            fs::create_dir_all(base.join(folder)).unwrap();
        }
        let repo = base.join("open/repo");
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.name", "Test"]);
        git(&repo, &["config", "user.email", "test@example.invalid"]);
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "base"]);
        let agents: Vec<Value> = ["claude", "codex"]
            .into_iter()
            .map(|name| {
                json!({
                    "name": name,
                    "program": recorder(&base, name),
                    "arguments": ["--search"],
                    "environment": {
                        "CLAUDE_CONFIG_DIR": base.join("bin"),
                        "CODEX_HOME": base.join("bin"),
                    },
                    "provider": "local",
                    "enabled": true,
                })
            })
            .collect();
        let settings = base.join("settings.json");
        let saved = json!({ "agents": agents, "worktree_directory": base.join("trees") });
        fs::write(&settings, saved.to_string()).unwrap();
        Self::restore(parent)
    }

    fn restore(parent: TempDir) -> Self {
        let base = parent.path().canonicalize().unwrap();
        let settings = base.join("settings.json");
        let selection = Selection::default();
        selection.choose(&base.join("open")).unwrap();
        let app = flow_desk::configure(
            mock_builder(),
            selection,
            Terminals::new(None, None),
            SettingsFile::new(settings),
            SearchPath::inherited(),
            base.join("home"),
            Confirmation::by(|_, _| false),
        )
        .build(flow_desk::context())
        .unwrap();
        flow_desk::window::open(app.handle()).unwrap();
        Self {
            app,
            base,
            _parent: parent,
        }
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

    fn list(&self) -> Value {
        self.call("list_past_sessions", json!({ "query": "", "reload": true }))
            .unwrap()["data"]
            .clone()
    }

    fn resume(&self, id: &str) -> Result<Value, Value> {
        self.call("resume_past_session", json!({ "id": id }))
    }

    fn start_in_repo(&self, agent: &str) -> Value {
        self.call(
            "create_agent_session",
            json!({"worktree":"repo","agent":agent,"place":{"kind":"here"}}),
        )
        .unwrap()
    }

    fn hook_key(&self, agent: &str) -> String {
        let path = self.base.join(format!("bin/{agent}.seen.hook"));
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Ok(text) = fs::read_to_string(&path)
                && text.ends_with('\n')
            {
                fs::remove_file(&path).unwrap();
                return text.trim().to_owned();
            }
            assert!(Instant::now() < deadline, "missing hook key");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn emit(&self, key: &str, state: &str, input: &Value) {
        self.emit_raw(key, state, &input.to_string());
    }

    fn emit_raw(&self, key: &str, state: &str, input: &str) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_flow-desk"))
            .args(["--flow-agent-hook", state])
            .env("FLOW_AGENT_HOOK_STATE", self.base.join("agent-hooks.jsonl"))
            .env("FLOW_AGENT_HOOK_SESSION", key)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        write!(child.stdin.take().unwrap(), "{input}").unwrap();
        assert!(child.wait().unwrap().success());
    }

    fn live(&self, session: &Value) -> Value {
        let all = self.call("list_agent_sessions", json!({})).unwrap();
        all.as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == session["id"])
            .unwrap()
            .clone()
    }

    fn claude(&self, id: &str, folder: &Path) {
        let line = json!({
            "type": "user",
            "cwd": folder,
            "timestamp": "2026-12-24T10:00:00.000Z",
            "message": { "content": "việc cũ" },
        });
        self.transcript(&format!(".claude/projects/-a/{id}.jsonl"), &[line]);
    }

    fn codex(&self, id: &str, folder: &Path) {
        let lines = [
            json!({ "type": "session_meta", "payload": { "id": id, "cwd": folder, "source": "cli" } }),
            json!({ "type": "response_item", "payload": { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "việc codex" }] } }),
        ];
        self.transcript(
            &format!(".codex/sessions/2026/12/24/rollout-{id}.jsonl"),
            &lines,
        );
    }

    fn transcript(&self, path: &str, lines: &[Value]) {
        let path = self.base.join("home").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        fs::write(path, text).unwrap();
    }

    fn recorded(&self, name: &str) -> String {
        let path = self.base.join(format!("bin/{name}.seen"));
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            match fs::read_to_string(&path) {
                Ok(text) if text.ends_with("end\n") => return text,
                _ => assert!(Instant::now() < deadline, "{name} did not run"),
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(test)]
fn git(folder: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .args(arguments)
        .current_dir(folder)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .status()
        .unwrap();
    assert!(status.success());
}

#[cfg(test)]
fn recorder(base: &Path, name: &str) -> PathBuf {
    let program = base.join("bin").join(name);
    fs::create_dir_all(base.join("bin")).unwrap();
    let seen = base.join(format!("bin/{name}.seen"));
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$FLOW_AGENT_HOOK_SESSION\" > '{}.hook'\n{{ pwd -P; printf '%s\\n' \"$@\" end; }} > '{}'\nsleep 60\n",
        seen.display(),
        seen.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[cfg(test)]
fn message(failure: &Value) -> &str {
    failure["error"]["message"].as_str().unwrap()
}

#[test]
fn tiếp_tục_phiên_chạy_lệnh_của_agent_trong_đúng_thư_mục_cũ() {
    let desk = Desk::open();
    let repo = desk.base.join("open/repo");
    desk.claude(CLAUDE_ID, &repo.join("ui"));
    desk.codex(CODEX_ID, &repo);
    assert_eq!(desk.list()["total"], 2);

    let session = desk.resume(CLAUDE_ID).unwrap();
    assert_eq!(session["name"], "claude");
    assert_eq!(session["branch"], "main");
    assert_eq!(session["worktree"], json!(repo));
    assert_eq!(session["owns_worktree"], false);
    assert_eq!(session["resumed_from"], CLAUDE_ID);
    assert_eq!(session["resumed_title"], "việc cũ");
    assert_eq!(
        desk.recorded("claude"),
        format!(
            "{}\n--resume\n{CLAUDE_ID}\n--permission-mode\nmanual\n--search\nend\n",
            repo.join("ui").display()
        )
    );
    let again = desk.resume(CLAUDE_ID).unwrap_err();
    assert!(message(&again).contains("already running"), "{again}");

    desk.resume(CODEX_ID).unwrap();
    assert_eq!(
        desk.recorded("codex"),
        format!(
            "{}\nresume\n{CODEX_ID}\n--sandbox\nread-only\n-c\napproval_policy=on-request\n-c\napprovals_reviewer=user\n--search\nend\n",
            repo.display()
        )
    );
    desk.call("stop_agent_session", json!({ "id": session["id"] }))
        .unwrap();
    desk.resume(CLAUDE_ID).unwrap();
}

#[test]
fn không_tiếp_tục_khi_thư_mục_mất_không_phải_git_hoặc_mã_lạ() {
    let desk = Desk::open();
    let gone = desk.base.join("trees/old");
    fs::create_dir_all(&gone).unwrap();
    desk.claude(GONE_ID, &gone);
    desk.claude(PLAIN_ID, &desk.base.join("open/plain"));
    desk.claude(CLAUDE_ID, &desk.base.join("home"));
    assert_eq!(desk.list()["elsewhere"], 1);
    fs::remove_dir(&gone).unwrap();
    let list = desk.list();
    let found = |id: &str| {
        let sessions = list["sessions"].as_array().unwrap();
        sessions
            .iter()
            .find(|session| session["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(found(GONE_ID)["folder_exists"], false);
    assert_eq!(found(PLAIN_ID)["folder_exists"], true);
    assert_eq!(found(PLAIN_ID)["worktree"], Value::Null);

    for (id, reason) in [
        (GONE_ID, "is gone"),
        (PLAIN_ID, "not inside a git worktree"),
        (CLAUDE_ID, "no past session"),
        ("--dangerously-skip-permissions", "no past session"),
    ] {
        let failure = desk.resume(id).unwrap_err();
        assert!(message(&failure).contains(reason), "{failure}");
    }
    assert_eq!(
        desk.call("list_agent_sessions", json!({})).unwrap(),
        json!([])
    );
    assert!(!desk.base.join("bin/claude.seen").exists());
}

#[test]
fn thư_mục_bị_thay_bằng_liên_kết_ra_ngoài_thì_không_tiếp_tục() {
    let desk = Desk::open();
    let folder = desk.base.join("trees/swapped");
    fs::create_dir_all(&folder).unwrap();
    desk.claude(CLAUDE_ID, &folder);
    assert_eq!(desk.list()["sessions"][0]["folder_exists"], true);
    fs::remove_dir(&folder).unwrap();
    std::os::unix::fs::symlink(desk.base.join("home"), &folder).unwrap();
    let failure = desk.resume(CLAUDE_ID).unwrap_err();
    assert!(message(&failure).contains("is gone"), "{failure}");
}

#[test]
fn xem_lịch_sử_không_ghi_tệp_nào_trong_home() {
    let desk = Desk::open();
    desk.claude(CLAUDE_ID, &desk.base.join("open/repo"));
    desk.list();
    let page = desk
        .call(
            "read_past_session",
            json!({ "id": CLAUDE_ID, "before": null }),
        )
        .unwrap();
    assert_eq!(page["data"]["turns"][0]["text"], "việc cũ");
    assert_eq!(page["data"]["turns"][0]["speaker"], "user");
    let entries = |path: &str| {
        fs::read_dir(desk.base.join("home").join(path))
            .unwrap()
            .count()
    };
    assert_eq!((entries(""), entries(".claude/projects/-a")), (1, 1));
}

#[test]
fn nguồn_thống_kê_mặc_định_tắt_và_thu_hồi_độc_lập() {
    let desk = Desk::open();
    desk.transcript(".claude/projects/a/one.jsonl",&[json!({"type":"assistant","timestamp":"2026-12-25T00:00:00Z","sessionId":"abc","uuid":"u","message":{"usage":{"input_tokens":1,"output_tokens":1}}})]);
    let read = || desk.call("read_agent_usage", json!({})).unwrap();
    let toggle = |agent: &str, enabled: bool| {
        desk.call("set_usage_source", json!({"agent":agent,"enabled":enabled}))
    };
    assert_eq!(read()["sources"][0]["enabled"], false);
    assert!(toggle("other", true).is_err());
    assert_eq!(toggle("claude", true).unwrap()["sources"][0]["files"], 1);
    assert_eq!(read()["sources"][1]["enabled"], false);
    assert_eq!(toggle("claude", false).unwrap()["sources"][0]["files"], 0);
    assert!(read()["rows"].as_array().unwrap().is_empty());
}

#[test]
fn không_chuyển_mã_phiên_cũ_cho_cli_khác_dù_tên_agent_vẫn_như_cũ() {
    let desk = Desk::open();
    let repo = desk.base.join("open/repo");
    desk.claude(CLAUDE_ID, &repo);
    desk.codex(CODEX_ID, &repo);
    assert_eq!(desk.list()["total"], 2);

    let settings = desk.base.join("settings.json");
    let mut saved: Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    saved["agents"][0]["program"] = json!(desk.base.join("bin/codex"));
    saved["agents"][1]["program"] = json!(desk.base.join("bin/claude"));
    fs::write(&settings, saved.to_string()).unwrap();

    for id in [CLAUDE_ID, CODEX_ID] {
        let failure = desk.resume(id).unwrap_err();
        assert!(message(&failure).contains("does not match"), "{failure}");
    }
    assert_eq!(
        desk.call("list_agent_sessions", json!({})).unwrap(),
        json!([])
    );
    assert!(!desk.base.join("bin/codex.seen").exists());
    assert!(!desk.base.join("bin/claude.seen").exists());
}

fn claude_hook(id: &str) -> Value {
    json!({"session_id":id, "transcript_path":format!("/home/user/.claude/projects/-repo/{id}.jsonl")})
}

fn codex_hook(id: &str) -> Value {
    json!({"session_id":id, "transcript_path":format!("/home/user/.codex/sessions/2026/12/26/rollout-2026-12-26T01-02-03-{id}.jsonl")})
}

#[test]
fn hai_phiên_mới_cùng_thư_mục_ghép_theo_mã_hook_và_chặn_mở_trùng() {
    let desk = Desk::open();
    let repo = desk.base.join("open/repo");
    desk.claude(CLAUDE_ID, &repo);
    desk.claude(PLAIN_ID, &repo);
    desk.codex(CODEX_ID, &repo);
    desk.list();
    let first = desk.start_in_repo("claude");
    let one = desk.hook_key("claude");
    let second = desk.start_in_repo("claude");
    let two = desk.hook_key("claude");
    let codex = desk.start_in_repo("codex");
    let three = desk.hook_key("codex");
    desk.emit(&two, "waiting", &claude_hook(PLAIN_ID));
    desk.emit(&one, "done", &claude_hook(CLAUDE_ID));
    desk.emit(&three, "working", &codex_hook(CODEX_ID));
    for (session, id) in [(&first, CLAUDE_ID), (&second, PLAIN_ID), (&codex, CODEX_ID)] {
        let live = desk.live(session);
        assert_eq!(live["agent_session_id"], id);
        assert_eq!(live["resumed_from"], Value::Null);
        assert!(message(&desk.resume(id).unwrap_err()).contains("already running"));
    }
}

#[test]
fn agent_dùng_thư_mục_cấu_hình_riêng_vẫn_ghép_mã_và_bỏ_dòng_của_cli_con() {
    let desk = Desk::open();
    let repo = desk.base.join("open/repo");
    desk.claude(CLAUDE_ID, &repo);
    desk.codex(CODEX_ID, &repo);
    desk.list();
    let at = |folder: &str, hook: Value| {
        let path = hook["transcript_path"].as_str().unwrap();
        let path = path.replace("/home/user/.claude", folder);
        let path = path.replace("/home/user/.codex", folder);
        json!({"session_id": hook["session_id"], "transcript_path": path})
    };
    let claude = desk.start_in_repo("claude");
    let claude_key = desk.hook_key("claude");
    let codex = desk.start_in_repo("codex");
    let codex_key = desk.hook_key("codex");
    let from_claude = at("/profiles/one/home", claude_hook(CLAUDE_ID));
    let from_codex = at("/home/user/projects/account", codex_hook(CODEX_ID));
    desk.emit(&claude_key, "working", &from_claude);
    desk.emit(&codex_key, "working", &from_codex);
    desk.emit(&claude_key, "done", &from_codex);
    desk.emit(&codex_key, "done", &from_claude);
    for (session, id) in [(&claude, CLAUDE_ID), (&codex, CODEX_ID)] {
        let live = desk.live(session);
        assert_eq!(live["agent_session_id"], id);
        assert_eq!(live["state"], "running", "{id}");
        assert_eq!(live["invalid_hook_lines"], 2, "{id}");
        assert!(message(&desk.resume(id).unwrap_err()).contains("already running"));
    }
}

#[test]
fn đổi_mã_sau_khi_tiếp_tục_thì_chỉ_chặn_mã_hiện_tại_đúng_họ_cli() {
    let desk = Desk::open();
    let repo = desk.base.join("open/repo");
    desk.claude(CLAUDE_ID, &repo);
    desk.claude(PLAIN_ID, &repo);
    desk.codex(CODEX_ID, &repo);
    desk.list();
    let first = desk.resume(CLAUDE_ID).unwrap();
    let key = desk.hook_key("claude");
    desk.emit(&key, "working", &json!({}));
    assert!(message(&desk.resume(CLAUDE_ID).unwrap_err()).contains("already running"));
    desk.emit(&key, "working", &claude_hook(PLAIN_ID));
    desk.emit(&key, "done", &json!({}));
    assert_eq!(desk.live(&first)["resumed_from"], CLAUDE_ID);
    assert!(message(&desk.resume(PLAIN_ID).unwrap_err()).contains("already running"));
    desk.resume(CLAUDE_ID).unwrap();
    desk.emit(&key, "working", &claude_hook(CODEX_ID));
    assert_eq!(desk.live(&first)["agent_session_id"], CODEX_ID);
    desk.resume(CODEX_ID).unwrap();
    desk.resume(PLAIN_ID).unwrap();
}

#[test]
fn mã_hook_sai_được_đếm_không_lưu_giá_trị_và_không_ghi_đè_mã_đúng() {
    let desk = Desk::open();
    let session = desk.start_in_repo("codex");
    let key = desk.hook_key("codex");
    desk.emit(&key, "working", &json!({}));
    assert!(desk.live(&session)["agent_session_id"].is_null());
    desk.emit(&key, "working", &codex_hook(CODEX_ID));
    for bad in [
        json!("not-a-session"),
        json!(123),
        json!("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
    ] {
        desk.emit(&key, "done", &json!({"session_id":bad}));
    }
    let live = desk.live(&session);
    assert_eq!(live["invalid_hook_lines"], 3);
    assert_eq!(live["state"], "done");
    assert_eq!(live["agent_session_id"], CODEX_ID);
    let contents = fs::read_to_string(desk.base.join("agent-hooks.jsonl")).unwrap();
    assert!(!contents.contains("not-a-session"));
}

#[test]
fn hook_thiếu_mã_vẫn_báo_trạng_thái_còn_json_hỏng_bị_đếm_và_bỏ_qua() {
    let desk = Desk::open();
    let session = desk.start_in_repo("claude");
    let key = desk.hook_key("claude");
    desk.emit(&key, "working", &claude_hook(CLAUDE_ID));
    desk.emit(&key, "waiting", &json!({}));
    desk.emit_raw(&key, "done", r#"{"session_id":"#);
    let live = desk.live(&session);
    assert_eq!(live["invalid_hook_lines"], 1);
    assert_eq!(live["state"], "waiting");
    assert_eq!(live["agent_session_id"], CLAUDE_ID);
}

#[test]
fn hai_lệnh_tiếp_tục_đồng_thời_chỉ_mở_một_phiên() {
    let desk = Desk::open();
    let repo = desk.base.join("open/repo");
    desk.claude(CLAUDE_ID, &repo);
    let history = desk.app.state::<flow_local::past_sessions::PastSessions>();
    let past = history.find(&[repo], CLAUDE_ID).unwrap();
    let agents = desk.app.state::<flow_desk::agent_runtime::AgentRuntime>();
    let ready = std::sync::Barrier::new(2);
    let resume = || {
        ready.wait();
        agents.resume(&past)
    };
    let results = std::thread::scope(|scope| {
        let other = scope.spawn(resume);
        [resume(), other.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|answer| answer.is_ok()).count(), 1);
    let error = results.into_iter().find_map(Result::err).unwrap();
    assert!(error.to_string().contains("already running"), "{error}");
}

#[test]
fn hook_từ_cli_con_khác_họ_không_chiếm_phiên_cha_ở_cả_hai_chiều() {
    let desk = Desk::open();
    let repo = desk.base.join("open/repo");
    desk.claude(CLAUDE_ID, &repo);
    desk.codex(CODEX_ID, &repo);
    desk.list();
    for (agent, id, parent, child) in [
        (
            "claude",
            CLAUDE_ID,
            claude_hook(CLAUDE_ID),
            codex_hook(CODEX_ID),
        ),
        (
            "codex",
            CODEX_ID,
            codex_hook(CODEX_ID),
            claude_hook(CLAUDE_ID),
        ),
    ] {
        let session = desk.start_in_repo(agent);
        let key = desk.hook_key(agent);
        desk.emit(&key, "working", &parent);
        desk.emit(&key, "done", &child);
        let live = desk.live(&session);
        assert_eq!(live["agent_session_id"], id);
        assert_eq!(live["state"], "running");
        assert_eq!(
            live["invalid_hook_lines"],
            if agent == "claude" { 1 } else { 2 }
        );
        assert!(message(&desk.resume(id).unwrap_err()).contains("already running"));
    }
    let log = fs::read_to_string(desk.base.join("agent-hooks.jsonl")).unwrap();
    assert!(!log.contains("/home/user"));
}

#[test]
fn chưa_rõ_họ_hook_vẫn_cập_nhật_trạng_thái_nhưng_không_gán_mã() {
    let desk = Desk::open();
    let session = desk.start_in_repo("codex");
    let key = desk.hook_key("codex");
    desk.emit(
        &key,
        "working",
        &json!({"session_id":CODEX_ID,"transcript_path":null}),
    );
    assert!(desk.live(&session)["agent_session_id"].is_null());
    desk.emit(&key, "working", &codex_hook(CODEX_ID));
    desk.emit(
        &key,
        "waiting",
        &json!({"session_id":PLAIN_ID,"message":"Allow?"}),
    );
    let live = desk.live(&session);
    assert_eq!(live["agent_session_id"], CODEX_ID);
    assert_eq!(live["state"], "waiting");
    assert_eq!(live["question"], "Allow?");
}

#[test]
fn phiên_giữ_lựa_chọn_riêng_và_tiếp_tục_kiểm_lại_fast() {
    let desk = Desk::open();
    desk.claude(CLAUDE_ID, &desk.base.join("open/repo"));
    desk.list();
    let path = desk.base.join("settings.json");
    let mut saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let mut set = |model: &str, speed: &str| {
        saved["agents"][0]["model"] = json!(model);
        saved["agents"][0]["speed"] = json!(speed);
        fs::write(&path, saved.to_string()).unwrap();
    };
    set("sonnet", "inherit");
    let first = desk.start_in_repo("claude");
    desk.hook_key("claude");
    set("opus", "standard");
    let second = desk.start_in_repo("claude");
    desk.hook_key("claude");
    assert_eq!(desk.live(&first)["selection"]["model"], "sonnet");
    let selection = &desk.live(&second)["selection"];
    assert_eq!(selection["model"], "opus");
    assert_eq!(selection["speed"], "standard");
    assert_eq!(selection["model_origin"], "requested");
    assert!(desk.recorded("claude").contains(r#"{"fastMode":false}"#));
    set("opus", "fast");
    assert!(message(&desk.resume(CLAUDE_ID).unwrap_err()).contains("fast mode"));
}

#[test]
fn cli_mất_kết_nối_giữ_mã_cuối_và_chỉ_tiếp_tục_khi_được_yêu_cầu() {
    let desk = Desk::open();
    let repo = desk.base.join("open/repo");
    desk.claude(CLAUDE_ID, &repo);
    let program = desk.base.join("bin/claude");
    let script = fs::read_to_string(&program).unwrap();
    fs::write(
        &program,
        script.replace(
            "sleep 60",
            "while [ ! -f disconnect ]; do sleep 0.05; done; exit 75",
        ),
    )
    .unwrap();
    let first = desk.start_in_repo("claude");
    let key = desk.hook_key("claude");
    desk.emit(&key, "waiting", &claude_hook(CLAUDE_ID));
    assert_eq!(desk.live(&first)["agent_session_id"], CLAUDE_ID);
    fs::write(repo.join("disconnect"), "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let ended = desk.live(&first);
        if ended["state"] == "failed" {
            assert_eq!(ended["exit_code"], 75);
            assert_eq!(ended["agent_session_id"], CLAUDE_ID);
            assert!(ended["question"].is_null());
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    desk.emit(&key, "working", &claude_hook(PLAIN_ID));
    assert_eq!(desk.live(&first)["agent_session_id"], CLAUDE_ID);
    assert!(!desk.base.join("bin/claude.seen.hook").exists());
    fs::write(&program, script).unwrap();
    desk.list();
    let next = desk.resume(CLAUDE_ID).unwrap();
    assert_ne!(first["id"], next["id"]);
    assert_eq!(next["resumed_from"], CLAUDE_ID);
    assert!(message(&desk.resume(CLAUDE_ID).unwrap_err()).contains("already running"));
}

#[test]
fn cli_im_lặng_phải_dừng_trước_khi_nối_lại_và_không_nhận_hook_muộn() {
    let desk = Desk::open();
    desk.codex(CODEX_ID, &desk.base.join("open/repo"));
    desk.list();
    let first = desk.start_in_repo("codex");
    let key = desk.hook_key("codex");
    desk.emit(&key, "waiting", &codex_hook(CODEX_ID));
    assert!(message(&desk.resume(CODEX_ID).unwrap_err()).contains("already running"));
    desk.call("stop_agent_session", json!({"id":first["id"]}))
        .unwrap();
    desk.emit(&key, "done", &codex_hook(PLAIN_ID));
    let stopped = desk.live(&first);
    assert_eq!(stopped["agent_session_id"], CODEX_ID);
    assert_eq!(stopped["state"], "stopped");
    assert!(stopped["question"].is_null());
    assert_eq!(desk.resume(CODEX_ID).unwrap()["resumed_from"], CODEX_ID);
}

#[test]
fn mở_lại_desk_chỉ_nối_lại_khi_chọn_lịch_sử_và_không_chạy_lặp() {
    let desk = Desk::open();
    desk.claude(CLAUDE_ID, &desk.base.join("open/repo"));
    desk.list();
    let first = desk.resume(CLAUDE_ID).unwrap();
    desk.hook_key("claude");
    desk.call("stop_agent_session", json!({"id":first["id"]}))
        .unwrap();
    let Desk {
        app,
        _parent: parent,
        ..
    } = desk;
    drop(app);
    let desk = Desk::restore(parent);
    assert_eq!(
        desk.call("list_agent_sessions", json!({})).unwrap(),
        json!([])
    );
    assert_eq!(desk.list()["total"], 1);
    assert!(!desk.base.join("bin/claude.seen.hook").exists());
    let restored = desk.resume(CLAUDE_ID).unwrap();
    assert_eq!(restored["resumed_from"], CLAUDE_ID);
    desk.hook_key("claude");
    assert!(message(&desk.resume(CLAUDE_ID).unwrap_err()).contains("already running"));
}
