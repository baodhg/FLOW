use std::fs;
use std::path::PathBuf;
use std::process::Command;

use flow_local::exposed_secrets::{exposed_secrets, should_be_ignored};
use flow_local::git_write::Writer;
use tempfile::TempDir;

struct Repo {
    _dir: TempDir,
    root: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().canonicalize().unwrap().join("repo");
        fs::create_dir_all(root.join("app")).unwrap();
        let repo = Self { _dir: dir, root };
        repo.git(&["init", "-qb", "main"]);
        repo.write("a.ts", "a\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "đầu"]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let done = Command::new("git")
            .args(["-c", "user.name=A", "-c", "user.email=a@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(done.status.success(), "{args:?} {done:?}");
        String::from_utf8(done.stdout).unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.root.join(path), text).unwrap();
    }

    fn rules(&self) -> Option<String> {
        fs::read_to_string(self.root.join(".gitignore")).ok()
    }

    fn ignore(&self, paths: &[&str]) -> Result<(), String> {
        let paths: Vec<String> = paths.iter().map(|path| (*path).to_owned()).collect();
        let writer = Writer::open(&self.root, &[]).unwrap();
        writer.ignore(&paths).map_err(|error| error.to_string())
    }

    fn exposed(&self) -> Vec<(String, bool)> {
        let found = exposed_secrets(&self.root).unwrap();
        found
            .into_iter()
            .map(|secret| (secret.path, secret.is_tracked))
            .collect()
    }
}

#[test]
fn tệp_mẫu_không_bị_coi_là_secret_cần_ignore() {
    for path in [".env", "app/.env.local", "key.pem", ".aws/credentials"] {
        assert!(should_be_ignored(path), "{path}");
    }
    for path in [".env.example", "app/.env.sample", ".env.template", "a.ts"] {
        assert!(!should_be_ignored(path), "{path}");
    }
}

#[test]
fn phát_hiện_secret_untracked_đã_add_và_đã_commit_trên_nhánh() {
    let repo = Repo::new();
    assert!(repo.exposed().is_empty());
    repo.write(".env", "A=1\n");
    repo.write(".env.example", "A=\n");
    assert_eq!(repo.exposed(), [(".env".to_owned(), false)]);
    repo.git(&["switch", "-qc", "feat"]);
    repo.git(&["add", ".env"]);
    assert_eq!(repo.exposed(), [(".env".to_owned(), true)]);
    repo.git(&["commit", "-qm", "lỡ commit"]);
    assert_eq!(repo.exposed(), [(".env".to_owned(), true)]);
    repo.ignore(&[".env"]).unwrap();
    assert!(repo.exposed().is_empty());
    assert_eq!(repo.git(&["status", "--porcelain", ".env"]), "D  .env\n");
    assert!(repo.root.join(".env").exists());
}

#[test]
fn thêm_vào_gitignore_giữ_nội_dung_cũ_và_không_lặp() {
    let repo = Repo::new();
    repo.write("app/.env", "A=1\n");
    repo.write("#lạ [1]*.txt", "x");
    repo.write(".env", "A=1\n");
    repo.write(".gitignore", "target\r\nnode_modules");
    repo.ignore(&["app/.env", "#lạ [1]*.txt"]).unwrap();
    let expected = "target\r\nnode_modules\r\napp/.env\r\n\\#lạ \\[1]\\*.txt\r\n";
    assert_eq!(repo.rules().unwrap(), expected);
    repo.ignore(&["app/.env"]).unwrap();
    assert_eq!(repo.rules().unwrap(), expected);
    assert_eq!(repo.exposed(), [(".env".to_owned(), false)]);
    repo.ignore(&[".env"]).unwrap();
    assert!(repo.rules().unwrap().ends_with("\r\n.env\r\n"));
    let left = repo.git(&["status", "--porcelain"]);
    assert_eq!(left, "?? .gitignore\n");
}

#[test]
fn luật_khác_giữ_tệp_hiện_thì_trả_lại_gitignore_như_cũ() {
    let repo = Repo::new();
    repo.write("app/.env", "A=1\n");
    repo.write("app/.gitignore", "!.env\n");
    let refused = repo.ignore(&["app/.env"]).unwrap_err();
    assert!(refused.contains("another ignore rule"), "{refused}");
    assert_eq!(repo.rules(), None);
    repo.write(".gitignore", "target");
    repo.ignore(&["app/.env"]).unwrap_err();
    assert_eq!(repo.rules().unwrap(), "target");
}

#[test]
fn từ_chối_đường_dẫn_lạ_và_gitignore_là_liên_kết() {
    let repo = Repo::new();
    for path in ["../ngoài", ".git/config", "", ".gitignore", "a\nb"] {
        assert!(repo.ignore(&[path]).is_err(), "{path:?}");
    }
    assert!(repo.ignore(&[]).is_err());
    assert_eq!(repo.rules(), None);
    let outside = repo.root.parent().unwrap().join("ngoài");
    fs::write(&outside, "giữ").unwrap();
    std::os::unix::fs::symlink(&outside, repo.root.join(".gitignore")).unwrap();
    repo.write(".env", "A=1\n");
    assert!(repo.ignore(&[".env"]).is_err());
    assert_eq!(fs::read_to_string(&outside).unwrap(), "giữ");
}
