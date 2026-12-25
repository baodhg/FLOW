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
            .args(["mcp", "--repo"])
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
