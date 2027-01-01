use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flow_desk::folder::Selection;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_desk::terminals::{ShellTab, Terminals};
use flow_desk::window::{Confirmation, Leaving};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, Channel, InvokeBody, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager, RunEvent, WebviewWindow};
use tempfile::TempDir;

mod session_host;

#[derive(Default)]
struct Received {
    output: String,
    bytes: usize,
    messages: usize,
    events: Vec<Value>,
}

#[cfg(test)]
impl Received {
    fn event(&self, kind: &str) -> Option<Value> {
        self.events
            .iter()
            .rev()
            .find(|event| event["kind"] == kind)
            .cloned()
    }
}

struct Desk {
    app: App<MockRuntime>,
    pages: Arc<Mutex<HashMap<u32, Received>>>,
    home: TempDir,
}

#[cfg(test)]
impl Desk {
    fn open(root: &Path) -> Self {
        Self::with_shell(root, "/bin/sh")
    }

    fn with_shell(root: &Path, shell: &str) -> Self {
        let selection = Selection::default();
        selection.choose(root).unwrap();
        let pages = Arc::<Mutex<HashMap<u32, Received>>>::default();
        let received = Arc::clone(&pages);
        let builder = mock_builder().channel_interceptor(move |_, channel, _, body| {
            let mut pages = received.lock().unwrap();
            let page = pages.entry(channel.0).or_default();
            match body {
                InvokeResponseBody::Raw(bytes) => {
                    page.output.push_str(&String::from_utf8_lossy(bytes));
                    page.bytes += bytes.len();
                    page.messages += 1;
                }
                InvokeResponseBody::Json(event) => {
                    page.events.push(serde_json::from_str(event).unwrap());
                }
            }
            true
        });
        let home = TempDir::new().unwrap();
        let terminals = Terminals::over(
            Some(PathBuf::from(shell)),
            session_host::hosted(home.path()),
        );
        let settings = SettingsFile::new(home.path().join("settings.json"));
        let app = flow_desk::configure(
            builder,
            selection,
            terminals,
            settings,
            SearchPath::inherited(),
            home.path().to_path_buf(),
            Confirmation::by(|_, _| false),
        )
        .build(flow_desk::context())
        .unwrap();
        assert_eq!(
            flow_desk::restore(app.handle()),
            flow_desk::agent_runtime::NotRestored::default()
        );
        flow_desk::window::open(app.handle()).unwrap();
        Self { app, pages, home }
    }

    fn call(&self, command: &str, input: Value) -> Result<Value, Value> {
        call(
            &self.app.get_webview_window("main").unwrap(),
            command,
            input,
        )
    }

    fn open_terminal(&self, path: &str, channel: u32) -> Result<Value, Value> {
        self.call("open_terminal", request(path, channel))
    }

    fn open_pane(&self, pane: &str, channel: u32) -> Result<Value, Value> {
        let mut input = request("", channel);
        input["pane"] = json!(pane);
        self.call("open_terminal", input)
    }

    fn reload_page(&self) {
        flow_desk::window::on_window_loading(self.app.handle());
    }

    fn write(&self, id: &Value, input: &str) {
        self.call("write_terminal", json!({ "id": id, "input": input }))
            .unwrap();
    }

    #[track_caller]
    fn wait_for<T>(&self, channel: u32, find: impl Fn(&Received) -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            {
                let mut pages = self.pages.lock().unwrap();
                let page = pages.entry(channel).or_default();
                if let Some(found) = find(page) {
                    return found;
                }
                let tail = page.output.lines().rev().take(3).collect::<Vec<_>>();
                assert!(
                    Instant::now() < deadline,
                    "{} bytes, {tail:?}, {:?}",
                    page.bytes,
                    page.events
                );
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn wait_for_output(&self, channel: u32, text: &str) {
        self.wait_for(channel, |page| page.output.contains(text).then_some(()));
    }

    fn background_process(&self, id: &Value, channel: u32) -> u32 {
        self.write(id, "nohup sleep 600 >/dev/null 2>&1 & echo pid=$!=\n");
        self.wait_for(channel, |page| {
            page.output
                .split("pid=")
                .find_map(|rest| rest.split_once('=')?.0.parse().ok())
        })
    }
}

#[cfg(test)]
fn call(page: &WebviewWindow<MockRuntime>, command: &str, input: Value) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: command.to_owned(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: InvokeBody::Json(input),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_owned(),
    };
    get_ipc_response(page, request).map(|body| body.deserialize().unwrap())
}

#[cfg(test)]
fn request(path: &str, channel: u32) -> Value {
    json!({ "path": path, "rows": 24, "columns": 80, "output": format!("__CHANNEL__:{channel}") })
}

#[cfg(test)]
fn is_running(pid: u32) -> bool {
    let listed = Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "pid="])
        .output()
        .unwrap();
    !listed.stdout.iter().all(u8::is_ascii_whitespace)
}

#[cfg(test)]
fn assert_stops(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while is_running(pid) {
        assert!(Instant::now() < deadline, "process {pid} survived");
        thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn mở_ghi_đọc_đổi_cỡ_và_đóng_terminal_qua_ipc() {
    let root = TempDir::new().unwrap();
    fs::create_dir_all(root.path().join("packages/web")).unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_terminal("packages/web", 7).unwrap();
    desk.write(&id, "echo \"at=${PWD##*/}\" \"term=$TERM\"\n");
    desk.wait_for_output(7, "at=web term=xterm-256color");
    desk.call(
        "resize_terminal",
        json!({ "id": id, "rows": 31, "columns": 97 }),
    )
    .unwrap();
    desk.write(&id, "stty size\n");
    desk.wait_for_output(7, "31 97");
    let background = desk.background_process(&id, 7);
    assert!(is_running(background));
    desk.call("close_terminal", json!({ "id": id })).unwrap();
    assert_stops(background);
    let failure = desk
        .call("write_terminal", json!({ "id": id, "input": "ls\n" }))
        .unwrap_err();
    assert_eq!(failure["error"]["code"], "invalid_argument");
}

#[test]
fn từ_chối_mở_terminal_ngoài_thư_mục_đã_chọn_hoặc_qua_liên_kết() {
    let parent = TempDir::new().unwrap();
    fs::create_dir_all(parent.path().join("repo/src")).unwrap();
    fs::create_dir_all(parent.path().join("other/inner")).unwrap();
    fs::write(parent.path().join("repo/a.ts"), "").unwrap();
    symlink(
        parent.path().join("other"),
        parent.path().join("repo/linked"),
    )
    .unwrap();
    let desk = Desk::open(&parent.path().join("repo"));
    let absolute = parent.path().join("other");
    for (path, reason) in [
        ("../other", "open that folder"),
        ("src/../../other", "open that folder"),
        (absolute.to_str().unwrap(), "open that folder"),
        ("linked", "symbolic link"),
        ("linked/inner", "symbolic link"),
        ("a.ts", "not a folder"),
        ("missing", "no such file"),
    ] {
        let failure = desk.open_terminal(path, 1).unwrap_err();
        assert_eq!(failure["error"]["code"], "invalid_argument", "{path}");
        let message = failure["error"]["message"].as_str().unwrap();
        assert!(message.contains(reason), "{message}");
    }
    assert!(desk.pages.lock().unwrap().is_empty());
}

#[test]
fn trang_không_chọn_được_chương_trình_hay_biến_môi_trường() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let mut input = request("", 3);
    for name in ["shell", "program", "command"] {
        input[name] = json!("/usr/bin/false");
    }
    input["arguments"] = json!(["-c", "exit 9"]);
    input["environment"] = json!({ "INJECTED": "yes" });
    let id = desk.call("open_terminal", input).unwrap();
    desk.write(&id, "echo \"shell=$0 injected=[$INJECTED]\"\n");
    desk.wait_for_output(3, "shell=/bin/sh injected=[]");
}

#[test]
fn cỡ_sai_hoặc_shell_không_có_thì_báo_nguyên_nhân() {
    let root = TempDir::new().unwrap();
    let desk = Desk::with_shell(root.path(), "/does/not/exist");
    let failure = desk.open_terminal("", 1).unwrap_err();
    let message = failure["error"]["message"].as_str().unwrap();
    assert!(message.contains("/does/not/exist"), "{message}");
    let mut input = request("", 1);
    input["rows"] = json!(0);
    let failure = desk.call("open_terminal", input).unwrap_err();
    assert_eq!(failure["error"]["code"], "invalid_argument");
}

#[test]
fn shell_tự_thoát_thì_báo_mã_thoát_và_dọn_tiến_trình_nền() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_terminal("", 5).unwrap();
    let background = desk.background_process(&id, 5);
    desk.write(&id, "exit 23\n");
    let event = desk.wait_for(5, |page| page.event("exited"));
    assert_eq!(
        event,
        json!({ "kind": "exited", "code": 23, "signal": null })
    );
    assert_stops(background);
}

#[test]
fn báo_tên_tiến_trình_tiền_cảnh_khi_đổi_kể_cả_lệnh_không_in_gì() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_terminal("", 6).unwrap();
    let wait_for_process = |name: &str| {
        desk.wait_for(6, |page| {
            (page.event("foreground")?["process"] == name).then_some(())
        });
    };
    wait_for_process("sh");
    desk.write(&id, "sleep 600\n");
    wait_for_process("sleep");
    desk.write(&id, "\u{3}");
    wait_for_process("sh");
    let names = desk.wait_for(6, |page| {
        Some(
            page.events
                .iter()
                .map(|event| event["process"].clone())
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(names, ["sh", "sleep", "sh"]);
}

#[test]
fn dừng_tất_cả_rồi_thoát_thì_không_còn_tiến_trình_con() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let mut processes = Vec::new();
    for channel in 1..=3 {
        let id = desk.open_terminal("", channel).unwrap();
        desk.write(&id, "echo shell=$$=\n");
        processes.push(desk.wait_for(channel, |page| {
            page.output
                .split("shell=")
                .find_map(|rest| rest.split_once('=')?.0.parse().ok())
        }));
        processes.push(desk.background_process(&id, channel));
    }
    assert!(processes.iter().all(|pid| is_running(*pid)));
    flow_desk::window::stop(desk.app.handle(), Leaving::Everything);
    flow_desk::on_event(desk.app.handle(), RunEvent::Exit);
    for pid in processes {
        assert!(!is_running(pid), "process {pid} survived");
    }
}

#[test]
fn đóng_cửa_sổ_chính_thì_terminal_vẫn_chạy_và_mở_lại_nối_đúng_shell() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_pane("terminal-a", 1).unwrap();
    let process = desk.background_process(&id, 1);
    flow_desk::on_window_destroyed(desk.app.handle(), "resources");
    flow_desk::on_window_destroyed(desk.app.handle(), "main");
    assert!(is_running(process));
    assert_eq!(desk.open_pane("terminal-a", 2).unwrap(), id);
    desk.call("close_terminal", json!({ "id": id })).unwrap();
    assert_stops(process);
}

#[test]
fn trang_tải_lại_thì_tab_nối_lại_đúng_shell_đang_chạy_và_hiện_lại_đầu_ra() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_pane("terminal-a", 1).unwrap();
    let process = desk.background_process(&id, 1);
    desk.write(&id, "KEPT=yes; echo before-$((1+1))\n");
    desk.wait_for_output(1, "before-2");
    desk.reload_page();
    assert_eq!(desk.open_pane("terminal-a", 2).unwrap(), id);
    desk.wait_for_output(2, "before-2");
    desk.write(&id, "echo after-$KEPT\n");
    desk.wait_for_output(2, "after-yes");
    assert!(is_running(process));
    let old = desk.wait_for(1, |page| {
        Some((page.output.contains("after-yes"), page.event("exited")))
    });
    assert_eq!(old, (false, None));
    assert!(desk.open_pane("terminal-a", 3).is_err());
    assert_ne!(desk.open_pane("terminal-b", 4).unwrap(), id);
    desk.call("close_terminal", json!({ "id": id })).unwrap();
    assert_stops(process);
    assert_ne!(desk.open_pane("terminal-a", 5).unwrap(), id);
}

#[test]
fn hai_yêu_cầu_mở_cùng_tab_một_lúc_thì_chỉ_có_một_shell() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    for round in 0..8 {
        let pane = format!("tab-{round}");
        let page = desk.app.get_webview_window("main").unwrap();
        let ready = std::sync::Barrier::new(2);
        let opened = thread::scope(|scope| {
            let runs = [round * 2 + 1, round * 2 + 2].map(|channel| {
                let (page, pane, ready) = (page.clone(), &pane, &ready);
                scope.spawn(move || {
                    let mut input = request("", channel);
                    input["pane"] = json!(pane);
                    ready.wait();
                    call(&page, "open_terminal", input)
                })
            });
            runs.map(|run| run.join().unwrap())
        });
        let shells = opened.iter().flatten().collect::<Vec<_>>();
        assert_eq!(shells.len(), 1, "{opened:?}");
    }
}

#[test]
fn trang_tải_lại_khi_tab_đang_mở_dở_thì_trang_mới_nhận_đúng_shell_đó() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let page = desk.app.get_webview_window("main").unwrap();
    let home = desk.home.path();
    let hold = home.join(session_host::HOLD);
    fs::write(&hold, "").unwrap();
    let left = thread::scope(|scope| {
        let old = scope.spawn(|| {
            let mut input = request("", 1);
            input["pane"] = json!("tab");
            call(&page, "open_terminal", input)
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        while !home.join(session_host::BEGUN).exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        desk.reload_page();
        fs::remove_file(&hold).unwrap();
        old.join().unwrap()
    });
    let left = left.unwrap_err().to_string();
    assert!(left.contains("page reloaded"), "{left}");
    let id = desk.open_pane("tab", 2).unwrap();
    desk.write(&id, "echo sẵn-sàng\n");
    desk.wait_for_output(2, "sẵn-sàng");
}

#[test]
fn shell_thoát_lúc_chưa_có_trang_thì_trang_mới_vẫn_thấy_đầu_ra_và_mã_thoát() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_pane("terminal-a", 1).unwrap();
    desk.write(&id, "sleep 1; echo last-$((1+1)); exit 7\n");
    desk.wait_for_output(1, "sleep 1");
    desk.reload_page();
    thread::sleep(Duration::from_secs(2));
    assert_eq!(desk.open_pane("terminal-a", 2).unwrap(), id);
    desk.wait_for_output(2, "last-2");
    let event = desk.wait_for(2, |page| page.event("exited"));
    assert_eq!(event["code"], 7);
}

#[track_caller]
fn wait_for_file(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "{} never appeared",
            path.display()
        );
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(200));
}

#[test]
fn trang_tải_lại_khi_còn_đầu_ra_chưa_đọc_thì_nhận_phần_cuối_và_số_byte_bị_bỏ() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_pane("terminal-a", 1).unwrap();
    desk.call(
        "resize_terminal",
        json!({ "id": id, "rows": 30, "columns": 90 }),
    )
    .unwrap();
    desk.write(
        &id,
        "yes 0123456789 | head -c 3000000; echo done-$((1+1)); touch printed\n",
    );
    desk.wait_for(1, |page| (page.bytes >= 512 * 1024).then_some(()));
    wait_for_file(&root.path().join("printed"));
    desk.reload_page();
    assert_eq!(desk.open_pane("terminal-a", 2).unwrap(), id);
    desk.wait_for_output(2, "done-2");
    let (bytes, discarded, is_whole_line) = desk.wait_for(2, |page| {
        let discarded = page.event("discarded")?["bytes"].as_u64()?;
        Some((
            page.bytes,
            discarded,
            page.output.starts_with("0123456789\r\n"),
        ))
    });
    assert!(bytes <= 1024 * 1024 + 4096, "{bytes}");
    assert!(discarded > 2_000_000, "{discarded}");
    assert!(is_whole_line);
    desk.call("acknowledge_terminal", json!({ "id": id, "bytes": bytes }))
        .unwrap();
    desk.write(&id, "stty size\n");
    desk.wait_for_output(2, "29 90");
}

#[test]
fn desk_bị_sigkill_thì_phiên_chạy_tiếp_còn_tiến_trình_giữ_phiên_bị_sigkill_thì_dọn_hết() {
    let folder = TempDir::new().unwrap();
    let mut desk = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "desk_thử_nghiệm_bị_sigkill", "--nocapture"])
        .env("FLOW_DESK_TO_KILL", folder.path())
        .spawn()
        .unwrap();
    let mut processes = Vec::new();
    for name in ["shell", "background", "detached"] {
        let file = folder.path().join(name);
        let deadline = Instant::now() + Duration::from_secs(20);
        processes.push(loop {
            let written = fs::read_to_string(&file).unwrap_or_default();
            if let Ok(pid) = written.trim().parse::<u32>() {
                break pid;
            }
            assert!(Instant::now() < deadline, "no process id in {name}");
            thread::sleep(Duration::from_millis(20));
        });
    }
    assert!(processes.iter().all(|pid| is_running(*pid)));
    desk.kill().unwrap();
    desk.wait().unwrap();
    thread::sleep(Duration::from_millis(1500));
    assert!(processes.iter().all(|pid| is_running(*pid)));
    let host = Command::new("/bin/ps")
        .args(["-p", &processes[0].to_string(), "-o", "ppid="])
        .output()
        .unwrap();
    let host = String::from_utf8(host.stdout).unwrap();
    let killed = Command::new("/bin/kill").args(["-9", host.trim()]).status();
    assert!(killed.unwrap().success());
    thread::sleep(Duration::from_secs(2));
    for pid in processes {
        assert!(!is_running(pid), "process {pid} survived");
    }
}

#[test]
fn desk_thử_nghiệm_bị_sigkill() {
    let Some(folder) = std::env::var_os("FLOW_DESK_TO_KILL").map(PathBuf::from) else {
        return;
    };
    let desk = Desk::open(&folder);
    let id = desk.open_terminal("", 1).unwrap();
    let helper = std::env::current_exe().unwrap();
    desk.write(
        &id,
        &format!(
            "echo $$ > shell; nohup sleep 600 >/dev/null 2>&1 & echo $! > background; \
             (FLOW_DESK_DETACHED=detached '{}' --exact tiến_trình_tách_phiên_thử_nghiệm >/dev/null 2>&1 &)\n",
            helper.display()
        ),
    );
    thread::sleep(Duration::from_secs(30));
}

#[test]
fn tiến_trình_tách_phiên_thử_nghiệm() {
    let Some(file) = std::env::var_os("FLOW_DESK_DETACHED") else {
        return;
    };
    nix::unistd::setsid().unwrap();
    fs::write(file, std::process::id().to_string()).unwrap();
    thread::sleep(Duration::from_secs(60));
}

#[test]
fn đầu_ra_dừng_gửi_khi_trang_chưa_đọc_kịp_và_đếm_phần_bị_bỏ() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_terminal("", 2).unwrap();
    desk.write(
        &id,
        "yes 0123456789 | head -c 6000000; echo done-$((1+1)); touch printed\n",
    );
    let held = desk.wait_for(2, |page| (page.bytes >= 512 * 1024).then_some(page.bytes));
    wait_for_file(&root.path().join("printed"));
    let still = desk.wait_for(2, |page| Some(page.bytes));
    assert!(still <= held + 2 * 1024 * 1024, "{held} {still}");
    let mut read = 0;
    let mut is_done = false;
    while !is_done {
        let received = desk.wait_for(2, |page| (page.bytes > read).then_some(page.bytes));
        desk.call(
            "acknowledge_terminal",
            json!({ "id": id, "bytes": received - read }),
        )
        .unwrap();
        read = received;
        is_done = desk.wait_for(2, |page| Some(page.output.contains("done-2")));
    }
    let discarded = desk.wait_for(2, |page| {
        page.events
            .iter()
            .rev()
            .find_map(|event| event["bytes"].as_u64())
    });
    assert!(discarded > 0);
}

#[test]
fn terminal_bị_khuất_gộp_đầu_ra_mà_không_mất_dòng_nào() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let id = desk.open_terminal("", 3).unwrap();
    let show = |shown: bool| {
        desk.call("set_terminal_shown", json!({ "id": id, "shown": shown }))
            .unwrap();
    };
    let print = |name: &str| {
        let before = desk.wait_for(3, |page| Some(page.messages));
        desk.write(
            &id,
            &format!(
                "for i in $(seq 100 139); do echo {name}-$i-; sleep 0.05; done; echo {name}-$((1+1))\n"
            ),
        );
        desk.wait_for_output(3, &format!("{name}-2"));
        let (messages, output) =
            desk.wait_for(3, |page| Some((page.messages, page.output.clone())));
        for line in 100..140 {
            assert!(output.contains(&format!("\n{name}-{line}-\r\n")), "{line}");
        }
        messages - before
    };
    let shown = print("shown");
    show(false);
    let hidden = print("hidden");
    show(true);
    let shown_again = print("again");
    assert!(shown >= 30 && shown_again >= 30, "{shown} {shown_again}");
    assert!(hidden <= 12, "{hidden}");
}

#[test]
fn mở_terminal_trong_worktree_và_từ_chối_worktree_nằm_ngoài() {
    let parent = TempDir::new().unwrap();
    let root = parent.path().join("repo");
    fs::create_dir(&root).unwrap();
    let git = |arguments: &[&str]| {
        let done = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(arguments)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(done.status.success(), "{done:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["commit", "-q", "--allow-empty", "-m", "first"]);
    git(&["worktree", "add", "-q", "-b", "inside", ".worktrees/inside"]);
    git(&["worktree", "add", "-q", "-b", "outside", "../outside"]);
    let desk = Desk::open(&root);
    assert!(desk.open_terminal("../outside", 4).is_err());
    let id = desk.open_terminal(".worktrees/inside", 4).unwrap();
    desk.write(&id, "git branch --show-current\n");
    desk.wait_for_output(4, "inside\r\n");
}

#[test]
fn hỏi_shell_đang_chạy_thì_nhận_đúng_cây_và_ô_của_từng_shell() {
    let root = TempDir::new().unwrap();
    let desk = Desk::open(root.path());
    let running = || desk.call("list_terminals", json!({})).unwrap();
    assert_eq!(running(), json!([]));
    let id = desk.open_pane("terminal-a", 1).unwrap();
    assert_eq!(running(), json!([{ "path": "", "pane": "terminal-a" }]));
    desk.call("close_terminal", json!({ "id": id })).unwrap();
    assert_eq!(running(), json!([]));
}

#[cfg(test)]
fn over_same_home(home: &Path) -> Terminals {
    let terminals = Terminals::over(Some(PathBuf::from("/bin/sh")), session_host::hosted(home));
    let adopted = terminals.supervisor().adopt().unwrap();
    terminals.restore(&adopted.terminals);
    terminals
}

fn tab(root: &Path, pane: &str) -> ShellTab {
    ShellTab {
        root: root.display().to_string(),
        path: "packages/web".into(),
        pane: pane.into(),
    }
}

#[test]
fn hai_desk_mở_cùng_một_tab_thì_desk_sau_thấy_cả_hai_shell() {
    let home = TempDir::new().unwrap();
    let root = home.path().canonicalize().unwrap();
    let open = |desk: &Terminals| {
        desk.open(
            root.clone(),
            Some(tab(&root, "terminal-a")),
            24,
            80,
            Channel::new(|_| Ok(())),
        )
        .unwrap()
    };
    let (first, second) = (over_same_home(&root), over_same_home(&root));
    let shells = [open(&first), open(&second)];
    first.leave().unwrap();
    second.leave().unwrap();

    let next = over_same_home(&root);
    let running = next.running(&root);
    let panes: Vec<_> = running.iter().map(|shell| shell.pane.clone()).collect();
    assert_eq!(running.len(), 2, "{panes:?}");
    assert!(panes.contains(&"terminal-a".to_owned()), "{panes:?}");
    assert!(running.iter().all(|shell| shell.path == "packages/web"));
    assert!(next.running(Path::new("/elsewhere")).is_empty());
    let mut reached = panes
        .iter()
        .map(|pane| {
            let page = Channel::new(|_| Ok(()));
            next.open(root.clone(), Some(tab(&root, pane)), 24, 80, page)
                .unwrap()
        })
        .collect::<Vec<_>>();
    reached.sort_unstable();
    assert_eq!(reached, shells);

    next.leave().unwrap();
    let last = over_same_home(&root);
    let mut again: Vec<_> = last.running(&root).into_iter().map(|s| s.pane).collect();
    let mut panes = panes;
    again.sort_unstable();
    panes.sort_unstable();
    assert_eq!(again, panes);
    last.supervisor().close_all().unwrap();
    assert!(last.running(&root).is_empty());
}
