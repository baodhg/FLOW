use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use flow_desk::agent_runtime::{AgentPlace, AgentRequest, AgentRuntime};
use flow_desk::agents::AgentRegistry;
use flow_desk::language::Language;
use flow_desk::mcp_check::{McpCheck, McpState, check, check_within, curl_arguments};
use flow_desk::mcp_connection::{McpConnection, Transport};
use flow_desk::mcp_paste::ServerDraft;
use flow_desk::mcp_servers::{McpChange, McpList, McpScene, McpServers};
use flow_desk::probe::ProbeLimits;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_local::past_sessions::PastSession;
use serde_json::{Value, json};
use tempfile::TempDir;

const FAKE_SERVER: &str = r#"#!/bin/sh
read -r line
case "$line" in
  *'"method":"initialize"'*) echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{},"serverInfo":{"name":"fake","version":"1"}}}' ;;
esac
"#;

struct Bench {
    home: TempDir,
    mcp: McpServers,
}

#[cfg(test)]
impl Bench {
    fn new(settings: &Value) -> Self {
        let home = TempDir::new().unwrap();
        fs::write(home.path().join("settings.json"), settings.to_string()).unwrap();
        let file = SettingsFile::new(home.path().join("settings.json"));
        let mcp = McpServers::new(file, SearchPath::inherited(), home.path().to_path_buf());
        Self { home, mcp }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.home.path().join(path)
    }

    fn write(&self, path: &str, text: &str) -> PathBuf {
        let file = self.at(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        file
    }

    fn program(&self, path: &str, text: &str) -> String {
        let file = self.write(path, text);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        file.to_str().unwrap().to_owned()
    }

    fn repo(&self, name: &str) -> String {
        let folder = self.at(name);
        fs::create_dir_all(&folder).unwrap();
        git(&folder, &["init", "-q", "-b", "main"]);
        git(&folder, &["commit", "-q", "--allow-empty", "-m", "start"]);
        folder.canonicalize().unwrap().to_str().unwrap().to_owned()
    }

    fn scene(&self, folder: Option<&str>) -> McpScene {
        let file = SettingsFile::new(self.at("settings.json"));
        let registry = AgentRegistry::over(file, SearchPath::inherited());
        McpScene::new(
            registry.settings().unwrap().definitions(),
            folder.map(Path::new),
        )
        .unwrap()
    }

    fn list(&self, folder: Option<&str>) -> McpList {
        self.mcp.list(&self.scene(folder)).unwrap()
    }

    fn saved(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.at("settings.json")).unwrap()).unwrap()
    }

    fn backups(&self, folder: &str) -> Vec<PathBuf> {
        let entries = fs::read_dir(self.at(folder)).unwrap();
        let mut found: Vec<PathBuf> = entries.map(|entry| entry.unwrap().path()).collect();
        found.retain(|path| path.to_str().unwrap().ends_with(".bak"));
        found
    }
}

#[cfg(test)]
fn git(folder: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(arguments)
        .current_dir(folder)
        .status()
        .unwrap();
    assert!(status.success());
}

#[cfg(test)]
fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(test)]
fn server(program: &str, arguments: &[&str], environment: &[(&str, &str)]) -> ServerDraft {
    ServerDraft {
        name: "fake".to_owned(),
        connection: McpConnection::Command {
            program: program.to_owned(),
            arguments: arguments.iter().map(|word| (*word).to_owned()).collect(),
        },
        environment: pairs(environment),
        headers: BTreeMap::new(),
    }
}

#[cfg(test)]
fn pairs(values: &[(&str, &str)]) -> BTreeMap<String, String> {
    values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

#[cfg(test)]
fn checked(server: &ServerDraft) -> McpCheck {
    check(server, &SearchPath::inherited())
}

#[test]
fn thêm_server_thì_bật_cho_mọi_agent_và_repo_đang_mở_còn_repo_thêm_sau_tắt() {
    let bench = Bench::new(&json!({ "agents": [], "theme": "dark" }));
    let program = bench.program("bin/fake", FAKE_SERVER);
    let repo = bench.repo("code/one");
    let folder = bench.at("code");
    let folder = folder.to_str().unwrap();
    let text = json!({ "mcpServers": { "fake": {
        "command": program, "args": ["--api-key", "hunter2"], "env": { "PASS": "hunter3" }
    } } })
    .to_string();
    let mut asked = String::new();
    bench
        .mcp
        .add(
            &text,
            &["fake".to_owned()],
            &bench.scene(Some(folder)),
            |review| {
                asked = review.text(Language::Vietnamese);
                true
            },
        )
        .unwrap();
    assert!(
        asked.contains("--api-key •••") && asked.contains("PASS"),
        "{asked}"
    );

    let two = bench.repo("code/two");
    let list = bench.list(Some(folder));
    let added = &list.servers[0];
    assert_eq!(added.agents, ["claude", "codex", "opencode"]);
    assert_eq!(added.repos, std::slice::from_ref(&repo));
    assert_eq!(list.repos, [repo, two]);
    assert!(!added.includes_new_repos);
    assert_eq!(added.last_check.as_ref().unwrap().state, McpState::Ready);
    let shown = serde_json::to_string(&list).unwrap() + &asked;
    assert!(!shown.contains("hunter"), "{shown}");
    assert_eq!(bench.saved()["theme"], "dark");
    assert_eq!(mode(&bench.at("settings.json")), 0o600);
}

#[test]
fn không_xác_nhận_hoặc_đã_có_thì_không_ghi_và_không_chạy() {
    let bench = Bench::new(&json!({}));
    let program = bench.program("bin/fake", "#!/bin/sh\ntouch \"$(dirname \"$0\")/ran\"\n");
    let scene = bench.scene(None);
    let refused = bench
        .mcp
        .add(&program, &["fake".to_owned()], &scene, |_| false)
        .unwrap_err();
    assert!(refused.to_string().contains("not confirmed"));
    let unknown = bench
        .mcp
        .add(&program, &["other".to_owned()], &scene, |_| true)
        .unwrap_err();
    assert!(unknown.to_string().contains("other"));
    assert_eq!(bench.saved(), json!({}));
    assert!(!bench.at("bin/ran").exists());
}

#[test]
fn mục_hỏng_trong_cài_đặt_được_nêu_tên_và_giữ_nguyên_khi_ghi() {
    let bench = Bench::new(&json!({ "mcp_servers": [
        { "name": "old", "connection": { "kind": "gone" }, "secret": "hunter2" },
        { "name": "ok", "connection": { "kind": "command", "program": "x" }, "later": 1 },
    ] }));
    let list = bench.list(None);
    assert_eq!(list.broken[0].name.as_deref(), Some("old"));
    assert!(!list.broken[0].reason.contains("hunter2"));
    let change = McpChange::Agent {
        agent: "codex".to_owned(),
        enabled: false,
    };
    bench.mcp.change("ok", &change, &bench.scene(None)).unwrap();
    assert_eq!(bench.list(None).servers[0].agents, ["claude", "opencode"]);
    let saved = bench.saved();
    assert_eq!(saved["mcp_servers"][0]["secret"], "hunter2");
    assert_eq!(saved["mcp_servers"][1]["later"], 1);
    bench.mcp.remove("ok").unwrap();
    assert!(bench.mcp.remove("ok").is_err());
    assert_eq!(bench.saved()["mcp_servers"].as_array().unwrap().len(), 1);
}

#[test]
fn bật_repo_thêm_sau_không_đổi_repo_đang_hiện() {
    let bench = Bench::new(&json!({ "mcp_servers": [
        { "name": "a", "connection": { "kind": "command", "program": "x" } },
    ] }));
    let first = bench.repo("code/one");
    let folder = bench.at("code");
    let folder = folder.to_str().unwrap();
    let change = McpChange::NewRepos { enabled: true };
    bench
        .mcp
        .change("a", &change, &bench.scene(Some(folder)))
        .unwrap();
    let second = bench.repo("code/two");
    let list = bench.list(Some(folder));
    assert_eq!(list.repos, [first, second.clone()]);
    assert_eq!(list.servers[0].repos, [second]);
}

#[test]
fn server_lệnh_trả_lời_initialize_thì_chạy_được() {
    let bench = Bench::new(&json!({}));
    let program = bench.program("fake", FAKE_SERVER);
    let found = checked(&server(&program, &[], &[]));
    assert_eq!((found.state, found.reason), (McpState::Ready, None));
}

#[test]
fn thiếu_lệnh_thì_nêu_tên_lệnh_không_tìm_thấy() {
    let found = checked(&server("flow-no-such-program", &[], &[]));
    assert_eq!(found.state, McpState::CommandMissing);
    assert_eq!(
        found.reason.unwrap(),
        "flow-no-such-program: not found in PATH"
    );
}

#[test]
fn server_dừng_sớm_thì_nêu_lỗi_của_nó_và_che_giá_trị_bí_mật() {
    let bench = Bench::new(&json!({}));
    let program = bench.program(
        "fake",
        "#!/bin/sh\necho \"bad value $PASS $2\" >&2\nexit 3\n",
    );
    let found = checked(&server(
        &program,
        &["--token", "hunter22"],
        &[("PASS", "hunter33")],
    ));
    let reason = found.reason.unwrap();
    assert_eq!(found.state, McpState::Failed);
    assert!(reason.contains("exit status: 3"), "{reason}");
    assert!(reason.contains("bad value ••• •••"), "{reason}");
}

#[test]
fn server_treo_thì_dừng_đúng_hạn_cùng_tiến_trình_con() {
    let bench = Bench::new(&json!({}));
    let program = bench.program(
        "fake",
        "#!/bin/sh\ntrap '' TERM\nsleep 60 &\necho $! > \"$1\"\nwait\nsleep 60\n",
    );
    let child = bench.at("child");
    let limits = ProbeLimits {
        time: Duration::from_millis(700),
        bytes: 1024,
        grace: Duration::from_millis(100),
    };
    let started = Instant::now();
    let found = check_within(
        &server(&program, &[child.to_str().unwrap()], &[]),
        &SearchPath::inherited(),
        limits,
    );
    assert_eq!(found.state, McpState::Failed);
    assert!(found.reason.unwrap().contains("timed out"));
    assert!(started.elapsed() < Duration::from_secs(5));
    let child = fs::read_to_string(child).unwrap();
    wait_for("the child process survived", || {
        let alive = Command::new("/bin/kill")
            .args(["-0", child.trim()])
            .output();
        !alive.unwrap().status.success()
    });
}

#[cfg(test)]
fn web(answer: &'static str) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/mcp?key=hunter2", listener.local_addr().unwrap());
    let served = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut request = String::new();
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
            request.push_str(&line);
            if line == "\r\n" {
                break;
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        request.push_str(&String::from_utf8(body).unwrap());
        let _ = reader.get_mut().write_all(answer.as_bytes());
        request
    });
    (address, served)
}

#[cfg(test)]
fn at_url(url: &str, transport: Transport) -> ServerDraft {
    ServerDraft {
        name: "web".to_owned(),
        connection: McpConnection::Url {
            url: url.to_owned(),
            transport,
        },
        environment: BTreeMap::new(),
        headers: pairs(&[("X-Team", "a\\\"b")]),
    }
}

#[test]
fn server_url_cho_ra_đúng_trạng_thái_theo_câu_trả_lời() {
    let ready = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\n\"result\":{\"protocolVersion\":\"2025-06-18\"}}";
    let stream = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\nevent: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"2025-06-18\"}}\n\n";
    let page = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n<html></html>";
    let moved = "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nConnection: close\r\n\r\n";
    let locked = "HTTP/1.1 401 Unauthorized\r\nConnection: close\r\n\r\n";
    let broken = "HTTP/1.1 500 Oops\r\nConnection: close\r\n\r\n";
    let (http, sse) = (Transport::Http, Transport::Sse);
    let (ok, away) = (McpState::Ready, McpState::Unreachable);
    for (answer, transport, state, reason) in [
        (ready, http, ok, None),
        (stream, http, ok, None),
        (stream, sse, ok, None),
        (page, http, away, Some("not from an MCP server")),
        (page, sse, away, Some("not from an MCP server")),
        (moved, http, away, Some("does not follow")),
        (locked, http, McpState::NeedsSignIn, Some("HTTP 401")),
        (broken, http, away, Some("HTTP 500")),
    ] {
        let (address, served) = web(answer);
        let found = checked(&at_url(&address, transport));
        assert_eq!(found.state, state, "{answer}: {:?}", found.reason);
        match reason {
            Some(reason) => assert!(found.reason.unwrap().contains(reason)),
            None => assert_eq!(found.reason, None),
        }
        let request = served.join().unwrap();
        let method = if transport == sse { "GET" } else { "POST" };
        let start = format!("{method} /mcp?key=hunter2 ");
        assert!(request.starts_with(&start), "{request}");
        assert!(request.contains("X-Team: a\\\"b"), "{request}");
        assert_eq!(
            request.contains("\"method\":\"initialize\""),
            transport == http
        );
    }
}

#[test]
fn url_không_kết_nối_được_thì_nêu_lý_do_và_lệnh_curl_không_mang_bí_mật() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let url = format!("http://{address}/mcp?key=hunter2");
    let found = checked(&at_url(&url, Transport::Http));
    assert_eq!(found.state, McpState::Unreachable);
    let reason = found.reason.unwrap();
    assert!(
        reason.contains("connect") && !reason.contains("hunter2"),
        "{reason}"
    );
    let arguments = curl_arguments();
    assert!(
        !arguments
            .iter()
            .any(|word| ["-L", "--location"].contains(&word.as_str()))
    );
    for pair in [
        ["--proto", "=https,http"],
        ["--noproxy", "*"],
        ["--max-time", "10"],
    ] {
        assert!(arguments.windows(2).any(|words| words == pair), "{pair:?}");
    }
}

const FAKE_AGENT: &str = r#"#!/bin/sh
out="$(dirname "$0")/$(basename "$0")"
for word in "$@"; do
  printf '%s\n' "$word"
  case "$word" in --mcp-config=*) cat "${word#--mcp-config=}" > "$out.config" ;; esac
done > "$out.arguments"
printf '%s\n%s\n' "$FLOW_MCP_SECRET_1" "$FLOW_MCP_SECRET_2" > "$out.variables"
touch "$out.done"
while [ ! -e "$out.quit" ]; do sleep 0.05; done
"#;

#[cfg(test)]
fn wait_for(what: &str, mut is_done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !is_done() {
        assert!(Instant::now() < deadline, "{what}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
fn launched(bench: &Bench, repo: &str, agent: &str) -> (AgentRuntime, u64) {
    let _ = fs::remove_file(bench.at(&format!("bin/{agent}.done")));
    let file = SettingsFile::new(bench.at("settings.json"));
    let registry = AgentRegistry::over(file, SearchPath::inherited());
    let runtime = AgentRuntime::new(registry).sharing(bench.mcp.clone());
    let session = runtime
        .create_and_start(&AgentRequest {
            agent,
            from: Path::new(repo),
            place: &AgentPlace::Here,
            run_setup: false,
        })
        .unwrap();
    wait_for("the agent did not start", || {
        bench.at(&format!("bin/{agent}.done")).exists()
    });
    (runtime, session.id)
}

#[cfg(test)]
fn sharing_bench() -> (Bench, String, String) {
    let bench = Bench::new(&json!({}));
    let one = bench.repo("code/one");
    let two = bench.repo("code/two");
    let on = json!({ one.clone(): true });
    let agents: Vec<Value> = ["claude", "codex"]
        .map(|name| {
            let state = ["CLAUDE_CONFIG_DIR", "CODEX_HOME"].map(|key| (key, bench.at("bin")));
            json!({
                "name": name,
                "program": bench.program(&format!("bin/{name}"), FAKE_AGENT),
                "environment": BTreeMap::from(state),
                "arguments": ["--typed"],
                "provider": "x",
                "enabled": true,
            })
        })
        .to_vec();
    let settings = json!({ "agents": agents, "mcp_servers": [
        { "name": "db", "repos": on, "environment": { "PASS": "hunter2" },
          "connection": { "kind": "command", "program": "npx", "arguments": ["a \"b\""] } },
        { "name": "web", "repos": on, "headers": { "X-Key": "hunter3" },
          "connection": { "kind": "url", "url": "https://a.example/mcp" } },
        { "name": "stream", "repos": on,
          "connection": { "kind": "url", "url": "https://a.example/sse", "transport": "sse" } },
        { "name": "off", "repos": on, "disabled_agents": ["claude", "codex"],
          "connection": { "kind": "command", "program": "off" } },
        { "name": "elsewhere", "repos": { two.clone(): true },
          "connection": { "kind": "command", "program": "elsewhere" } },
    ] });
    fs::write(bench.at("settings.json"), settings.to_string()).unwrap();
    (bench, one, two)
}

#[cfg(test)]
fn config_file(bench: &Bench) -> PathBuf {
    let arguments = fs::read_to_string(bench.at("bin/claude.arguments")).unwrap();
    let (first, rest) = arguments.split_once('\n').unwrap();
    assert_eq!(rest, "--permission-mode\nmanual\n--typed\n");
    first.strip_prefix("--mcp-config=").unwrap().into()
}

#[test]
fn claude_nhận_server_của_repo_qua_tệp_tạm_0600_và_tệp_mất_khi_phiên_kết_thúc() {
    let (bench, one, _) = sharing_bench();
    let (runtime, id) = launched(&bench, &one, "claude");
    let file = config_file(&bench);
    assert_eq!(mode(&file), 0o600);
    assert_eq!(mode(file.parent().unwrap()), 0o700);
    let config = fs::read_to_string(bench.at("bin/claude.config")).unwrap();
    let config: Value = serde_json::from_str(&config).unwrap();
    assert_eq!(
        config,
        json!({ "mcpServers": {
            "db": { "type": "stdio", "command": "npx", "args": ["a \"b\""], "env": { "PASS": "hunter2" } },
            "web": { "type": "http", "url": "https://a.example/mcp", "headers": { "X-Key": "hunter3" } },
            "stream": { "type": "sse", "url": "https://a.example/sse", "headers": {} },
        } })
    );
    runtime.supervisor.stop(id).unwrap();
    assert!(!file.exists());

    let (runtime, _) = launched(&bench, &one, "claude");
    let file = config_file(&bench);
    assert!(file.exists());
    bench.write("bin/claude.quit", "");
    wait_for("the file stayed after the agent ended", || {
        runtime.supervisor.list();
        !file.exists()
    });
}

#[test]
fn tiếp_tục_phiên_cũ_cũng_nhận_server_của_repo() {
    let (bench, one, _) = sharing_bench();
    let registry = AgentRegistry::over(
        SettingsFile::new(bench.at("settings.json")),
        SearchPath::inherited(),
    );
    let runtime = AgentRuntime::new(registry).sharing(bench.mcp.clone());
    for (agent, resuming) in [("claude", "--resume"), ("codex", "resume")] {
        runtime
            .resume(&PastSession {
                id: format!("{agent}-0b1c"),
                agent: agent.to_owned(),
                provider: "x".to_owned(),
                title: "cũ".to_owned(),
                folder: one.clone(),
                folder_exists: true,
                worktree: Some(one.clone()),
                branch: None,
                last_active_at: 0,
                turns: 1,
                excerpt: None,
            })
            .unwrap();
        wait_for("the agent did not start", || {
            bench.at(&format!("bin/{agent}.done")).exists()
        });
        let arguments = fs::read_to_string(bench.at(&format!("bin/{agent}.arguments"))).unwrap();
        let shared = arguments.find("mcp").unwrap();
        let resumed = arguments
            .find(&format!("\n{resuming}\n{agent}-0b1c\n"))
            .unwrap();
        assert!(shared < resumed, "{arguments}");
    }
}

#[test]
fn codex_nhận_server_qua_cờ_c_và_bí_mật_chỉ_nằm_trong_môi_trường() {
    let (bench, one, two) = sharing_bench();
    let (runtime, id) = launched(&bench, &one, "codex");
    let arguments = fs::read_to_string(bench.at("bin/codex.arguments")).unwrap();
    let words: Vec<&str> = arguments.lines().collect();
    assert_eq!(words.len(), 11, "{arguments}");
    assert_eq!((words[0], words[2], words[10]), ("-c", "-c", "--typed"));
    assert_eq!(words[4..6], ["--sandbox", "read-only"]);
    assert!(!arguments.contains("hunter"));
    let entry = |word: &str| -> toml_edit::DocumentMut { word.parse().unwrap() };
    let db = entry(words[1]);
    let db = &db["mcp_servers"]["db"];
    assert_eq!(db["command"].as_str(), Some("/bin/sh"));
    assert_eq!(db["env_vars"][0].as_str(), Some("FLOW_MCP_SECRET_1"));
    let web = entry(words[3]);
    let web = &web["mcp_servers"]["web"];
    assert_eq!(web["url"].as_str(), Some("https://a.example/mcp"));
    assert_eq!(
        web["env_http_headers"]["X-Key"].as_str(),
        Some("FLOW_MCP_SECRET_2")
    );
    assert_eq!(
        fs::read_to_string(bench.at("bin/codex.variables")).unwrap(),
        "hunter2\nhunter3\n"
    );
    runtime.supervisor.stop(id).unwrap();

    let program = bench.program(
        "bin/npx",
        "#!/bin/sh\necho \"$1|$PASS|$FLOW_MCP_SECRET_1\"\n",
    );
    let words = db["args"].as_array().unwrap();
    let mut words: Vec<&str> = words.iter().filter_map(|word| word.as_str()).collect();
    words[2] = &program;
    let ran = Command::new("/bin/sh")
        .args(&words)
        .env("FLOW_MCP_SECRET_1", "a $b \"c\"")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(ran.stdout).unwrap(),
        "a \"b\"|a $b \"c\"|\n"
    );

    let (runtime, id) = launched(&bench, &two, "codex");
    let arguments = fs::read_to_string(bench.at("bin/codex.arguments")).unwrap();
    assert!(arguments.contains("mcp_servers.elsewhere=") && !arguments.contains(".db="));
    runtime.supervisor.stop(id).unwrap();
}

#[test]
fn codex_đã_có_server_cùng_tên_thì_flow_dùng_tên_khác() {
    let (bench, one, _) = sharing_bench();
    bench.write(
        ".codex/config.toml",
        "[mcp_servers.db]\nurl = \"https://b.example/mcp\"\n\n[mcp_servers.web]\nenabled = false\n",
    );
    let (runtime, id) = launched(&bench, &one, "codex");
    let arguments = fs::read_to_string(bench.at("bin/codex.arguments")).unwrap();
    assert!(arguments.contains("mcp_servers.db-2="), "{arguments}");
    assert!(arguments.contains("mcp_servers.web-2="), "{arguments}");
    runtime.supervisor.stop(id).unwrap();
}

#[test]
fn agent_không_nhận_được_server_thì_nêu_lý_do_ở_từng_server() {
    let (bench, _, _) = sharing_bench();
    let list = bench.list(None);
    let stream = list.servers.iter().find(|server| server.name == "stream");
    let stream = stream.unwrap();
    assert_eq!(stream.agents, ["claude"]);
    assert_eq!(
        serde_json::to_value(&stream.blocked_agents).unwrap(),
        json!([
            { "agent": "codex", "reason": "event_stream" },
            { "agent": "opencode", "reason": "event_stream" },
            { "agent": "agy", "reason": "no_server_flag" },
        ])
    );
}

#[test]
fn phiên_và_danh_sách_mcp_nêu_họ_của_agent() {
    let (bench, one, _) = sharing_bench();
    let list = serde_json::to_value(bench.list(None)).unwrap();
    assert_eq!(
        list["agents"],
        json!([
            { "name": "claude", "provider": "x", "family": "claude" },
            { "name": "codex", "provider": "x", "family": "codex" },
            { "name": "opencode", "provider": "local", "family": "opencode" },
            { "name": "agy", "provider": "Google", "family": "agy" },
        ])
    );
    for agent in ["claude", "codex"] {
        let (runtime, id) = launched(&bench, &one, agent);
        let session = runtime.supervisor.session(id).unwrap();
        let session = serde_json::to_value(session).unwrap();
        assert_eq!(session["family"], json!(agent));
        runtime.supervisor.stop(id).unwrap();
    }
}

#[test]
fn tệp_tạm_của_desk_đã_chết_bị_dọn_khi_mở_lại() {
    let bench = Bench::new(&json!({}));
    let mut dead = Command::new("/usr/bin/true").spawn().unwrap();
    dead.wait().unwrap();
    let left = |owner: u32| bench.write(&format!("mcp-sessions/session-{owner}-900.json"), "{}");
    let (stale, live) = (left(dead.id()), left(std::process::id()));
    let adopted = bench.write(
        &format!("mcp-sessions/session-{}-901.json", dead.id()),
        "{}",
    );
    let other = bench.write("mcp-sessions/notes.json", "{}");
    let similar = ["notes.json", "900.json.bak", "900-extra.json", "901"].map(|suffix| {
        bench.write(
            &format!("mcp-sessions/session-{}-{suffix}", dead.id()),
            "keep",
        )
    });
    McpServers::new(
        SettingsFile::new(bench.at("settings.json")),
        SearchPath::inherited(),
        bench.home.path().to_path_buf(),
    )
    .remove_stale_files(std::slice::from_ref(&adopted));
    assert!(!stale.exists() && adopted.exists());
    assert!(live.exists() && other.exists());
    for path in similar {
        assert_eq!(fs::read_to_string(path).unwrap(), "keep");
    }
}

const CLAUDE_FILE: &str = r#"{
  "zebra": 12345678901234567890123,
  "mcpServers": {
    "first": { "command": "x" },
    "fake": { "type": "stdio", "command": "PROGRAM", "env": { "PASS": "hunter2" } },
    "last": { "url": "https://last.example/mcp" }
  },
  "projects": { "/p": { "mcpServers": { "local": { "command": "y" } } } },
  "alpha": 1.50
}
"#;

const CODEX_FILE: &str = r#"# mine
model = "gpt"   # keep

# about fake
[mcp_servers.fake]
command = "PROGRAM" # trailing
args = [
]

[mcp_servers.fake.env]
PASS = "hunter2"

# about other
[mcp_servers.other]
url = "https://other.example/mcp"
startup_timeout_sec = 5

[mcp_servers.old]
enabled = true

[projects."/p"]
trust_level = "trusted"
"#;

#[test]
fn liệt_kê_server_trong_agent_gộp_mục_giống_nhau_và_nêu_mục_hỏng() {
    let bench = Bench::new(&json!({ "mcp_servers": [
        { "name": "mine", "connection": { "kind": "url", "url": "https://last.example/mcp" } },
    ] }));
    bench.write(".claude.json", CLAUDE_FILE);
    bench.write(".codex/config.toml", CODEX_FILE);
    let list = bench.list(None);
    let own: Vec<(&str, usize, bool)> = list
        .agent_own
        .iter()
        .map(|own| (own.name.as_str(), own.declared_in.len(), own.is_shared))
        .collect();
    assert_eq!(
        own,
        [
            ("fake", 2, false),
            ("first", 1, false),
            ("last", 1, true),
            ("other", 1, false)
        ]
    );
    assert_eq!(list.agent_own[3].ignored, ["startup_timeout_sec"]);
    assert_eq!(list.agent_own_unread[0].name.as_deref(), Some("old"));
    assert_eq!(list.agent_own_unread[0].path, "~/.codex/config.toml");
    assert_eq!(list.agent_own_in_projects, 1);
    assert!(!serde_json::to_string(&list).unwrap().contains("hunter2"));

    bench.write(".codex/config.toml", "a = 1\nb = hunter2\n");
    bench.write(".claude.json", "{\n x");
    let list = bench.list(None);
    let details: Vec<&str> = list
        .agent_own_unread
        .iter()
        .map(|unread| unread.detail.as_deref().unwrap())
        .collect();
    assert!(details[0].starts_with("line 2"), "{details:?}");
    assert_eq!(details[1], "line 2");
}

#[test]
fn chuyển_về_flow_chỉ_gỡ_đúng_mục_và_giữ_nguyên_từng_ký_tự_còn_lại() {
    let bench = Bench::new(&json!({}));
    let program = bench.program("fake", FAKE_SERVER);
    let claude = CLAUDE_FILE.replace("PROGRAM", &program);
    let codex = CODEX_FILE.replace("PROGRAM", &program);
    let claude_file = bench.write(".claude.json", &claude);
    let codex_file = bench.write(".codex/config.toml", &codex);
    fs::set_permissions(&claude_file, fs::Permissions::from_mode(0o644)).unwrap();

    let moved = bench
        .mcp
        .move_from_agent("fake", "codex", &bench.scene(None))
        .unwrap();
    assert_eq!(moved.name, "fake");
    assert_eq!(moved.backups.len(), 2);
    let added = &moved.list.servers[0];
    assert_eq!(added.environment, ["PASS"]);
    assert_eq!(added.last_check.as_ref().unwrap().state, McpState::Ready);
    assert!(!moved.list.agent_own.iter().any(|own| own.name == "fake"));

    let entry = format!(
        ",\n    \"fake\": {{ \"type\": \"stdio\", \"command\": \"{program}\", \"env\": {{ \"PASS\": \"hunter2\" }} }}"
    );
    assert_eq!(
        fs::read_to_string(&claude_file).unwrap(),
        claude.replace(&entry, "")
    );
    assert_eq!(mode(&claude_file), 0o644);
    let section = format!(
        "[mcp_servers.fake]\ncommand = \"{program}\" # trailing\nargs = [\n]\n\n[mcp_servers.fake.env]\nPASS = \"hunter2\"\n"
    );
    assert_eq!(
        fs::read_to_string(&codex_file).unwrap(),
        codex.replace(&section, "\n")
    );
    for (folder, before) in [("", &claude), (".codex", &codex)] {
        let backups = bench.backups(folder);
        assert_eq!(backups.len(), 1);
        assert_eq!(mode(&backups[0]), 0o600);
        assert_eq!(&fs::read_to_string(&backups[0]).unwrap(), before);
    }
}

#[test]
fn chuyển_mục_đầu_cuối_hoặc_duy_nhất_đều_còn_json_và_toml_hợp_lệ() {
    let one = r#"{"mcpServers":{"a":{"command":"flow-none-a"}},"b":[1]}"#;
    let two = r#"{"mcpServers": { "a" : {"command":"flow-none-a"} , "z":{"command":"q"}}}"#;
    let last = r#"{"mcpServers":{"0":{"command":"q"},"a":{"command":"flow-none-a"}}}"#;
    let (claude, codex) = (".claude.json", ".codex/config.toml");
    for (path, before, after) in [
        (claude, one, r#"{"mcpServers":{},"b":[1]}"#),
        (claude, two, r#"{"mcpServers": { "z":{"command":"q"}}}"#),
        (claude, last, r#"{"mcpServers":{"0":{"command":"q"}}}"#),
        (
            codex,
            "x = 1\n[mcp_servers]\na = { command = \"flow-none-a\" }\nz.command = \"q\"\n",
            "x = 1\n[mcp_servers]\nz.command = \"q\"\n",
        ),
        (
            codex,
            "x = 1\n[mcp_servers]\na.command = \"flow-none-a\"\na.args = [\"\"\"\n[b]\n\"\"\"]\n",
            "x = 1\n[mcp_servers]\n",
        ),
        (codex, "[mcp_servers.a]\ncommand = \"flow-none-a\"", ""),
    ] {
        let bench = Bench::new(&json!({}));
        let file = bench.write(path, before);
        let agent = if path == claude { "claude" } else { "codex" };
        let moved = bench
            .mcp
            .move_from_agent("a", agent, &bench.scene(None))
            .unwrap();
        assert_eq!(fs::read_to_string(file).unwrap(), after);
        let state = moved.list.servers[0].last_check.as_ref().unwrap().state;
        assert_eq!(state, McpState::CommandMissing);
    }
}

#[test]
fn mục_có_phần_flow_không_giữ_được_hoặc_dạng_lạ_thì_không_đụng_tệp() {
    for (text, reason) in [
        (
            "[mcp_servers.a]\ncommand = \"flow-none\"\ncwd = \"/x\"\n",
            "cwd",
        ),
        (
            "mcp_servers = { a = { command = \"flow-none\" }, b = { command = \"q\" } }\n",
            "cannot remove safely",
        ),
    ] {
        let bench = Bench::new(&json!({}));
        let file = bench.write(".codex/config.toml", text);
        let error = bench
            .mcp
            .move_from_agent("a", "codex", &bench.scene(None))
            .unwrap_err();
        assert!(error.to_string().contains(reason), "{error}");
        assert_eq!(fs::read_to_string(file).unwrap(), text);
        assert!(bench.backups(".codex").is_empty());
        assert_eq!(bench.saved(), json!({}));
    }
}

#[test]
fn chuyển_mục_trùng_kết_nối_thì_không_thêm_bản_thứ_hai() {
    let bench = Bench::new(&json!({ "mcp_servers": [
        { "name": "mine", "connection": { "kind": "url", "url": "https://last.example/mcp" } },
    ] }));
    let file = bench.write(".claude.json", CLAUDE_FILE);
    let moved = bench
        .mcp
        .move_from_agent("last", "claude", &bench.scene(None))
        .unwrap();
    assert_eq!(moved.name, "mine");
    assert_eq!(moved.list.servers.len(), 1);
    assert!(!fs::read_to_string(file).unwrap().contains("last.example"));
}

#[cfg(test)]
fn worktree_bench() -> (Bench, String, String) {
    use std::os::unix::fs::MetadataExt;
    let (bench, root, _) = sharing_bench();
    let info = fs::metadata(&root).unwrap();
    let file = bench.write(
        &format!(".flow-local-mcp/{}-{}.json", info.dev(), info.ino()),
        &json!({"root": root, "level": "standard", "desk_worktrees": true}).to_string(),
    );
    fs::set_permissions(file.parent().unwrap(), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o600)).unwrap();
    let path = bench.at("trees/agent a");
    git(
        Path::new(&root),
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "agent-a",
            path.to_str().unwrap(),
        ],
    );
    let mut settings = bench.saved();
    settings["worktree_directory"] = json!(bench.at("trees").canonicalize().unwrap());
    settings["mcp_servers"][0]["name"] = json!("flow");
    fs::write(bench.at("settings.json"), settings.to_string()).unwrap();
    (
        bench,
        root,
        path.canonicalize().unwrap().to_str().unwrap().to_owned(),
    )
}

#[cfg(test)]
fn assert_flow_delivery(bench: &Bench, agent: &str, expected: &[&str]) {
    let executable = std::env::current_exe().unwrap();
    if agent == "claude" {
        let bytes = fs::read(bench.at("bin/claude.config")).unwrap();
        let config: Value = serde_json::from_slice(&bytes).unwrap();
        let entries = &config["mcpServers"];
        assert_eq!(entries["flow"]["command"], "npx");
        assert_eq!(entries["flow-2"]["command"], json!(executable));
        assert_eq!(entries["flow-2"]["args"], json!(expected));
    } else {
        let words = fs::read_to_string(bench.at("bin/codex.arguments")).unwrap();
        assert!(words.contains("mcp_servers.flow="));
        let record = words
            .lines()
            .find(|word| word.starts_with("mcp_servers.flow-2="))
            .unwrap();
        let config: toml_edit::DocumentMut = record.parse().unwrap();
        let entry = &config["mcp_servers"]["flow-2"];
        assert_eq!(entry["command"].as_str(), executable.to_str());
        let args = entry["args"].as_array().unwrap();
        assert_eq!(
            args.iter()
                .map(|arg| arg.as_str().unwrap())
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn flow_mcp_đi_theo_worktree_khi_mở_và_tiếp_tục_cả_hai_agent() {
    let (bench, root, tree) = worktree_bench();
    check_start_and_resume(&bench, &tree, &["--flow-mcp", &root, &tree]);
}

#[cfg(test)]
fn check_start_and_resume(bench: &Bench, tree: &str, expected: &[&str]) {
    let original = bench.saved();
    for agent in ["claude", "codex"] {
        let (runtime, id) = launched(bench, tree, agent);
        assert_flow_delivery(bench, agent, expected);
        runtime.supervisor.stop(id).unwrap();
        let done = bench.at(&format!("bin/{agent}.done"));
        fs::remove_file(&done).unwrap();
        let sub = Path::new(&tree).join("src");
        fs::create_dir_all(&sub).unwrap();
        let session = runtime
            .resume(&PastSession {
                id: format!("{agent}-0b1c"),
                agent: agent.to_owned(),
                provider: "x".to_owned(),
                title: "test".to_owned(),
                folder: sub.to_str().unwrap().to_owned(),
                folder_exists: true,
                worktree: Some(tree.to_owned()),
                branch: None,
                last_active_at: 0,
                turns: 1,
                excerpt: None,
            })
            .unwrap();
        wait_for("agent did not resume", || done.exists());
        assert_flow_delivery(bench, agent, expected);
        runtime.supervisor.stop(session.id).unwrap();
    }
    assert_eq!(bench.saved(), original);
}

#[test]
fn ngoài_phạm_vi_vẫn_mở_và_tiếp_tục_hai_agent_cùng_server_đã_dán() {
    let (bench, _, tree) = worktree_bench();
    let allowed = bench.at("allowed");
    fs::create_dir_all(&allowed).unwrap();
    let link = allowed.join("link");
    std::os::unix::fs::symlink(&tree, &link).unwrap();
    let mut settings = bench.saved();
    settings["worktree_directory"] = json!(allowed.canonicalize().unwrap());
    fs::write(bench.at("settings.json"), settings.to_string()).unwrap();
    for from in [tree.as_str(), link.to_str().unwrap()] {
        check_start_and_resume(&bench, from, &["--flow-mcp-denied", "outside"]);
    }
    settings
        .as_object_mut()
        .unwrap()
        .remove("worktree_directory");
    fs::write(bench.at("settings.json"), settings.to_string()).unwrap();
    check_start_and_resume(&bench, &tree, &["--flow-mcp-denied", "unset"]);
}

#[test]
fn từ_chối_mọi_công_cụ_kèm_lý_do_không_trả_mã() {
    use std::process::Stdio;
    for (reason, expected) in [
        ("outside", "outside"),
        ("unset", "choose"),
        ("invalid", "resolve"),
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_flow-desk"))
            .args(["--flow-mcp-denied", reason])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}});
        let ready = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
        writeln!(input, "{init}\n{ready}").unwrap();
        for (i, name) in ["flow_status", "flow_search", "flow_context"]
            .iter()
            .enumerate()
        {
            let req = json!({"jsonrpc":"2.0","id":i+2,"method":"tools/call","params":{"name":name,"arguments":{}}});
            writeln!(input, "{req}").unwrap();
        }
        drop(input);
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let lines = String::from_utf8(out.stdout).unwrap();
        assert_eq!(lines.lines().count(), 4);
        for line in lines.lines().skip(1) {
            let reply: Value = serde_json::from_str(line).unwrap();
            let result = &reply["result"];
            assert_eq!(result["isError"], true);
            let payload = &result["structuredContent"];
            assert!(payload.get("data").is_none());
            assert!(
                payload["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains(expected)
            );
            assert_eq!(
                serde_json::from_str::<Value>(result["content"][0]["text"].as_str().unwrap())
                    .unwrap(),
                *payload
            );
        }
    }
}

#[test]
fn flow_mcp_có_sẵn_khi_không_có_server_dán_và_nhận_đúng_worktree_mới() {
    let (bench, root, _) = worktree_bench();
    let mut settings = bench.saved();
    settings["mcp_servers"] = json!([]);
    fs::write(bench.at("settings.json"), settings.to_string()).unwrap();
    let listing = serde_json::to_value(bench.list(Some(&root))).unwrap();
    assert_eq!(listing["flow_mcp"]["worktree_repos"], json!([root]));
    assert_eq!(listing["servers"], json!([]));
    let (runtime, id) = launched(&bench, &root, "codex");
    let flags = fs::read_to_string(bench.at("bin/codex.arguments")).unwrap();
    let entry = flags
        .lines()
        .nth(1)
        .unwrap()
        .parse::<toml_edit::DocumentMut>()
        .unwrap();
    let args = &entry["mcp_servers"]["flow"]["args"];
    assert_eq!(args[1].as_str(), Some(root.as_str()));
    assert_eq!(args[2].as_str(), Some(root.as_str()));
    runtime.supervisor.stop(id).unwrap();
    let next = runtime
        .create_and_start(&AgentRequest {
            agent: "claude",
            from: Path::new(&root),
            place: &AgentPlace::NewWorktree {
                name: "other".to_owned(),
                base: "main".to_owned(),
            },
            run_setup: false,
        })
        .unwrap();
    wait_for("Claude did not start", || {
        bench.at("bin/claude.done").exists()
    });
    let config: Value =
        serde_json::from_slice(&fs::read(bench.at("bin/claude.config")).unwrap()).unwrap();
    let tree = bench.at("trees/other").canonicalize().unwrap();
    assert_eq!(
        config["mcpServers"]["flow"]["args"],
        json!(["--flow-mcp", root, tree])
    );
    runtime.supervisor.stop(next.id).unwrap();
    assert_eq!(bench.saved(), settings);
}

#[test]
fn flow_dựng_sẵn_giữ_nguyên_tên_đã_đổi_của_server_trùng_tên_với_codex() {
    let (bench, _, tree) = worktree_bench();
    bench.write(
        ".codex/config.toml",
        "[mcp_servers.flow]\ncommand = 'private'\n",
    );
    let (runtime, id) = launched(&bench, &tree, "codex");
    let flags = fs::read_to_string(bench.at("bin/codex.arguments")).unwrap();
    let mut entries = flags
        .lines()
        .filter(|word| word.starts_with("mcp_servers.flow-"));
    let shared = entries.next().unwrap();
    assert!(shared.starts_with("mcp_servers.flow-2=") && shared.contains("npx"));
    let builtin = entries.next().unwrap();
    assert!(builtin.starts_with("mcp_servers.flow-3=") && builtin.contains("--flow-mcp"));
    runtime.supervisor.stop(id).unwrap();
}

#[test]
fn quyền_flow_mcp_theo_từng_repo_không_lộ_khoá_và_cập_nhật_khi_đọc_lại() {
    use std::os::unix::fs::MetadataExt;
    let bench = Bench::new(&json!({}));
    let root = bench.repo("projects/a");
    let other = bench.repo("projects/b");
    let folder = bench.at("projects");
    let read = || serde_json::to_value(bench.list(folder.to_str()).flow_mcp).unwrap();
    let verify = |level: &str, worktrees: &str, problem: Option<&str>| {
        let enabled = if worktrees == "enabled" {
            vec![&root]
        } else {
            vec![]
        };
        let mut access = json!({"root":root,"level":level,"worktrees":worktrees});
        if let Some(problem) = problem {
            access["problem"] = json!(problem);
        }
        assert_eq!(
            read(),
            json!({
                "access": [
                    access,
                    {"root":other,"level":"none","worktrees":"inactive"}
                ],
                "worktree_repos":enabled
            })
        );
    };
    verify("none", "inactive", None);
    let info = fs::metadata(&root).unwrap();
    let file = bench.write(
        &format!(".flow-local-mcp/{}-{}.json", info.dev(), info.ino()),
        "{",
    );
    fs::set_permissions(file.parent().unwrap(), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    verify(
        "unreadable",
        "unknown",
        Some("the MCP permission file is not valid JSON"),
    );
    let key = format!("floc_{}", "a".repeat(32));
    let local = json!({"root":root,"level":"local","local_key":key});
    fs::write(&file, local.to_string()).unwrap();
    verify("local", "inactive", None);
    for level in ["standard", "extended"] {
        let mut grant = json!({"root":root,"level":level});
        fs::write(&file, grant.to_string()).unwrap();
        verify(level, "confirm", None);
        grant["desk_worktrees"] = json!(true);
        fs::write(&file, grant.to_string()).unwrap();
        verify(level, "enabled", None);
    }
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    verify("unreadable", "unknown", Some("invalid MCP permission file"));
    fs::remove_file(&file).unwrap();
    verify("none", "inactive", None);
}

#[test]
fn chỉ_trả_đường_dẫn_harness_hợp_lệ_để_giữ_lại_khi_cấp_quyền() {
    use std::os::unix::fs::MetadataExt;
    let bench = Bench::new(&json!({}));
    let root = bench.repo("project");
    let program = bench.write("bin/flow harness", "").canonicalize().unwrap();
    let info = fs::metadata(&root).unwrap();
    let file = bench.write(
        &format!(".flow-local-mcp/{}-{}.json", info.dev(), info.ino()),
        &json!({"root":root, "level":"extended", "harness":program}).to_string(),
    );
    fs::set_permissions(file.parent().unwrap(), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let read = || serde_json::to_value(bench.list(Some(&root)).flow_mcp).unwrap();
    assert_eq!(
        read()["access"][0],
        json!({"root":root,"level":"extended","worktrees":"confirm","harness":program})
    );
    fs::remove_file(program).unwrap();
    assert_eq!(
        read()["access"][0],
        json!({"root":root,"level":"unreadable","worktrees":"unknown","problem":"the saved Harness program cannot be used"})
    );
}
