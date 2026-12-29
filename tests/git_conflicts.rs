#[path = "support/program.rs"]
mod program;

#[path = "support/interrupted_git.rs"]
mod interrupted_git;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use flow_local::git_branches::{GitAction, GitOutcome};
use flow_local::git_conflicts::{ConflictSide, Solution, Take, conflict, conflicts};
use flow_local::git_write::{Pending, Pick, Writer, changes};
use interrupted_git::git_interrupted_by;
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
            commit: self.git(&["rev-parse", "feat/one"]),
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
        commit: repo.git(&["rev-parse", "feat/one"]),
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
fn agent_tạo_lại_tệp_đúng_lúc_chọn_bên_đã_xoá_thì_giữ_bản_của_agent() {
    let repo = Repo::new();
    repo.git(&["rm", "-q", "a.txt"]);
    repo.git(&["commit", "-qm", "xoá"]);
    repo.merge();
    let shown = conflict(&repo.root, "a.txt").unwrap();
    let side = Solution::Side {
        side: ConflictSide::Current,
    };
    let path = git_interrupted_by(repo._dir.path(), "rm", "echo agent > a.txt");
    let environment = [("PATH", &*path)];
    let writer = Writer::open(&repo.root, &environment).unwrap();
    let kept = writer.resolve("a.txt", &shown.revision, &side).unwrap();
    assert_eq!(repo.text(), "agent\n");
    assert!(conflicts(&repo.root).unwrap().files[0].is_resolved);
    assert_eq!(
        repo.git(&["status", "--porcelain", "-uall"]).trim(),
        "?? a.txt"
    );
    let refused = repo.writer().restore(&[kept]).unwrap_err().to_string();
    assert!(refused.contains("changed after the discard"), "{refused}");
    assert_eq!(repo.text(), "agent\n");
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

fn whole(repo: &Repo) -> [Pick; 1] {
    [Pick {
        path: "a.txt".to_owned(),
        old_path: None,
        seen: changes(&repo.root).unwrap().stamps.remove("a.txt"),
        lines: None,
    }]
}

fn sized(size: usize) -> Repo {
    let repo = Repo::new();
    let place = repo.root.join(".git/info/attributes");
    fs::write(place, format!("a.txt conflict-marker-size={size}\n")).unwrap();
    repo
}

#[test]
fn cỡ_dấu_xung_đột_do_git_đặt_thì_vẫn_đọc_đủ_khối_và_không_stage_tệp_còn_dấu() {
    for size in [4, 10] {
        let repo = sized(size);
        repo.merge();
        assert!(repo.text().contains(&format!("\n{} ", "<".repeat(size))));
        let file = conflict(&repo.root, "a.txt").unwrap();
        assert_eq!(file.hunks.len(), 2, "{size}");
        assert_eq!(file.hunks[0].current.lines, ["HAI hai"]);
        let refused = repo.writer().stage(&whole(&repo)).unwrap_err().to_string();
        assert!(refused.contains("conflict markers"), "{refused}");
        let refused = repo
            .writer()
            .resolve("a.txt", &file.revision, &hunks(Vec::new()))
            .unwrap_err()
            .to_string();
        assert!(refused.contains("2 conflicts"), "{refused}");
        assert_eq!(changes(&repo.root).unwrap().conflicts, ["a.txt"]);

        let both = hunks(vec![Take::Current, Take::Incoming]);
        repo.writer()
            .resolve("a.txt", &file.revision, &both)
            .unwrap();
        assert_eq!(
            repo.text(),
            BASE.replace("hai", "HAI hai").replace("tám", "TÁM một")
        );
    }
}

#[test]
fn kiểu_diff3_và_zdiff3_không_đưa_bản_gốc_vào_kết_quả() {
    for style in ["diff3", "zdiff3"] {
        let repo = sized(10);
        repo.git(&["config", "merge.conflictStyle", style]);
        repo.merge();
        assert!(repo.text().contains("\n|||||||||| "), "{style}");
        let file = conflict(&repo.root, "a.txt").unwrap();
        assert_eq!(file.hunks.len(), 2, "{style}");
        let solution = hunks(vec![Take::Both, Take::Incoming]);
        repo.writer()
            .resolve("a.txt", &file.revision, &solution)
            .unwrap();
        assert_eq!(
            repo.text(),
            BASE.replace("hai", "HAI hai\nHAI một")
                .replace("tám", "TÁM một"),
            "{style}"
        );
    }
}

#[test]
fn ví_dụ_dấu_xung_đột_có_sẵn_trong_tệp_không_bị_nhầm_là_xung_đột() {
    let repo = sized(10);
    let sample = "<<<<<<< ví dụ\na\n=======\nb\n>>>>>>> ví dụ\n";
    for branch in ["feat/one", "feat/two"] {
        repo.git(&["switch", "-q", branch]);
        repo.commit(&(repo.text() + sample));
    }
    repo.merge();
    let file = conflict(&repo.root, "a.txt").unwrap();
    assert_eq!(file.hunks.len(), 2);
    let done = format!("đã sửa tay\n{sample}");
    fs::write(repo.root.join("a.txt"), &done).unwrap();
    assert!(conflict(&repo.root, "a.txt").unwrap().hunks.is_empty());
    repo.writer().stage(&whole(&repo)).unwrap();
    assert_eq!(repo.git(&["show", ":a.txt"]), done.trim_end());
}

#[test]
fn dấu_không_có_nhãn_vẫn_là_xung_đột() {
    let repo = Repo::new();
    repo.merge();
    let text = repo.text();
    let bare = text.lines().map(|line| {
        let sign = ["<<<<<<< ", ">>>>>>> "]
            .into_iter()
            .find(|sign| line.starts_with(sign));
        format!("{}\n", sign.map_or(line, str::trim_end))
    });
    let bare = bare.collect::<String>();
    fs::write(repo.root.join("a.txt"), bare).unwrap();
    assert_eq!(conflict(&repo.root, "a.txt").unwrap().hunks.len(), 2);
    assert!(repo.writer().stage(&whole(&repo)).is_err());
}

#[test]
fn cỡ_dấu_đổi_sau_khi_merge_thì_dấu_cỡ_mặc_định_vẫn_bị_nhận_ra() {
    let repo = Repo::new();
    repo.merge();
    let place = repo.root.join(".git/info/attributes");
    fs::write(place, "a.txt conflict-marker-size=10\n").unwrap();
    assert_eq!(conflict(&repo.root, "a.txt").unwrap().hunks.len(), 2);
    let refused = repo.writer().stage(&whole(&repo)).unwrap_err().to_string();
    assert!(refused.contains("conflict markers"), "{refused}");
}

#[test]
fn nhánh_nhích_sau_khi_chọn_thì_xung_đột_vẫn_nêu_đúng_tên_nhánh() {
    for place in ["refs/heads/feat/one", "refs/remotes/origin/one"] {
        let repo = Repo::new();
        let shown = repo.git(&["rev-parse", "feat/one"]);
        let newer = repo.git(&["commit-tree", "-p", &shown, "-m", "mới", "feat/one^{tree}"]);
        repo.git(&["update-ref", place, &newer]);
        if place != "refs/heads/feat/one" {
            repo.git(&["branch", "-qD", "feat/one"]);
        }
        let name = place.trim_start_matches("refs/heads/");
        let name = name.trim_start_matches("refs/remotes/");
        repo.start(&GitAction::Merge {
            branch: name.to_owned(),
            commit: shown.clone(),
        });
        let found = conflicts(&repo.root).unwrap();
        assert_eq!(found.incoming.branch.as_deref(), Some(name));
        assert_eq!(found.incoming.commit, Some(shown));
    }
}

#[test]
fn agent_ghi_tệp_đúng_lúc_giải_xung_đột_thì_giữ_bản_của_agent() {
    let incoming = Solution::Side {
        side: ConflictSide::Incoming,
    };
    let both = hunks(vec![Take::Both, Take::Both]);
    for (during, solution) in [("--stage=3", &incoming), ("check-attr", &both)] {
        let repo = Repo::new();
        repo.merge();
        let file = conflict(&repo.root, "a.txt").unwrap();
        let path = git_interrupted_by(repo._dir.path(), during, "echo agent > a.txt");
        let environment = [("PATH", &*path)];
        let writer = Writer::open(&repo.root, &environment).unwrap();
        let done = writer.resolve("a.txt", &file.revision, solution);
        assert!(done.is_err(), "{during}");
        assert_eq!(repo.text(), "agent\n", "{during}");
        assert_eq!(changes(&repo.root).unwrap().conflicts, ["a.txt"]);
    }
}
