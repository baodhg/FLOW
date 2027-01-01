#[path = "support/worktree.rs"]
mod contract;
#[path = "support/interrupted_git.rs"]
mod interrupted_git;
#[path = "support/program.rs"]
mod program;

use std::fs;
use std::process::{Command, Stdio};

use interrupted_git::git_interrupted_by;
use program::install_program;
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

use flow_local::mcp_access::Repository;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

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
    writer: Box<dyn Write>,
    reader: Box<dyn BufRead>,
    finish: Box<dyn FnOnce()>,
    id: u64,
}

impl Client {
    fn start(home: &TempDir, repo: &TempDir) -> Self {
        Self::open(home, repo.path(), None)
    }
    fn open(home: &TempDir, session: &Path, root: Option<&TempDir>) -> Self {
        if let Some(root) = root {
            let repo = Repository::desk(&root.path().canonicalize().unwrap(), session, home.path())
                .unwrap();
            let (server, client) = UnixStream::pair().unwrap();
            let worker = std::thread::spawn(move || {
                flow_local::mcp_protocol::serve(repo, BufReader::new(&server), &server).unwrap()
            });
            return Self::connect(
                client.try_clone().unwrap(),
                client.try_clone().unwrap(),
                move || {
                    client.shutdown(std::net::Shutdown::Write).unwrap();
                    worker.join().unwrap();
                },
            );
        }
        let mut child = executable(home)
            .args(["mcp", "-vv", "--repo"])
            .arg(session)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Self::connect(
            child.stdin.take().unwrap(),
            child.stdout.take().unwrap(),
            move || {
                let output = child.wait_with_output().unwrap();
                assert!(output.status.success());
                assert!(output.stderr.is_empty());
            },
        )
    }
    fn connect(
        writer: impl Write + 'static,
        reader: impl std::io::Read + 'static,
        finish: impl FnOnce() + 'static,
    ) -> Self {
        let mut client = Self {
            writer: Box::new(writer),
            reader: Box::new(BufReader::new(reader)),
            finish: Box::new(finish),
            id: 0,
        };
        let init=client.request("initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}));
        assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        client
    }
    fn send(&mut self, value: Value) {
        writeln!(self.writer, "{value}").unwrap();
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
        drop(self.writer);
        (self.finish)();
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
fn mô_tả_công_cụ_tìm_nói_rõ_tìm_theo_từ_khoá_và_khi_nào_tìm_lại() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    grant(&home, &repo, "standard", None);
    let list = Client::start(&home, &repo).request("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().unwrap();
    let search = tools.iter().find(|tool| tool["name"] == "flow_search");
    let description = search.unwrap()["description"].as_str().unwrap();
    for part in [
        "keyword",
        "English",
        "function, type or field names",
        "search again",
        "next_cursor",
    ] {
        assert!(description.contains(part), "{part}: {description}");
    }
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

fn brief_program(home: &TempDir, repo: &TempDir, token: &str) -> PathBuf {
    let profile = flow_local::harness::profile_path(repo.path());
    fs::create_dir(profile.parent().unwrap()).unwrap();
    fs::write(profile, "{}").unwrap();
    let program = home.path().canonicalize().unwrap().join("brief");
    let brief = json!({
        "rules":[{"id":"required","title":"project rule","severity":"critical","gist":format!("safe_rule {token}"),"file":"policy.md"}],
        "plans":[{"slug":"private_plan","next":"later","status":"active","file":"plan.md"}],
        "memory":[{"name":"private_memory","file":"personal.md"}]
    });
    install_program(
        &program,
        &format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo '1.2'; else echo '{brief}'; fi\n"
        ),
    );
    program
}

#[test]
fn lọc_bản_chữ_cùng_bản_có_cấu_trúc_và_giữ_luật_bắt_buộc() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("main.rs"), "fn needle() {}").unwrap();
    let token = format!("ghp_{}", "a".repeat(20));
    let program = brief_program(&home, &repo, &token);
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
    install_program(&program, "#!/bin/sh\necho PRIVATE_DIAGNOSTIC >&2\nexit 1\n");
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

fn worktree(root: &TempDir, parent: &TempDir, name: &str) -> PathBuf {
    let path = parent.path().canonicalize().unwrap().join(name);
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .current_dir(root.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success());
    };
    if !root.path().join(".git").exists() {
        git(&["init", "-q"]);
        git(&["commit", "-qm", "base", "--allow-empty"]);
    }
    git(&["worktree", "add", "-q", "--detach", path.to_str().unwrap()]);
    fs::write(path.join("a.rs"), format!("fn needle() {{ {name}() }}")).unwrap();
    fs::write(
        path.join("b.rs"),
        format!("fn needle_more() {{ {name}() }}"),
    )
    .unwrap();
    path
}

fn allow(home: &TempDir, root: &TempDir, level: &str) -> PathBuf {
    let file = grant(home, root, level, None);
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    data["desk_worktrees"] = json!(true);
    fs::write(&file, data.to_string()).unwrap();
    file
}

#[test]
fn cli_và_mcp_cùng_trả_mã_chưa_commit_và_báo_tệp_bị_bỏ() {
    let home = TempDir::new().unwrap();
    let root = TempDir::new().unwrap();
    let parent = TempDir::new().unwrap();
    let tree = worktree(&root, &parent, "alpha");
    contract::populate(root.path(), &tree).unwrap();
    allow(&home, &root, "standard");
    let mut client = Client::open(&home, &tree, Some(&root));
    let output = executable(&home)
        .args(["search", "--json", "--limit", "1", "--repo"])
        .arg(&tree)
        .arg("renew")
        .output()
        .unwrap();
    assert!(output.status.success());
    let cli: Value = serde_json::from_slice(&output.stdout).unwrap();
    let mcp = client.call("flow_search", json!({"query":"renew","limit":1}));
    assert_eq!(cli["data"], mcp["data"]);
    assert_eq!(cli["data"][0]["path"], "loan.rs");
    assert_eq!(
        cli["data"][0]["text"].as_str().unwrap().trim(),
        contract::QUOTE
    );
    for reply in [&cli, &mcp] {
        assert_eq!(reply["meta"]["page"]["total"], 1);
        assert!(
            reply["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["code"] == "files_skipped")
        );
        assert!(!reply.to_string().contains("forbidden"));
    }
    client.close();
}

#[test]
fn hai_worktree_đọc_riêng_mã_chưa_commit_và_kiểm_quyền_từng_trang() {
    let home = TempDir::new().unwrap();
    let root = TempDir::new().unwrap();
    let parent = TempDir::new().unwrap();
    let a = worktree(&root, &parent, "alpha");
    let b = worktree(&root, &parent, "beta");
    fs::write(root.path().join("root.rs"), "fn needle() { primary() }").unwrap();
    let query = json!({"query":"needle","limit":1});
    grant(&home, &root, "standard", None);
    let mut old = Client::open(&home, &a, Some(&root));
    assert!(old.call("flow_search", query.clone())["error"].is_object());
    allow(&home, &root, "extended");
    assert!(old.call("flow_search", query.clone())["error"].is_object());
    old.close();
    let mut outside = Client::open(&home, &a, None);
    assert!(outside.call("flow_search", query.clone())["error"].is_object());
    outside.close();
    let mut one = Client::open(&home, &a, Some(&root));
    let mut two = Client::open(&home, &b, Some(&root));
    let first = one.call("flow_search", query.clone());
    assert!(
        first["data"][0]["text"]
            .as_str()
            .unwrap()
            .contains("alpha()")
    );
    assert!(
        two.call("flow_search", query.clone())["data"][0]["text"]
            .as_str()
            .unwrap()
            .contains("beta()")
    );
    let page = json!({"query":"needle","limit":1,"cursor":first["meta"]["page"]["next_cursor"]});
    let file = allow(&home, &root, "standard");
    let next = one.call("flow_search", page.clone());
    assert!(
        next["data"][0]["text"]
            .as_str()
            .unwrap()
            .contains("alpha()")
    );
    assert_ne!(next["data"][0]["path"], first["data"][0]["path"]);
    fs::remove_file(file).unwrap();
    assert!(one.call("flow_search", page)["error"].is_object());
    assert!(two.call("flow_status", json!({}))["error"].is_object());
    one.close();
    two.close();
}

#[test]
fn từ_chối_local_only_và_kiểm_lại_liên_kết_khi_thay_cây() {
    let home = TempDir::new().unwrap();
    let root = TempDir::new().unwrap();
    let parent = TempDir::new().unwrap();
    let path = worktree(&root, &parent, "session");
    let file = allow(&home, &root, "local");
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let key = format!("floc_{}", "a".repeat(32));
    data["local_key"] = json!(key);
    fs::write(file, data.to_string()).unwrap();
    let mut local = executable(&home);
    local.env("FLOW_MCP_LOCAL_KEY", &key);
    let result = local
        .args(["mcp-access", "local", "--desk-worktrees", "--repo"])
        .arg(root.path())
        .output()
        .unwrap();
    assert!(!result.status.success());
    let mut client = Client::open(&home, &path, Some(&root));
    assert!(client.call("flow_status", json!({}))["error"].is_object());
    client.close();
    allow(&home, &root, "standard");
    let mut client = Client::open(&home, &path, Some(&root));
    assert!(client.call("flow_status", json!({}))["data"].is_object());
    let old = parent.path().join("old");
    fs::rename(&path, &old).unwrap();
    fs::create_dir(&path).unwrap();
    fs::copy(old.join(".git"), path.join(".git")).unwrap();
    fs::write(path.join("a.rs"), "fn needle() { replaced() }").unwrap();
    assert!(client.call("flow_search", json!({"query":"needle"}))["error"].is_object());
    client.close();
}

#[test]
fn chặn_liên_kết_một_chiều_thư_mục_giả_và_symlink() {
    let home = TempDir::new().unwrap();
    let root = TempDir::new().unwrap();
    let parent = TempDir::new().unwrap();
    let a = worktree(&root, &parent, "alpha");
    allow(&home, &root, "standard");
    let fake = parent.path().canonicalize().unwrap().join("fake");
    let denied = |session: &Path| {
        assert!(
            Repository::desk(&root.path().canonicalize().unwrap(), session, home.path()).is_err()
        );
    };
    fs::create_dir(&fake).unwrap();
    denied(&fake);
    fs::copy(a.join(".git"), fake.join(".git")).unwrap();
    denied(&fake);
    let alias = parent.path().canonicalize().unwrap().join("alias");
    std::os::unix::fs::symlink(&a, &alias).unwrap();
    denied(&alias);
    let mut client = Client::open(&home, &a, Some(&root));
    let back = root.path().join(".git/worktrees/alpha/gitdir");
    fs::write(&back, fake.join(".git").to_str().unwrap()).unwrap();
    assert!(client.call("flow_status", json!({}))["error"].is_object());
    client.close();
    denied(&a);
    fs::remove_file(&back).unwrap();
    let target = parent.path().join("outside");
    fs::write(&target, a.join(".git").to_str().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &back).unwrap();
    denied(&a);
}

#[test]
fn git_dùng_đường_dẫn_tương_đối_vẫn_phải_khớp_hai_chiều() {
    let home = TempDir::new().unwrap();
    let root = TempDir::new().unwrap();
    let parent = TempDir::new().unwrap();
    let path = worktree(&root, &parent, "relative");
    let base = root.path().canonicalize().unwrap();
    let admin = base.join(".git/worktrees/relative");
    let ancestor = base.parent().unwrap();
    assert!(path.starts_with(ancestor));
    fs::write(
        path.join(".git"),
        format!(
            "gitdir: ../../{}\n",
            admin.strip_prefix(ancestor).unwrap().display()
        ),
    )
    .unwrap();
    fs::write(
        admin.join("gitdir"),
        format!(
            "../../../../{}/.git\n",
            path.strip_prefix(ancestor).unwrap().display()
        ),
    )
    .unwrap();
    allow(&home, &root, "standard");
    let mut client = Client::open(&home, &path, Some(&root));
    assert!(client.call("flow_status", json!({}))["data"].is_object());
    fs::write(admin.join("commondir"), "../../other").unwrap();
    assert!(client.call("flow_status", json!({}))["error"].is_object());
    client.close();
}

#[test]
fn ngữ_cảnh_phiên_giảm_theo_quyền_gốc_và_không_tự_nâng_mức() {
    let home = TempDir::new().unwrap();
    let root = TempDir::new().unwrap();
    let parent = TempDir::new().unwrap();
    let path = worktree(&root, &parent, "session");
    let profile = flow_local::harness::profile_path(&path);
    fs::create_dir(profile.parent().unwrap()).unwrap();
    fs::write(profile, "{}").unwrap();
    let program = home.path().canonicalize().unwrap().join("brief");
    let brief =
        json!({"rules":[],"plans":[],"memory":[{"name":"private_memory","file":"memory.md"}]});
    install_program(
        &program,
        &format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo '1.2'; else echo '{brief}'; fi\n"
        ),
    );
    let set = |level| {
        let file = allow(&home, &root, level);
        let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        data["harness"] = json!(program);
        fs::write(file, data.to_string()).unwrap();
    };
    set("extended");
    let mut full = Client::open(&home, &path, Some(&root));
    let context = |client: &mut Client| {
        let data = client.call("flow_context", json!({"task":"needle"}));
        assert!(data["data"]["text"].as_str().unwrap().contains("session()"));
        data.to_string().contains("private_memory")
    };
    assert!(context(&mut full));
    set("standard");
    assert!(!context(&mut full));
    let mut limited = Client::open(&home, &path, Some(&root));
    set("extended");
    assert!(!context(&mut limited));
    assert!(context(&mut full));
    full.close();
    limited.close();
}

#[test]
fn quyền_thường_giữ_nguyên_định_dạng_cũ() {
    let old = json!({"root":"/repo","harness":null,"level":"standard","local_key":null});
    let grant: flow_local::mcp_access::Grant = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(serde_json::to_value(grant).unwrap(), old);
}

#[test]
fn tìm_mã_tiếng_anh_qua_mcp_không_cần_model() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    grant(&home, &repo, "standard", None);
    fs::write(repo.path().join("load.js"), "function retryFile() {}").unwrap();
    fs::write(repo.path().join("messages.ts"), "Thử lại").unwrap();
    let mut client = Client::start(&home, &repo);
    let reply = client.call("flow_search", json!({"query":"thử lại"}));
    assert_eq!(reply["data"][0]["path"], "load.js");
    assert_eq!(reply["data"][1]["path"], "messages.ts");
    client.close();
}

#[test]
fn thu_hồi_lúc_đọc_luật_thì_chặn_cả_bản_chữ_và_dữ_liệu_đang_tạo() {
    let home = TempDir::new().unwrap();
    let root = TempDir::new().unwrap();
    let parent = TempDir::new().unwrap();
    let tree = worktree(&root, &parent, "session");
    let profile = flow_local::harness::profile_path(&tree);
    fs::create_dir(profile.parent().unwrap()).unwrap();
    fs::write(profile, "{}").unwrap();
    let file = allow(&home, &root, "extended");
    let program = home.path().canonicalize().unwrap().join("brief");
    let body = r#"#!/bin/sh
if [ "$1" = --version ]; then echo 1.2; exit 0; fi
if [ -f "$0.revoke" ]; then
    IFS= read -r grant < "$0.revoke"
    mv "$grant" "$0.revoked" || exit 1
fi
echo '{"rules":[],"plans":[],"memory":[{"name":"private_memory","file":"memory.md"}]}'
"#;
    install_program(&program, body);
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    data["harness"] = json!(program);
    fs::write(&file, data.to_string()).unwrap();
    let mut client = Client::open(&home, &tree, Some(&root));
    let context = json!({"task":"needle"});
    let before = client.call("flow_context", context.clone()).to_string();
    assert!(before.contains("private_memory") && before.contains("session()"));
    fs::write(
        program.with_extension("revoke"),
        format!("{}\n", file.display()),
    )
    .unwrap();
    let blocked = client.request(
        "tools/call",
        json!({"name":"flow_context","arguments":context}),
    );
    assert!(program.with_extension("revoked").exists());
    assert!(blocked["result"]["structuredContent"]["error"].is_object());
    let raw = blocked.to_string();
    assert!(!raw.contains("private_memory") && !raw.contains("session()"));
    assert!(client.call("flow_status", json!({}))["error"].is_object());
    client.close();
}

#[test]
fn ngữ_cảnh_đếm_đoạn_vượt_giới_hạn_mà_không_lộ_đường_dẫn() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    for name in ["a.rs", "b.rs", "c.rs"] {
        fs::write(repo.path().join(name), "fn needle() {}").unwrap();
    }
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    let result = client.call("flow_context", json!({"task":"needle","limit":1}));
    assert_eq!(result["data"]["included"].as_array().unwrap().len(), 1);
    assert_eq!(result["data"]["omitted"], json!([]));
    assert!(result["warnings"].as_array().unwrap().contains(&json!({
        "code":"results_capped","message":"Ranked excerpts beyond the context limit: 2"
    })));
    let full = client.call("flow_context", json!({"task":"needle","limit":3}));
    assert_eq!(full["data"]["included"].as_array().unwrap().len(), 3);
    assert!(
        full["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["code"] != "results_capped")
    );
    client.close();
}

#[test]
fn ngữ_cảnh_nói_rõ_khi_việc_không_có_từ_nào_để_tìm() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("a.rs"), "fn needle() {}").unwrap();
    let token = format!("ghp_{}", "a".repeat(20));
    let program = brief_program(&home, &repo, &token);
    grant(&home, &repo, "extended", Some(&program));
    let mut client = Client::start(&home, &repo);
    let unsearched = client.call("flow_context", json!({"task":"???"}));
    assert!(
        unsearched["data"]["text"]
            .as_str()
            .unwrap()
            .contains("safe_rule")
    );
    let mut codes = |task: &str| -> Vec<String> {
        client.call("flow_context", json!({"task":task}))["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|warning| warning["code"].as_str().unwrap().to_owned())
            .filter(|code| code.starts_with("no_"))
            .collect()
    };
    assert_eq!(codes("???"), ["no_search_terms"]);
    assert_eq!(codes("zzzunmatched"), ["no_code_found"]);
    client.close();
}

fn git_in(folder: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn excerpt<'a>(reply: &'a Value, path: &str) -> &'a Value {
    let excerpts = reply["source"]["excerpts"].as_array().unwrap();
    let label = format!("code {path}:");
    let found = excerpts
        .iter()
        .find(|item| item["label"].as_str().unwrap().starts_with(&label));
    found.unwrap_or_else(|| panic!("{path} is missing in {excerpts:?}"))
}

#[test]
fn kết_quả_mcp_nêu_cây_nhánh_commit_và_tệp_chưa_commit() {
    let home = TempDir::new().unwrap();
    let parent = TempDir::new().unwrap();
    let repo = TempDir::new_in(parent.path()).unwrap();
    git_in(repo.path(), &["init", "-q", "-b", "work"]);
    for name in ["clean.rs", "edited.rs", "staged.rs"] {
        fs::write(repo.path().join(name), "fn needle() {}\n").unwrap();
    }
    git_in(repo.path(), &["add", "."]);
    git_in(repo.path(), &["commit", "-qm", "base"]);
    fs::write(repo.path().join("edited.rs"), "fn needle() { edited() }\n").unwrap();
    fs::write(repo.path().join("staged.rs"), "fn needle() { staged() }\n").unwrap();
    git_in(repo.path(), &["add", "staged.rs"]);
    fs::create_dir(repo.path().join("new")).unwrap();
    fs::write(repo.path().join("new/untracked.rs"), "fn needle() {}\n").unwrap();
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    for (tool, args) in [
        ("flow_search", json!({"query":"needle"})),
        ("flow_context", json!({"task":"needle"})),
    ] {
        let reply = client.call(tool, args);
        let source = &reply["source"];
        let folder = repo.path().file_name().unwrap().to_str().unwrap();
        assert_eq!(source["worktree"], folder, "{tool}");
        assert_eq!(source["branch"], "work", "{tool}");
        assert_eq!(
            source["commit"],
            git_in(repo.path(), &["rev-parse", "HEAD"])
        );
        assert_eq!(source["problem"], Value::Null);
        for (path, is_edited) in [
            ("clean.rs", false),
            ("edited.rs", true),
            ("staged.rs", true),
            ("new/untracked.rs", true),
        ] {
            let item = excerpt(&reply, path);
            assert_eq!(item["has_uncommitted_changes"], is_edited, "{tool} {path}");
            assert_eq!(item["basis"], "file");
        }
        assert!(!reply.to_string().contains(parent.path().to_str().unwrap()));
    }
    client.close();
}

#[test]
fn dấu_nội_dung_chỉ_đổi_khi_đoạn_đó_đổi() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("a.rs"), "fn needle() {}\n").unwrap();
    fs::write(repo.path().join("b.rs"), "fn needle() { b() }\n").unwrap();
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    let mut digests = || {
        let reply = client.call("flow_search", json!({"query":"needle"}));
        ["a.rs", "b.rs"].map(|path| excerpt(&reply, path)["digest"].as_str().unwrap().to_owned())
    };
    let first = digests();
    assert_eq!(first, digests());
    fs::write(repo.path().join("b.rs"), "fn needle() { changed() }\n").unwrap();
    let second = digests();
    assert_eq!(first[0], second[0]);
    assert_ne!(first[1], second[1]);
    client.close();
}

#[test]
fn agent_commit_giữa_lúc_đọc_mã_và_đọc_git_thì_không_ghi_đoạn_cũ_là_sạch() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let root = repo.path().canonicalize().unwrap();
    git_in(&root, &["init", "-q", "-b", "work"]);
    fs::write(root.join("a.rs"), "fn needle() { old() }\n").unwrap();
    fs::write(root.join("b.rs"), "fn needle() { same() }\n").unwrap();
    git_in(&root, &["add", "."]);
    git_in(&root, &["commit", "-qm", "base"]);
    let agent = "echo 'fn needle() { new() }' > a.rs; PATH=${PATH#*:} git commit -qam agent";
    let reply = search_during_status(&home, &repo, agent);
    let source = &reply["source"];
    assert_eq!(source["commit"], git_in(&root, &["rev-parse", "HEAD"]));
    assert_eq!(source["problem"], "some files changed while they were read");
    assert_eq!(
        excerpt(&reply, "a.rs")["has_uncommitted_changes"],
        Value::Null
    );
    assert_eq!(excerpt(&reply, "b.rs")["has_uncommitted_changes"], false);
}

#[test]
fn tệp_git_không_theo_dõi_hoặc_bị_cờ_bỏ_qua_thì_không_ghi_là_sạch() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let root = repo.path();
    git_in(root, &["init", "-q", "-b", "work"]);
    fs::create_dir(root.join("src")).unwrap();
    let names = ["src/clean.rs", "assumed.rs", "skipped.rs"];
    for name in names {
        fs::write(root.join(name), format!("fn needle() {{ \"{name}\" }}\n")).unwrap();
    }
    git_in(root, &["add", "."]);
    git_in(root, &["commit", "-qm", "base"]);
    git_in(root, &["update-index", "--assume-unchanged", "assumed.rs"]);
    git_in(root, &["update-index", "--skip-worktree", "skipped.rs"]);
    for name in ["assumed.rs", "skipped.rs"] {
        fs::write(
            root.join(name),
            format!("fn needle() {{ edited(\"{name}\") }}\n"),
        )
        .unwrap();
    }
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    let reply = client.call("flow_search", json!({"query":"needle"}));
    client.close();
    assert_eq!(
        reply["source"]["problem"],
        "Git does not watch some files for changes"
    );
    for (path, expected) in [
        ("src/clean.rs", json!(false)),
        ("assumed.rs", Value::Null),
        ("skipped.rs", Value::Null),
    ] {
        let item = excerpt(&reply, path);
        assert_eq!(item["has_uncommitted_changes"], expected, "{path}");
    }
}

#[test]
fn thư_mục_không_có_git_thì_nêu_lý_do_và_không_khẳng_định_tệp_sạch() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("a.rs"), "fn needle() {}\n").unwrap();
    grant(&home, &repo, "standard", None);
    let mut client = Client::start(&home, &repo);
    let reply = client.call("flow_search", json!({"query":"needle"}));
    assert_eq!(reply["source"]["problem"], "not a Git worktree");
    assert_eq!(reply["source"]["commit"], Value::Null);
    assert_eq!(
        excerpt(&reply, "a.rs")["has_uncommitted_changes"],
        Value::Null
    );
    client.close();
}

#[test]
fn thư_mục_con_của_repo_không_lẫn_tệp_cùng_tên_ở_ngoài() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    git_in(repo.path(), &["init", "-q", "-b", "work"]);
    let inner = TempDir::new_in(repo.path()).unwrap();
    for folder in [repo.path(), inner.path()] {
        fs::write(folder.join("a.rs"), "fn needle() {}\n").unwrap();
    }
    git_in(repo.path(), &["add", "."]);
    git_in(repo.path(), &["commit", "-qm", "base"]);
    fs::write(repo.path().join("a.rs"), "fn needle() { outer() }\n").unwrap();
    grant(&home, &inner, "standard", None);
    let mut client = Client::start(&home, &inner);
    let reply = client.call("flow_search", json!({"query":"needle"}));
    assert_eq!(excerpt(&reply, "a.rs")["has_uncommitted_changes"], false);
    fs::write(inner.path().join("a.rs"), "fn needle() { inner() }\n").unwrap();
    let reply = client.call("flow_search", json!({"query":"needle"}));
    assert_eq!(excerpt(&reply, "a.rs")["has_uncommitted_changes"], true);
    client.close();
}

#[test]
fn luật_kế_hoạch_và_ghi_nhớ_ghi_rõ_ai_viết() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    fs::write(repo.path().join("main.rs"), "fn needle() {}").unwrap();
    let harness = brief_program(&home, &repo, "");
    grant(&home, &repo, "extended", Some(&harness));
    let mut client = Client::start(&home, &repo);
    let reply = client.call("flow_context", json!({"task":"needle"}));
    let basis = |start: &str| {
        let excerpts = reply["source"]["excerpts"].as_array().unwrap();
        let found = excerpts
            .iter()
            .find(|item| item["label"].as_str().unwrap().starts_with(start));
        found.unwrap_or_else(|| panic!("{start}: {excerpts:?}"))["basis"].clone()
    };
    assert_eq!(basis("rule "), "project_rule");
    assert_eq!(basis("plan "), "agent_report");
    assert_eq!(basis("memory "), "agent_report");
    assert_eq!(basis("code "), "file");
    client.close();
}

#[test]
fn khoá_local_only_không_sang_tiến_trình_git() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    git_in(repo.path(), &["init", "-q", "-b", "work"]);
    fs::write(repo.path().join("a.rs"), "fn needle() {}\n").unwrap();
    let file = grant(&home, &repo, "local", None);
    let key = format!("floc_{}", "a".repeat(32));
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    data["local_key"] = json!(key);
    fs::write(&file, data.to_string()).unwrap();
    let tools = home.path().join("tools");
    fs::create_dir(&tools).unwrap();
    let log = home.path().join("git.log");
    let path = std::env::var("PATH").unwrap();
    install_program(
        &tools.join("git"),
        &format!(
            "#!/bin/sh\necho \"${{FLOW_MCP_LOCAL_KEY-none}}\" >> '{}'\nPATH='{path}' exec git \"$@\"\n",
            log.display()
        ),
    );
    let mut child = executable(&home)
        .args(["mcp", "--repo"])
        .arg(repo.path())
        .env("PATH", format!("{}:{path}", tools.display()))
        .env("FLOW_MCP_LOCAL_KEY", &key)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (input, output) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
    let mut client = Client::connect(input, output, move || {
        assert!(child.wait().unwrap().success());
    });
    let reply = client.call("flow_search", json!({"query":"needle"}));
    assert_eq!(reply["source"]["branch"], "work", "{reply}");
    client.close();
    let seen = fs::read_to_string(log).unwrap();
    assert!(!seen.is_empty() && seen.lines().all(|line| line == "none"));
}

fn search_during_status(home: &TempDir, repo: &TempDir, agent: &str) -> Value {
    let path = git_interrupted_by(home.path(), "status", agent);
    grant(home, repo, "standard", None);
    let mut child = executable(home)
        .args(["mcp", "--repo"])
        .arg(repo.path())
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (input, output) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
    let mut client = Client::connect(input, output, move || {
        assert!(child.wait().unwrap().success());
    });
    let reply = client.call("flow_search", json!({"query":"needle"}));
    client.close();
    reply
}

#[test]
fn git_đổi_cờ_hoặc_mã_đối_tượng_giữa_hai_lệnh_thì_chỉ_tệp_bị_ảnh_hưởng_mất_xác_nhận() {
    let home = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let root = repo.path();
    git_in(root, &["init", "-q", "-b", "work"]);
    for name in ["a.rs", "b.rs", "c.rs"] {
        fs::write(root.join(name), format!("fn needle() {{ \"{name}\" }}\n")).unwrap();
    }
    git_in(root, &["add", "."]);
    git_in(root, &["commit", "-qm", "base"]);
    let reply = search_during_status(
        &home,
        &repo,
        "PATH=${PATH#*:}; git update-index --skip-worktree a.rs; git update-index --cacheinfo 100644,$(git rev-parse HEAD:b.rs),c.rs",
    );
    assert_eq!(git_in(root, &["ls-files", "-v", "a.rs"]), "S a.rs");
    assert_eq!(
        excerpt(&reply, "a.rs")["has_uncommitted_changes"],
        Value::Null
    );
    assert_eq!(
        git_in(root, &["rev-parse", ":c.rs"]),
        git_in(root, &["rev-parse", "HEAD:b.rs"])
    );
    assert_eq!(
        excerpt(&reply, "c.rs")["has_uncommitted_changes"],
        Value::Null
    );
    assert_eq!(excerpt(&reply, "b.rs")["has_uncommitted_changes"], false);
    assert_eq!(
        reply["source"]["problem"],
        "Git tracking changed while reading the files"
    );
}
