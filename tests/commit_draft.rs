use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};

use flow_local::commit_draft::{CommitDraft, draft};
use flow_local::git_write::changes;
use flow_local::runtime::LlamaServer;
use serde_json::{Value, json};
use tempfile::TempDir;

#[path = "support/model_server.rs"]
mod model_server;
use model_server::{chat_body, respond_with};

struct Repo {
    _dir: TempDir,
    root: PathBuf,
}

impl Repo {
    fn new(messages: &[&str]) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let repo = Self { _dir: dir, root };
        repo.git(&["init", "-qb", "main"]);
        for message in messages {
            repo.git(&["commit", "-q", "--allow-empty", "-m", message]);
        }
        repo
    }

    fn git(&self, args: &[&str]) {
        let done = Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(done.status.success(), "{args:?} {done:?}");
    }

    fn stage(&self, path: &str, text: &str) {
        fs::write(self.root.join(path), text).unwrap();
        self.git(&["add", "-f", path]);
    }

    fn revision(&self) -> String {
        changes(&self.root).unwrap().staged_revision.unwrap()
    }

    fn draft(&self, server: &str) -> Result<CommitDraft, String> {
        let server = LlamaServer::new(server.parse().unwrap());
        draft(&server, &self.root, &self.revision()).map_err(|error| error.to_string())
    }
}

fn model(answer: Value, max_input: usize) -> (String, Receiver<Value>) {
    let (sender, receiver) = channel();
    let server = respond_with("200 OK", move |request| {
        let request: Value = serde_json::from_slice(request).unwrap_or(Value::Null);
        if request.get("response_format").is_some() {
            sender.send(request).unwrap();
            return chat_body(&answer);
        }
        let messages = request.get("messages").map(Value::to_string);
        let is_long = messages.is_some_and(|text| text.len() > max_input);
        let mut body: Value = serde_json::from_str(&chat_body(&json!({}))).unwrap();
        body["prompt"] = json!(if is_long { "overflow-test" } else { "template" });
        body["default_generation_settings"] = json!({"n_ctx": 34000});
        body.to_string()
    });
    (server, receiver)
}

fn input_of(request: &Value) -> Value {
    serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap()
}

#[test]
fn soạn_theo_văn_phong_repo_che_bí_mật_và_nêu_tệp_chưa_đọc() {
    let repo = Repo::new(&["feat(api): add login\n\nAssisted-by: Someone"]);
    repo.stage("a.ts", "export const wait = 1;\n");
    repo.stage("config.yaml", "password: hunter2hunter2\n");
    repo.stage(".env", "TOKEN=abcdef123456\n");
    fs::write(repo.root.join("b.ts"), "chưa stage\n").unwrap();
    let (server, requests) = model(
        json!({"subject": "feat(api):  add\nwait", "body": "x"}),
        usize::MAX,
    );
    let drafted = repo.draft(&server).unwrap();
    assert_eq!(drafted.message, "feat(api): add wait\n\nx");
    assert_eq!(drafted.unread, [".env"]);
    let request = requests.recv().unwrap();
    let input = input_of(&request);
    assert_eq!(input["earlier_messages"], json!(["feat(api): add login"]));
    assert_eq!(input["branch"], "main");
    let schema = &request["response_format"]["json_schema"]["schema"];
    assert_eq!(schema["required"], json!(["subject"]));
    let sent = request.to_string();
    assert!(sent.contains("export const wait"), "{sent}");
    for hidden in ["hunter2", "abcdef123456", "chưa stage", "Assisted-by"] {
        assert!(!sent.contains(hidden), "{hidden} {sent}");
    }
}

#[test]
fn diff_quá_dài_thì_cắt_bớt_nêu_tệp_và_bỏ_dòng_ký_tên() {
    let repo = Repo::new(&["sửa lỗi\n\nVì máy chủ bận."]);
    repo.stage("lớn.ts", &"const lớn = 1;\n".repeat(4_000));
    repo.stage("nhỏ.ts", "const nhỏ = 1;\n");
    let answer = json!({"subject": "thêm hằng số", "body": "Dùng khi thử lại.\nCo-Authored-By: Model <m@example.invalid>"});
    let (server, requests) = model(answer.clone(), 20_000);
    let drafted = repo.draft(&server).unwrap();
    assert_eq!(drafted.message, "thêm hằng số\n\nDùng khi thử lại.");
    assert_eq!(drafted.unread, ["lớn.ts"]);
    let request = requests.recv().unwrap();
    let diff = input_of(&request)["staged_diff"].to_string();
    assert!(diff.contains("const nhỏ") && diff.contains("[cut]"));
    let (server, _requests) = model(answer, 10);
    assert!(repo.draft(&server).unwrap_err().contains("model context"));
}

#[test]
fn từ_chối_khi_phần_đã_stage_đổi_hoặc_trống_và_khi_model_trả_sai() {
    let repo = Repo::new(&[]);
    let (server, requests) = model(json!({"subject": " \n "}), usize::MAX);
    assert!(
        repo.draft(&server)
            .unwrap_err()
            .contains("nothing is staged")
    );
    repo.stage("a.ts", "a\n");
    let old = repo.revision();
    repo.stage("a.ts", "b\n");
    let client = LlamaServer::new(server.parse().unwrap());
    let refused = draft(&client, &repo.root, &old).unwrap_err().to_string();
    assert!(refused.contains("not the ones shown"), "{refused}");
    assert!(requests.try_recv().is_err());
    assert!(repo.draft(&server).unwrap_err().contains("empty"));
}
