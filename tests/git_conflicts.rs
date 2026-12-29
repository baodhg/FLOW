use std::fs;
use std::path::PathBuf;
use std::process::Command;

use flow_local::git_branches::{GitAction, GitOutcome};
use flow_local::git_conflicts::{ConflictSide, Solution, Take, conflict, conflicts};
use flow_local::git_write::{Pending, Writer, changes};
use tempfile::TempDir;

struct Repo {
    _dir: TempDir,
    root: PathBuf,
}

const BASE: &str = "một\nhai\nba\nbốn\nnăm\nsáu\nbảy\ntám\nchín\n";

impl Repo {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().canonicalize().unwrap().join("repo");
        fs::create_dir(&root).unwrap();
        let repo = Self { _dir: dir, root };
        repo.git(&["init", "-qb", "main"]);
        for (name, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
        ] {
            repo.git(&["config", name, value]);
        }
        repo.commit(BASE);
        repo.git(&["switch", "-qc", "feat/one"]);
        repo.commit(&BASE.replace("hai", "HAI một").replace("tám", "TÁM một"));
        repo.git(&["switch", "-qc", "feat/two", "main"]);
        repo.commit(&BASE.replace("hai", "HAI hai").replace("tám", "TÁM hai"));
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let done = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(done.status.success(), "{args:?} {done:?}");
        String::from_utf8(done.stdout)
            .unwrap()
            .trim_end()
            .to_owned()
    }

    fn commit(&self, text: &str) {
        fs::write(self.root.join("a.txt"), text).unwrap();
        self.git(&["add", "a.txt"]);
        self.git(&["commit", "-qm", "đổi"]);
    }

    fn text(&self) -> String {
        fs::read_to_string(self.root.join("a.txt")).unwrap()
    }

    fn writer(&self) -> Writer<'static> {
        Writer::open(&self.root, &[]).unwrap()
    }

    fn start(&self, action: &GitAction) {
        let branch = changes(&self.root).unwrap().branch;
        let outcome = self.writer().act(action, branch.as_deref()).unwrap();
        assert_eq!(outcome, GitOutcome::Conflicted);
    }

    fn merge(&self) {
        self.start(&GitAction::Merge {
            branch: "feat/one".to_owned(),
        });
    }
}

fn hunks(takes: Vec<Take>) -> Solution {
    Solution::Hunks { takes }
}

#[test]
fn merge_nêu_nhánh_commit_và_từng_khối() {
    let repo = Repo::new();
    repo.merge();
    let found = conflicts(&repo.root).unwrap();
    assert_eq!(found.operation, Some(Pending::Merge));
    assert_eq!(found.current.branch.as_deref(), Some("feat/two"));
    assert_eq!(
        found.current.commit,
        Some(repo.git(&["rev-parse", "feat/two"]))
    );
    assert_eq!(found.incoming.branch.as_deref(), Some("feat/one"));
    assert_eq!(
        found.incoming.commit,
        Some(repo.git(&["rev-parse", "feat/one"]))
    );
    assert_eq!(found.files.len(), 1);
    assert_eq!(
        (found.files[0].state.as_str(), found.files[0].is_resolved),
        ("UU", false)
    );

    let file = conflict(&repo.root, "a.txt").unwrap();
    assert_eq!(file.hunks.len(), 2);
    assert_eq!(file.hunks[0].current.lines, ["HAI hai"]);
    assert_eq!(file.hunks[0].incoming.lines, ["HAI một"]);
    assert_eq!(file.hunks[0].before, ["một"]);
    assert_eq!(file.hunks[0].after, ["ba", "bốn", "năm"]);
    assert_eq!(
        (
            file.hunks[1].current.first_line,
            file.hunks[1].incoming.first_line
        ),
        (Some(8), Some(8))
    );
}

#[test]
fn ghi_kết_quả_từng_khối_rồi_hoàn_tác_về_conflict() {
    let repo = Repo::new();
    repo.merge();
    let marked = repo.text();
    let file = conflict(&repo.root, "a.txt").unwrap();
    let typed = Take::Text {
        text: "tự gõ\nhai dòng".to_owned(),
    };
    let solution = hunks(vec![Take::Both, typed]);
    let kept = repo
        .writer()
        .resolve("a.txt", &file.revision, &solution)
        .unwrap();
    assert_eq!(
        repo.text(),
        BASE.replace("hai", "HAI hai\nHAI một")
            .replace("tám", "tự gõ\nhai dòng")
    );
    assert!(changes(&repo.root).unwrap().conflicts.is_empty());
    let found = conflicts(&repo.root).unwrap();
    assert_eq!(found.files.len(), 1);
    assert!(found.files[0].is_resolved);
    assert_eq!(found.files[0].state, "UU");

    repo.writer().restore(&[kept]).unwrap();
    assert_eq!(repo.text(), marked);
    assert_eq!(changes(&repo.root).unwrap().conflicts, ["a.txt"]);
}

#[test]
fn tệp_đổi_sau_khi_xem_hoặc_thiếu_khối_thì_không_ghi() {
    let repo = Repo::new();
    repo.merge();
    let file = conflict(&repo.root, "a.txt").unwrap();
    let marked = repo.text();
    let missing = hunks(vec![Take::Current]);
    let refused = repo
        .writer()
        .resolve("a.txt", &file.revision, &missing)
        .unwrap_err();
    assert!(refused.to_string().contains("2 conflicts"), "{refused}");
    fs::write(repo.root.join("a.txt"), format!("{marked}thêm\n")).unwrap();
    let both = hunks(vec![Take::Current, Take::Incoming]);
    let refused = repo
        .writer()
        .resolve("a.txt", &file.revision, &both)
        .unwrap_err();
    assert!(refused.to_string().contains("changed"), "{refused}");
    assert_eq!(repo.text(), format!("{marked}thêm\n"));
}

#[test]
fn rebase_gọi_đúng_tên_hai_bên() {
    let repo = Repo::new();
    repo.start(&GitAction::Rebase {
        onto: "feat/one".to_owned(),
    });
    let found = conflicts(&repo.root).unwrap();
    assert_eq!(found.operation, Some(Pending::Rebase));
    assert_eq!(found.current.branch.as_deref(), Some("feat/one"));
    assert_eq!(found.incoming.branch.as_deref(), Some("feat/two"));
    assert_eq!(
        found.incoming.commit,
        Some(repo.git(&["rev-parse", "feat/two"]))
    );
    let state = changes(&repo.root).unwrap();
    assert_eq!(state.branch, None);
    assert_eq!(state.rebasing.as_deref(), Some("feat/two"));
}

#[test]
fn bên_đã_xoá_tệp_thì_nêu_phần_bên_kia_đổi_và_hoàn_tác_được() {
    let repo = Repo::new();
    repo.git(&["rm", "-q", "a.txt"]);
    repo.git(&["commit", "-qm", "xoá"]);
    repo.merge();
    let found = conflicts(&repo.root).unwrap();
    assert_eq!(found.files[0].state, "DU");
    let file = conflict(&repo.root, "a.txt").unwrap();
    assert!(file.hunks.is_empty());
    let change = file.change.unwrap();
    assert_eq!(change.files[0].hunks[0].lines[1].text, "hai");
    let before = repo.text();
    let side = Solution::Side {
        side: ConflictSide::Current,
    };
    let kept = repo
        .writer()
        .resolve("a.txt", &file.revision, &side)
        .unwrap();
    assert!(!repo.root.join("a.txt").exists());
    repo.writer().restore(&[kept]).unwrap();
    assert_eq!(repo.text(), before);
    assert_eq!(conflicts(&repo.root).unwrap().files[0].state, "DU");
}

#[test]
fn dòng_giống_secret_bị_che_và_chỉ_chọn_được_bên() {
    let repo = Repo::new();
    let secret = |name: &str| {
        BASE.replace(
            "hai",
            &format!("api_key = \"sk-{name}Zk39dkQ0pL8vT2nB7xR4mW6y\""),
        )
    };
    repo.git(&["switch", "-q", "feat/one"]);
    repo.commit(&secret("aB1"));
    repo.git(&["switch", "-q", "feat/two"]);
    repo.commit(&secret("cD2"));
    repo.merge();
    let file = conflict(&repo.root, "a.txt").unwrap();
    assert_eq!(file.hunks.len(), 1);
    assert_eq!(file.hunks[0].current.lines, ["[redacted]"]);
    assert_eq!(file.hunks[0].redacted_lines, 2);
    let typed = hunks(vec![Take::Text {
        text: "[redacted]".to_owned(),
    }]);
    assert!(
        repo.writer()
            .resolve("a.txt", &file.revision, &typed)
            .is_err()
    );
    repo.writer()
        .resolve("a.txt", &file.revision, &hunks(vec![Take::Incoming]))
        .unwrap();
    assert_eq!(repo.text(), secret("aB1"));
}

#[test]
fn tệp_crlf_giữ_kiểu_xuống_dòng_và_đã_commit_thì_không_hoàn_tác() {
    let repo = Repo::new();
    for (branch, line) in [("feat/one", "A"), ("feat/two", "B")] {
        repo.git(&["switch", "-q", branch]);
        repo.commit(&format!("x\r\n{line}\r\ny\r\n"));
    }
    repo.merge();
    let file = conflict(&repo.root, "a.txt").unwrap();
    assert_eq!(file.hunks[0].current.lines, ["B"]);
    let typed = hunks(vec![Take::Text {
        text: "một\nhai".to_owned(),
    }]);
    let kept = repo
        .writer()
        .resolve("a.txt", &file.revision, &typed)
        .unwrap();
    assert_eq!(repo.text(), "x\r\nmột\r\nhai\r\ny\r\n");
    repo.git(&["commit", "-qm", "merge"]);
    let refused = repo.writer().restore(&[kept]).unwrap_err();
    assert!(refused.to_string().contains("already"), "{refused}");
    assert_eq!(repo.text(), "x\r\nmột\r\nhai\r\ny\r\n");
}
