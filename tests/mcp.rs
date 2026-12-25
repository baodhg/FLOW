use std::fs;
use std::process::{Command, Stdio};

use tempfile::TempDir;

fn executable(home: &TempDir) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_flow-local"));
    command.env("HOME", home.path());
    command
}

#[test]
fn từ_chối_cấp_quyền_từ_ống_dẫn_và_không_tạo_tệp() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let output = executable(&home)
        .args(["mcp-access", "standard", "--repo"])
        .arg(repo.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("interactive terminal"));
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
}

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout};

fn grant(home: &TempDir, repo: &TempDir, level: &str, harness: Option<&Path>) -> PathBuf {
    let root = repo.path().canonicalize().unwrap();
    let info = root.metadata().unwrap();
    let directory = home.path().join(".flow-local-mcp");
    fs::create_dir_all(&directory).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    let file = directory.join(format!("{}-{}.json", info.dev(), info.ino()));
    fs::write(
        &file,
        json!({"root":root,"level":level,"harness":harness}).to_string(),
    )
    .unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    file
}

struct Client {
    child: Child,
    reader: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    fn start(home: &TempDir, repo: &TempDir) -> Self {
        let mut child = executable(home)
            .args(["mcp", "-vv", "--repo"])
            .arg(repo.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        let mut client = Self {
            child,
            reader,
            id: 0,
        };
        let init=client.request("initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}));
        assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        client
    }
    fn send(&mut self, value: Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{value}").unwrap();
    }
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params}));
        let mut line = String::new();
        assert!(
            self.reader.read_line(&mut line).unwrap() > 0,
            "missing MCP response"
        );
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], self.id);
        reply
    }
    fn call(&mut self, name: &str, args: Value) -> Value {
        let reply = self.request("tools/call", json!({"name":name,"arguments":args}));
        let result = &reply["result"];
        assert_eq!(
            serde_json::from_str::<Value>(result["content"][0]["text"].as_str().unwrap()).unwrap(),
            result["structuredContent"]
        );
        result["structuredContent"].clone()
    }
    fn close(mut self) {
        drop(self.child.stdin.take());
        let output = self.child.wait_with_output().unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert!(self.reader.fill_buf().unwrap().is_empty());
    }
}
#[test]
fn bắt_tay_liệt_kê_và_thu_hồi_quyền_trong_cùng_tiến_trình() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let file = grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    let list = client.request("tools/list", json!({}));
    assert!(
        list["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "flow_status")
    );
    let status = client.call("flow_status", json!({}));
    assert_eq!(status["data"]["flow_status"]["ready"], true);
    assert!(
        !status
            .to_string()
            .contains(&repo.path().display().to_string())
    );
    assert!(client.call("flow_status", json!({"repo":"/tmp"}))["error"].is_object());
    fs::remove_file(file).unwrap();
    assert!(client.call("flow_status", json!({}))["error"].is_object());
    client.close();
}

#[test]
fn tìm_theo_trang_và_từ_chối_đổi_repo_hoặc_đọc_trang_sau_thu_hồi() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let file = grant(&home, &repo, "standard", None);
    for name in ["a.rs", "b.rs"] {
        fs::write(
            repo.path().join(name),
            format!("fn needle() {{}}\nAPI_KEY={}", "x".repeat(20)),
        )
        .unwrap();
    }
    fs::create_dir_all(repo.path().join("other/.git")).unwrap();
    fs::write(repo.path().join("other/c.rs"), "needle private_other").unwrap();
    let mut client = Client::start(&home, &repo);
    let first = client.call("flow_search", json!({"query":"needle","limit":1}));
    assert_eq!(first["meta"]["page"]["total"], 2);
    assert_eq!(first["meta"]["workspace"]["skipped"]["hidden"], 1);
    assert_eq!(first["meta"]["workspace"]["redacted_lines"], 2);
    assert!(!first.to_string().contains(&"x".repeat(20)));
    let next = json!({"query":"needle","limit":1,"cursor":first["meta"]["page"]["next_cursor"]});
    let second = client.call("flow_search", next.clone());
    assert_ne!(first["data"][0]["path"], second["data"][0]["path"]);
    assert_eq!(second["meta"]["page"]["has_more"], false);
    for args in [
        json!({"query":"needle","repo":"/tmp"}),
        json!({"query":"needle","limit":0}),
        json!({"query":"needle","harness":"abc"}),
        json!({"query":"needle","level":"extended"}),
    ] {
        assert_eq!(
            client.call("flow_search", args)["error"]["code"],
            "invalid_argument"
        );
    }
    fs::write(repo.path().join("c.rs"), "needle").unwrap();
    assert_eq!(
        client.call("flow_search", next.clone())["error"]["code"],
        "cursor_stale"
    );
    fs::remove_file(file).unwrap();
    assert!(client.call("flow_search", next)["error"].is_object());
    client.close();
}

#[test]
fn tên_tệp_có_token_không_lọt_vào_kết_quả_và_cảnh_báo() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    grant(&home, &repo, "standard", None);
    let value = format!("ghp_{}", "x".repeat(20));
    fs::write(repo.path().join(format!("{value}.rs")), "needle").unwrap();
    let mut client = Client::start(&home, &repo);
    let reply = client.call("flow_search", json!({"query":"needle"}));
    assert!(!reply.to_string().contains(&value));
    assert_eq!(reply["meta"]["workspace"]["skipped"]["secret_path"], 1);
    client.close();
}

#[test]
fn client_cũ_không_nhận_quyền_local_khi_khởi_động_lại() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    assert_eq!(
        client.call("flow_status", json!({}))["data"]["flow_status"]["ready"],
        true
    );
    grant(&home, &repo, "local", None);
    assert!(client.call("flow_status", json!({}))["error"].is_object());
    client.close();
    let mut restarted = Client::start(&home, &repo);
    assert!(restarted.call("flow_status", json!({}))["error"].is_object());
    restarted.close();
}

#[test]
fn tham_số_khởi_động_mcp_sai_không_in_json_cli() {
    let home = TempDir::new().unwrap();
    let result = executable(&home).args(["mcp", "--json"]).output().unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
}

#[test]
fn lọc_bản_chữ_cùng_bản_có_cấu_trúc_và_giữ_luật_bắt_buộc() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("main.rs"), "fn needle() {}").unwrap();
    let profile = flow_local::harness::profile_path(repo.path());
    fs::create_dir(profile.parent().unwrap()).unwrap();
    fs::write(profile, "{}").unwrap();
    let program = home.path().canonicalize().unwrap().join("brief");
    let token = format!("ghp_{}", "a".repeat(20));
    let brief = json!({
        "rules":[{"id":"required","title":"project rule","severity":"critical","gist":format!("safe_rule {token}"),"file":"policy.md"}],
        "plans":[{"slug":"private_plan","next":"later","status":"active","file":"plan.md"}],
        "memory":[{"name":"private_memory","file":"personal.md"}]
    });
    fs::write(
        &program,
        format!("#!/bin/sh\nif [ \"$1\" = --version ]; then echo '1.2'; else echo '{brief}'; fi\n"),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    for level in ["standard", "extended"] {
        grant(&home, &repo, level, Some(&program));
        let mut client = Client::start(&home, &repo);
        let result = client.call("flow_context", json!({"task":"needle"}));
        let text = result["data"]["text"].as_str().unwrap();
        assert!(text.contains("safe_rule") && text.contains("fn needle"));
        assert!(!result.to_string().contains(&token));
        for marker in ["private_memory", "private_plan", "personal.md", "plan.md"] {
            assert_eq!(result.to_string().contains(marker), level == "extended");
        }
        if level == "standard" {
            assert!(result["warnings"].to_string().contains("2 restricted"));
        }
        let error = client.call("flow_context", json!({"task":"needle","budget":1}));
        assert_eq!(error["error"]["code"], "budget_too_small");
        assert!(!error.to_string().contains("safe_rule"));
        assert!(
            client.call("flow_context", json!({"task":"needle","server":"other"}))["error"]
                .is_object()
        );
        client.close();
    }
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    assert_eq!(
        client.call("flow_status", json!({}))["data"]["flow_context"]["ready"],
        false
    );
    assert!(client.call("flow_context", json!({"task":"needle"}))["error"].is_object());
    client.close();
}

#[test]
fn dữ_liệu_nhạy_cảm_trong_task_không_bị_in_lại() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    let token = format!("ghp_{}", "a".repeat(20));
    let result = client.call("flow_context", json!({"task":token}));
    assert!(!result.to_string().contains(&token));
    assert!(result["error"].is_object());
    client.close();
}

#[test]
fn lỗi_từ_nguồn_luật_không_lộ_nội_dung_kể_cả_khi_bật_log() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let profile = flow_local::harness::profile_path(repo.path());
    fs::create_dir(profile.parent().unwrap()).unwrap();
    fs::write(profile, "{}").unwrap();
    let program = home.path().canonicalize().unwrap().join("brief");
    fs::write(&program, "#!/bin/sh\necho PRIVATE_DIAGNOSTIC >&2\nexit 1\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    grant(&home, &repo, "standard", Some(&program));
    let mut client = Client::start(&home, &repo);
    let status = client.call("flow_status", json!({}));
    assert_eq!(status["data"]["flow_context"]["ready"], false);
    assert!(!status.to_string().contains("PRIVATE_DIAGNOSTIC"));
    let result = client.call("flow_context", json!({"task":"needle"}));
    assert_eq!(result["error"]["code"], "workspace_unreadable");
    assert!(!result.to_string().contains("PRIVATE_DIAGNOSTIC"));
    client.close();
}

#[test]
fn không_chuyển_khoá_của_client_tại_máy_sang_kết_quả_của_client_khác() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let token = format!("floc_{}", "a".repeat(32));
    fs::write(
        repo.path().join("client.json"),
        json!({"env":{"FLOW_MCP_LOCAL_KEY":token}}).to_string(),
    )
    .unwrap();
    fs::write(
        repo.path().join("deploy.sh"),
        format!("export FLOW_MCP_LOCAL_KEY={token}\n"),
    )
    .unwrap();
    fs::write(repo.path().join(format!("{token}.rs")), "client").unwrap();
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    for response in [
        client.call("flow_search", json!({"query":"client"})),
        client.call("flow_context", json!({"task":"client"})),
    ] {
        assert!(!response.to_string().contains(&token));
        assert_eq!(response["meta"]["workspace"]["redacted_lines"], 2);
    }
    assert!(client.call("flow_context", json!({"task":token}))["error"].is_object());
    client.close();
}
