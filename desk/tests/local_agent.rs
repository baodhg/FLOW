#![cfg(target_os = "macos")]

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use flow_desk::agent_launch::AgentDefinition;
use flow_desk::agent_launch::{AgentChange, Launch, LaunchReview, Permission, Review, choices_of};
use flow_desk::agent_runtime::{AgentPlace, AgentRequest, AgentRuntime};
use flow_desk::agents::{AgentRegistry, AgentSessionInfo};
use flow_desk::language::Language;
use flow_desk::mcp_servers::McpServers;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_local::past_sessions::PastSession;
use serde_json::{Value, json};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

const PATIENT: Duration = Duration::from_secs(10);
const SERVED: &str = r#"{"object":"list","data":[{"id":"/models/Tiny-Q4.gguf"},{"id":"other"}]}"#;
const FAKE: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$0.arguments"
printf '%s' "$OPENCODE_CONFIG_CONTENT" > "$0.config"
env > "$0.environment"
[ -e "$0.script" ] && . "$0.script" > "$0.said" 2>&1
echo done > "$0.done"
"#;

struct Bench {
    home: TempDir,
    repo: PathBuf,
}

impl Bench {
    fn new(server: &str, edit: impl FnOnce(&mut Value)) -> Result<Self, Box<dyn Error>> {
        let home = TempDir::new()?;
        let root = home.path().canonicalize()?;
        let bin = root.join("repo/bin");
        fs::create_dir_all(&bin)?;
        let repo = root.join("repo");
        let program = bin.join("opencode");
        fs::write(&program, FAKE)?;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
        for arguments in [
            &["init", "-q", "-b", "main"][..],
            &["commit", "-q", "--allow-empty", "-m", "start"],
        ] {
            let status = Command::new("/usr/bin/git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(["-c", "commit.gpgsign=false"])
                .args(arguments)
                .current_dir(&repo)
                .status()?;
            assert!(status.success());
        }
        let environment = BTreeMap::from([
            ("HOME", root.clone()),
            ("XDG_CONFIG_HOME", root.join(".config")),
            ("XDG_CACHE_HOME", root.join(".cache")),
            ("XDG_DATA_HOME", root.join(".local/share")),
            ("XDG_STATE_HOME", root.join(".local/state")),
        ]);
        let mut settings = json!({
            "interface": { "model.endpoint": server },
            "agents": [{
                "name": "opencode",
                "program": program,
                "arguments": [],
                "provider": "local",
                "enabled": true,
                "environment": environment,
            }],
        });
        edit(&mut settings);
        fs::write(root.join("settings.json"), settings.to_string())?;
        Ok(Self { home, repo })
    }

    fn past(&self) -> PastSession {
        let repo = self.repo.display().to_string();
        PastSession {
            id: "ses_1".to_owned(),
            agent: "opencode".to_owned(),
            provider: "local".to_owned(),
            title: "cũ".to_owned(),
            folder: repo.clone(),
            folder_exists: true,
            worktree: Some(repo),
            branch: None,
            last_active_at: 0,
            turns: 1,
            excerpt: None,
        }
    }

    fn registry(&self) -> AgentRegistry {
        AgentRegistry::over(self.settings(), SearchPath::inherited())
    }

    fn settings(&self) -> SettingsFile {
        SettingsFile::new(self.home.path().join("settings.json"))
    }

    fn recorded(&self, part: &str) -> PathBuf {
        self.repo.join(format!("bin/opencode.{part}"))
    }

    fn read(&self, part: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.recorded(part))?)
    }

    fn start(&self) -> flow_local::error::Result<(AgentRuntime, AgentSessionInfo)> {
        let mcp = McpServers::new(
            self.settings(),
            SearchPath::inherited(),
            self.home.path().to_path_buf(),
        );
        let runtime = AgentRuntime::new(self.registry()).sharing(mcp);
        let session = runtime.create_and_start(&AgentRequest {
            agent: "opencode",
            from: &self.repo,
            place: &AgentPlace::Here,
            run_setup: false,
        })?;
        Ok((runtime, session))
    }

    fn run(&self) -> TestResult {
        let (_runtime, _) = self.start()?;
        let started = Instant::now();
        while !self.recorded("done").exists() {
            assert!(started.elapsed() < PATIENT, "the agent did not finish");
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    fn config(&self) -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_str(&self.read("config")?)?)
    }

    fn listed(&self) -> Result<Value, Box<dyn Error>> {
        let list = serde_json::to_value(self.registry().list()?)?;
        Ok(list["agents"][0].clone())
    }
}

fn model_server(status: &'static str, body: &'static str) -> Result<String, Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?.to_string();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut request = String::new();
            let mut reader = BufReader::new(&stream);
            let _ = reader.read_line(&mut request);
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|length| length > 2) {
                line.clear();
            }
            let (status, body) = if request.starts_with("GET /v1/models ") {
                (status, body)
            } else {
                ("404 Not Found", "{}")
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    Ok(address)
}

fn closed_address() -> Result<String, Box<dyn Error>> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?.to_string())
}

fn chosen(settings: &mut Value) {
    settings["agents"][0]["model"] = json!("/models/Tiny-Q4.gguf");
}

fn reviewed(bench: &Bench, change: &AgentChange) -> Result<LaunchReview, Box<dyn Error>> {
    let mut seen = None;
    bench.registry().save_launch(change, |review| {
        seen = Some(review.clone());
        true
    })?;
    seen.ok_or_else(|| "nothing was asked".into())
}

fn saving(bench: &Bench, edit: impl FnOnce(&mut Value)) -> Result<AgentChange, Box<dyn Error>> {
    let mut change = json!({
        "kind": "agent",
        "name": "opencode",
        "program": bench.repo.join("bin/opencode"),
        "arguments": [],
        "environment": [],
    });
    edit(&mut change);
    Ok(serde_json::from_value(change)?)
}

#[test]
fn cấu_hình_và_cờ_đúng_ở_từng_mức_quyền() -> TestResult {
    let address = closed_address()?;
    for (permission, arguments, allowed) in [
        (
            "ask",
            "--standalone\n",
            json!({ "edit": "ask", "bash": "ask", "webfetch": "deny" }),
        ),
        (
            "auto",
            "--standalone\n",
            json!({ "edit": "allow", "bash": "ask", "webfetch": "deny" }),
        ),
        (
            "full_access",
            "--standalone\n--auto\n",
            json!({ "webfetch": "deny" }),
        ),
    ] {
        let bench = Bench::new(&address, |settings| {
            chosen(settings);
            settings["agent_permission"] = json!(permission);
        })?;
        bench.run()?;
        assert_eq!(bench.read("arguments")?, arguments, "{permission}");
        assert_eq!(
            bench.config()?,
            json!({
                "autoupdate": false,
                "share": "disabled",
                "permission": allowed,
                "provider": { "flowlocal": {
                    "npm": "@ai-sdk/openai-compatible",
                    "name": "Local",
                    "options": { "baseURL": format!("http://{address}/v1") },
                    "models": { "/models/Tiny-Q4.gguf": { "name": "Tiny-Q4", "tool_call": true } },
                } },
                "model": "flowlocal//models/Tiny-Q4.gguf",
            }),
            "{permission}"
        );
        let environment = bench.read("environment")?;
        for name in [
            "OPENCODE_DISABLE_MODELS_FETCH",
            "OPENCODE_DISABLE_AUTOUPDATE",
            "OPENCODE_DISABLE_CLAUDE_CODE",
            "OPENCODE_DISABLE_FREE_MODELS",
            "OPENCODE_DISABLE_PROJECT_CONFIG",
            "OPENCODE_CONFIG_PROJECT_DISABLE",
        ] {
            let line = format!("{name}=1");
            assert!(environment.lines().any(|set| set == line), "{name}");
        }
        assert_eq!(
            bench.listed()?["is_unrestricted"],
            permission == "full_access"
        );
    }
    Ok(())
}

#[test]
fn địa_chỉ_không_phải_loopback_thì_không_chạy_và_báo_nguyên_nhân() -> TestResult {
    for (address, reason) in [
        ("192.0.2.1:8080", "192.0.2.1:8080 is not a loopback address"),
        ("example.com:80", "is not an ip:port address"),
    ] {
        let bench = Bench::new(address, chosen)?;
        let error = bench.start().err().ok_or("the agent was started")?;
        assert!(error.to_string().contains(reason), "{error}");
        assert!(!bench.recorded("arguments").exists());
        let listed = bench.registry().refresh_model_catalog("opencode")?;
        let shown = listed.agents[0].model_catalog_error.clone();
        assert!(shown.ok_or("no reason")?.contains(reason));
    }
    Ok(())
}

#[test]
fn biến_cấu_hình_của_người_dùng_bị_thay_và_được_nêu_tên() -> TestResult {
    let bench = Bench::new(&closed_address()?, |settings| {
        chosen(settings);
        let environment = &mut settings["agents"][0]["environment"];
        environment["OPENCODE_CONFIG_CONTENT"] = json!(r#"{"share":"auto","mine":"hunter2"}"#);
        environment["OPENCODE_CONFIG_PROJECT_DISABLE"] = json!("0");
        environment["OPENCODE_DISABLE_AUTOUPDATE"] = json!("1");
    })?;
    let replaced = ["OPENCODE_CONFIG_CONTENT", "OPENCODE_CONFIG_PROJECT_DISABLE"];
    assert_eq!(bench.listed()?["replaced_environment"], json!(replaced));
    let error = bench
        .start()
        .err()
        .ok_or("personal config was replaced")?
        .to_string();
    assert!(error.contains("OPENCODE_CONFIG_CONTENT") && !error.contains("hunter2"));
    assert!(!bench.recorded("environment").exists());

    let change = saving(&bench, |change| {
        change["environment"] = json!([{ "name": "OPENCODE_CONFIG_CONTENT", "value": null }]);
    })?;
    let text = reviewed(&bench, &change)?.text(Language::Vietnamese);
    assert!(
        text.contains("Desk thay biến: OPENCODE_CONFIG_CONTENT"),
        "{text}"
    );
    assert!(!text.contains("hunter2"), "{text}");
    Ok(())
}

#[test]
fn server_ngoài_sandbox_bị_loại_khỏi_tham_số_và_được_nêu_tên() -> TestResult {
    let bench = Bench::new(&closed_address()?, chosen)?;
    let change = saving(&bench, |change| {
        change["model"] = json!("/models/Tiny-Q4.gguf");
        change["environment"] = json!([
            { "name": "HOME", "value": null },
            { "name": "XDG_CONFIG_HOME", "value": null },
            { "name": "XDG_CACHE_HOME", "value": null },
            { "name": "XDG_DATA_HOME", "value": null },
            { "name": "XDG_STATE_HOME", "value": null },
        ]);
        change["arguments"] = json!([
            "--server",
            "http://127.0.0.1:1",
            "--server=http://127.0.0.1:2",
            "--no-standalone",
            "--standalone=false",
            "--standalone",
            "--print-logs",
            "--",
            "--server"
        ]);
    })?;
    let dropped = [
        "--server http://127.0.0.1:1",
        "--server=http://127.0.0.1:2",
        "--no-standalone",
        "--standalone=false",
    ];
    let text = reviewed(&bench, &change)?.text(Language::Vietnamese);
    assert!(
        dropped.iter().all(|words| text.contains(words)) && text.contains("Bỏ qua tham số"),
        "{text}"
    );
    let listed = bench.listed()?;
    assert_eq!(listed["dropped_arguments"], json!(dropped));
    assert_eq!(listed["desk_sandbox"], "--standalone");
    bench.run()?;
    assert_eq!(
        bench.read("arguments")?,
        "--standalone\n--print-logs\n--\n--server\n"
    );
    Ok(())
}

#[test]
fn cờ_tự_duyệt_gõ_tay_bị_báo_toàn_quyền() -> TestResult {
    for flag in ["--auto", "--yolo", "--dangerously-skip-permissions"] {
        let bench = Bench::new(&closed_address()?, |_| {})?;
        let change = saving(&bench, |change| change["arguments"] = json!([flag]))?;
        let review = reviewed(&bench, &change)?;
        assert!(review.is_unrestricted(), "{flag}");
        let listed = bench.listed()?;
        assert_eq!(listed["is_unrestricted"], true, "{flag}");
        assert_eq!(listed["set_by_arguments"], json!(["permission"]), "{flag}");
    }
    Ok(())
}

#[test]
fn đổi_quyền_chung_nêu_cả_agent_chỉ_đổi_cấu_hình() -> TestResult {
    let bench = Bench::new(&closed_address()?, |_| {})?;
    let change = AgentChange::AllAgents {
        permission: Permission::Auto,
    };
    let text = reviewed(&bench, &change)?.text(Language::Vietnamese);
    assert!(text.contains("opencode --standalone"), "{text}");
    assert!(text.contains(r#""edit":"allow""#), "{text}");
    assert!(
        text.contains("Không đọc từ repo: opencode.json, opencode.jsonc, .opencode"),
        "{text}"
    );
    assert_eq!(
        bench.listed()?["ignored_project_files"],
        json!(["opencode.json", "opencode.jsonc", ".opencode"])
    );
    Ok(())
}

#[test]
fn danh_sách_model_lấy_từ_máy_chủ_tại_máy() -> TestResult {
    let address = model_server("200 OK", SERVED)?;
    let bench = Bench::new(&address, |_| {})?;
    let listed = bench.registry().refresh_model_catalog("opencode")?;
    let agent = &listed.agents[0];
    assert_eq!(
        agent.choices.as_ref().ok_or("no choices")?.models,
        ["/models/Tiny-Q4.gguf", "other"]
    );
    assert_eq!(
        agent.model_catalog_source,
        format!("model server {address}")
    );
    assert_eq!(agent.model_catalog_error, None);
    let caps = &serde_json::to_value(agent)?["capabilities"];
    assert_eq!(caps["discovery"], "model_server");
    assert_eq!(caps["discovery_recovery"], "manual_backoff");
    assert_eq!(caps["speeds"], json!(["inherit"]));
    assert_eq!(caps["efforts"], json!([]));
    let change = saving(&bench, |change| {
        change["model"] = json!("/models/Tiny-Q4.gguf");
    })?;
    assert!(reviewed(&bench, &change).is_ok());
    for refused in ["", "a#b", "a\nb"] {
        let change = saving(&bench, |change| change["model"] = json!(refused))?;
        assert!(reviewed(&bench, &change).is_err(), "{refused:?}");
    }
    Ok(())
}

#[test]
fn không_lấy_được_danh_sách_model_thì_báo_lỗi_có_nguyên_nhân() -> TestResult {
    let gone = closed_address()?;
    for (address, reason) in [
        (
            gone.clone(),
            format!("cannot reach the model server at {gone}"),
        ),
        (
            model_server("200 OK", r#"{"data":[]}"#)?,
            "the model server lists no models".to_owned(),
        ),
        (
            model_server("200 OK", "not json")?,
            "cannot decode the JSON response from v1/models".to_owned(),
        ),
        (
            model_server(
                "503 Service Unavailable",
                r#"{"error":{"type":"unavailable_error","message":"Loading model"}}"#,
            )?,
            "Loading model".to_owned(),
        ),
    ] {
        let bench = Bench::new(&address, |_| {})?;
        let listed = bench.registry().refresh_model_catalog("opencode")?;
        let agent = &listed.agents[0];
        let error = agent.model_catalog_error.clone().ok_or("no reason")?;
        assert!(error.contains(&reason), "{error}");
        assert_eq!(agent.model_catalog_refreshed_at_ms, None);
        let refused = bench.start().err().ok_or("the agent was started")?;
        assert!(
            format!("{refused}: {}", refused.causes().join(": ")).contains(&reason),
            "{refused}"
        );
        assert!(!bench.recorded("arguments").exists());
    }
    Ok(())
}

#[test]
fn chưa_chọn_model_thì_dùng_model_đầu_tiên_của_máy_chủ() -> TestResult {
    let bench = Bench::new(&model_server("200 OK", SERVED)?, |_| {})?;
    bench.run()?;
    assert_eq!(bench.config()?["model"], "flowlocal//models/Tiny-Q4.gguf");
    Ok(())
}

#[test]
fn luật_agents_md_vẫn_được_nạp_khi_bỏ_cấu_hình_của_repo() -> TestResult {
    let bench = Bench::new(&closed_address()?, chosen)?;
    let rules = bench.repo.join("AGENTS.md");
    fs::write(&rules, "rule")?;
    bench.run()?;
    assert_eq!(bench.config()?["instructions"], json!([rules]));
    Ok(())
}

#[test]
fn server_mcp_đi_trong_cùng_cấu_hình_và_giữ_nguyên_văn() -> TestResult {
    let bench = Bench::new(&closed_address()?, |settings| {
        chosen(settings);
        let connection = |url: &str| json!({ "kind": "url", "url": url });
        settings["mcp_servers"] = json!([
            { "name": "db", "repos": {}, "includes_new_repos": true,
              "environment": { "PASS": "{env:HOME}" },
              "connection": { "kind": "command", "program": "npx", "arguments": ["{file:/etc/hosts}", "a \"b\""] } },
            { "name": "web", "repos": {}, "includes_new_repos": true,
              "headers": { "X-Key": "hunter3" }, "connection": connection("http://127.0.0.1:1/mcp") },
            { "name": "stream", "repos": {}, "includes_new_repos": true,
              "connection": { "kind": "url", "url": "http://127.0.0.1:1/sse", "transport": "sse" } },
        ]);
    })?;
    bench.run()?;
    let raw = bench.read("config")?;
    assert!(!raw.contains("{env:") && !raw.contains("{file:"), "{raw}");
    assert_eq!(
        bench.config()?["mcp"],
        json!({
            "db": { "type": "local", "command": ["npx", "{file:/etc/hosts}", "a \"b\""], "environment": { "PASS": "{env:HOME}" } },
            "web": { "type": "remote", "url": "http://127.0.0.1:1/mcp", "headers": { "X-Key": "hunter3" } },
        })
    );
    assert!(!bench.read("arguments")?.contains("hunter3"));
    Ok(())
}

#[test]
fn opencode_chỉ_ra_được_loopback_và_chỉ_ghi_được_dữ_liệu_cùng_trạng_thái() -> TestResult {
    let open = TcpListener::bind("127.0.0.1:0")?;
    let port = open.local_addr()?.port();
    let bench = Bench::new(&closed_address()?, |settings| {
        chosen(settings);
        settings["agents"][0]["provider"] = json!("Example");
    })?;
    let connect = |address: &str, port: u16| {
        format!("/bin/bash -c 'exec 3<>/dev/tcp/{address}/{port}' && echo connected {address}\n")
    };
    let mut script = connect("127.0.0.1", port) + &connect("192.0.2.1", 9);
    let folders = [
        (".local/share/opencode", true),
        (".local/state/opencode", true),
        (".cache/opencode", false),
        (".cache/opencode/bin", false),
        (".config/opencode", false),
        (".claude", false),
        (".codex", false),
    ];
    for (folder, _) in folders {
        script.push_str(&format!("echo x > ~/{folder}/file\n"));
    }
    fs::write(bench.recorded("script"), script)?;
    bench.run()?;
    let said = bench.read("said")?;
    assert!(said.contains("connected 127.0.0.1"), "{said}");
    assert!(!said.contains("connected 192.0.2.1"), "{said}");
    assert!(
        said.contains("192.0.2.1/9: Operation not permitted"),
        "{said}"
    );
    for (folder, writable) in folders {
        let folder = bench.home.path().join(folder);
        assert_eq!(folder.join("file").exists(), writable, "{said}");
        let is_own = folder.to_string_lossy().contains("opencode");
        assert_eq!(folder.is_dir(), is_own, "{}", folder.display());
    }
    Ok(())
}

#[test]
fn cấu_hình_cá_nhân_có_thể_đổi_quyền_thì_không_chạy_và_không_sửa_tệp() -> TestResult {
    for (name, rule) in [
        ("opencode.json", "allow"),
        ("opencode.jsonc", "deny"),
        ("config.json", "deny"),
        ("agents/build.md", "allow"),
        ("plugins/custom.ts", "deny"),
    ] {
        let bench = Bench::new(&closed_address()?, |settings| {
            chosen(settings);
            let env = &mut settings["agents"][0]["environment"];
            env["XDG_CONFIG_HOME"] = json!(Path::new(env["HOME"].as_str().unwrap()).join("custom"));
        })?;
        let file = bench.home.path().join("custom/opencode").join(name);
        fs::create_dir_all(file.parent().unwrap())?;
        let content =
            json!({"agent":{"build":{"permission":{"edit":rule}}},"secret":"private-value"})
                .to_string();
        fs::write(&file, &content)?;
        let error = bench
            .start()
            .err()
            .ok_or("agent started despite personal config")?
            .to_string();
        assert!(
            error.contains("permissions") && !error.contains("private-value"),
            "{error}"
        );
        assert_eq!(fs::read_to_string(file)?, content);
        assert!(!bench.recorded("done").exists());
    }
    Ok(())
}

#[test]
fn biến_cấu_hình_ngoài_không_được_đổi_quyền_và_không_lộ_giá_trị() -> TestResult {
    for name in [
        "OPENCODE_CONFIG",
        "OPENCODE_CONFIG_DIR",
        "OPENCODE_CLI_CONFIG_CONTENT",
        "OPENCODE_TEST_HOME",
    ] {
        let bench = Bench::new(&closed_address()?, |settings| {
            chosen(settings);
            settings["agents"][0]["environment"][name] = json!("private-value");
        })?;
        let error = bench
            .start()
            .err()
            .ok_or("agent started despite config override")?
            .to_string();
        assert!(
            error.contains(name) && !error.contains("private-value"),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn tiếp_tục_phiên_cũng_bị_chặn_khi_có_liên_kết_cấu_hình_hỏng() -> TestResult {
    let bench = Bench::new(&closed_address()?, chosen)?;
    let folder = bench.home.path().join(".config/opencode");
    fs::create_dir_all(&folder)?;
    std::os::unix::fs::symlink("missing", folder.join("opencode.jsonc"))?;
    let error = AgentRuntime::new(bench.registry())
        .resume(&bench.past())
        .err()
        .ok_or("resumed despite broken config link")?
        .to_string();
    assert!(
        error.contains("opencode.jsonc") && error.contains("permissions"),
        "{error}"
    );
    assert!(!bench.recorded("done").exists());
    Ok(())
}

#[test]
fn không_thay_quyền_cấm_trong_biến_cá_nhân_bằng_quyền_cho_phép() -> TestResult {
    for content in [
        r#"{"permission":{"edit":"deny"}}"#,
        r#"{"agent":{"build":{"permission":{"bash":"deny"}}}}"#,
        "private-invalid",
    ] {
        let bench = Bench::new(&closed_address()?, |settings| {
            chosen(settings);
            settings["agent_permission"] = json!("auto");
            settings["agents"][0]["environment"]["OPENCODE_CONFIG_CONTENT"] = json!(content);
        })?;
        let error = bench
            .start()
            .err()
            .ok_or("personal permissions were replaced")?
            .to_string();
        assert!(
            error.contains("OPENCODE_CONFIG_CONTENT") && !error.contains(content),
            "{error}"
        );
        assert!(!bench.recorded("done").exists());
    }
    Ok(())
}

#[test]
fn opencode_có_sẵn_trong_danh_sách_và_tiếp_tục_phiên_bằng_cờ_session() -> TestResult {
    let home = TempDir::new()?;
    let settings = SettingsFile::new(home.path().join("settings.json"));
    let list = AgentRegistry::over(settings, SearchPath::inherited()).list()?;
    let listed = list
        .agents
        .iter()
        .find(|agent| agent.name == "opencode")
        .ok_or("opencode is missing")?;
    assert_eq!(listed.provider, "local");
    assert!(!listed.enabled);
    assert_eq!(listed.default_program.as_deref(), Some("opencode"));

    let agent = AgentDefinition::new("work", Path::new("/opt/bin/opencode"), "local");
    let launch = Launch::resuming(&agent, Permission::Ask, "ses_1")?;
    assert_eq!(launch.arguments, ["--session", "ses_1", "--standalone"]);
    let choices = choices_of(&agent).ok_or("no choices")?;
    assert!(choices.models.is_empty() && choices.efforts.is_empty());
    Ok(())
}

#[test]
fn đổi_địa_chỉ_máy_chủ_loại_danh_mục_cũ_ngay_khi_liệt_kê() -> TestResult {
    let address = model_server("200 OK", SERVED)?;
    let bench = Bench::new(&address, |_| {})?;
    let registry = bench.registry();
    let listed = registry.refresh_model_catalog("opencode")?;
    assert!(listed.agents[0].model_catalog_refreshed_at_ms.is_some());
    registry
        .settings_file()
        .set_interface("model.endpoint", json!("127.0.0.1:1"))?;
    let agent = registry.list()?.agents.remove(0);
    assert!(agent.choices.unwrap().models.is_empty());
    assert!(agent.model_catalog_refreshed_at_ms.is_none());
    Ok(())
}

#[test]
fn tải_danh_mục_và_mở_phiên_dùng_chung_thời_gian_chờ() -> TestResult {
    let bench = Bench::new(&closed_address()?, |_| {})?;
    let registry = bench.registry();
    let runtime = AgentRuntime::new(registry.clone());
    let listed = registry.refresh_model_catalog("opencode")?;
    assert!(
        listed.agents[0]
            .model_catalog_error
            .as_deref()
            .unwrap_or_default()
            .contains("cannot reach")
    );
    let refused = runtime
        .create_and_start(&AgentRequest {
            agent: "opencode",
            from: &bench.repo,
            place: &AgentPlace::Here,
            run_setup: false,
        })
        .err()
        .ok_or("the agent was started")?;
    assert!(
        refused.to_string().contains("model discovery paused"),
        "{refused}"
    );
    assert!(!bench.recorded("arguments").exists());
    Ok(())
}

#[test]
fn mất_máy_chủ_model_không_tạo_phiên_và_thử_lại_được_sau_khi_kết_nối_lại() -> TestResult {
    let bench = Bench::new(&closed_address()?, |_| {})?;
    let runtime = AgentRuntime::new(bench.registry());
    let request = AgentRequest {
        agent: "opencode",
        from: &bench.repo,
        place: &AgentPlace::Here,
        run_setup: false,
    };
    let error = runtime.create_and_start(&request).unwrap_err();
    assert_eq!(error.code, flow_local::error::ErrorCode::ModelUnreachable);
    assert!(runtime.supervisor.list().is_empty());
    assert!(!runtime.supervisor.has_running());
    assert!(!bench.recorded("arguments").exists());
    let settings = bench.settings();
    let mut saved: Value = serde_json::from_slice(&fs::read(settings.path())?)?;
    saved["interface"]["model.endpoint"] = json!(model_server("200 OK", SERVED)?);
    fs::write(settings.path(), saved.to_string())?;
    let session = runtime.create_and_start(&request)?;
    let deadline = Instant::now() + PATIENT;
    while !bench.recorded("done").exists() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(runtime.supervisor.list().len(), 1);
    assert_eq!(bench.config()?["model"], "flowlocal//models/Tiny-Q4.gguf");
    runtime.supervisor.stop(session.id)?;
    runtime.supervisor.forget(session.id)?;
    Ok(())
}

#[test]
fn không_xếp_lại_cùng_phiên_khi_máy_chủ_chưa_trả_lời_rồi_ngắt_kết_nối() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let retry_address = closed_address()?;
    let bench = Bench::new(&listener.local_addr()?.to_string(), |_| {})?;
    let runtime = AgentRuntime::new(bench.registry());
    let past = bench.past();
    thread::scope(|scope| {
        let first = scope.spawn(|| runtime.resume(&past));
        let deadline = Instant::now() + PATIENT;
        let connection = loop {
            if let Ok((connection, _)) = listener.accept() {
                break connection;
            }
            assert!(Instant::now() < deadline && !first.is_finished());
            thread::sleep(Duration::from_millis(10));
        };
        drop(listener);
        let (sent, received) = std::sync::mpsc::channel();
        let resume = || runtime.resume(&past);
        scope.spawn(move || sent.send(resume()).unwrap());
        let duplicate = received.recv_timeout(Duration::from_secs(2));
        drop(connection);
        assert!(first.join().unwrap().is_err());
        let error = duplicate
            .expect("duplicate waited for the first attempt")
            .unwrap_err();
        assert!(error.to_string().contains("already running"), "{error}");
    });
    assert!(runtime.supervisor.list().is_empty());
    let paused = runtime.resume(&past).unwrap_err();
    assert_eq!(paused.code, flow_local::error::ErrorCode::ModelFailed);
    assert!(
        paused.to_string().contains("model discovery paused"),
        "{paused}"
    );
    bench
        .settings()
        .set_interface("model.endpoint", json!(retry_address))?;
    let retry = runtime.resume(&past).unwrap_err();
    assert_eq!(retry.code, flow_local::error::ErrorCode::ModelUnreachable);
    Ok(())
}
