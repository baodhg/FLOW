use std::fs;
use std::path::PathBuf;
use std::process::Command;

use flow_local::git_history::{FileVersion, blame, commit_detail, file_version, history};
use tempfile::TempDir;

struct Repo {
    _dir: TempDir,
    root: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().canonicalize().unwrap().join("repo");
        fs::create_dir_all(root.join("src")).unwrap();
        let repo = Self { _dir: dir, root };
        repo.git(&["init", "-qb", "main"]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let done = Command::new("git")
            .args([
                "-c",
                "user.name=Nguyễn A",
                "-c",
                "user.email=a@example.invalid",
            ])
            .args(["-c", "commit.gpgsign=false"])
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

    fn commit(&self, path: &str, text: &str, message: &str) -> String {
        fs::write(self.root.join(path), text).unwrap();
        self.git(&["add", "."]);
        self.git(&["commit", "-qm", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn subjects(&self, path: Option<&str>, limit: usize, all: bool) -> Vec<String> {
        let found = history(&self.root, path, limit, all).unwrap();
        found.commits.into_iter().map(|item| item.subject).collect()
    }
}

#[test]
fn liệt_kê_commit_theo_nhánh_tệp_và_giới_hạn() {
    let repo = Repo::new();
    assert!(repo.subjects(None, 10, false).is_empty());
    let first = repo.commit("src/[a].ts", "1\n", "đầu");
    repo.git(&["switch", "-qc", "bên"]);
    repo.commit("b.ts", "b\n", "bên");
    repo.git(&["switch", "-q", "main"]);
    repo.commit("c.ts", "c\n", "chính, có dấu phẩy");
    repo.git(&["tag", "v1"]);
    assert_eq!(
        repo.subjects(None, 10, false),
        ["chính, có dấu phẩy", "đầu"]
    );
    assert_eq!(repo.subjects(None, 10, true).len(), 3);
    assert_eq!(repo.subjects(Some("src/[a].ts"), 10, true), ["đầu"]);
    assert!(repo.subjects(Some("src/a.ts"), 10, true).is_empty());
    assert!(history(&repo.root, Some("../ngoài"), 10, false).is_err());

    repo.git(&["merge", "-q", "--no-edit", "bên"]);
    let found = history(&repo.root, None, 2, false).unwrap();
    assert_eq!((found.commits.len(), found.has_more), (2, true));
    assert_eq!(found.commits[0].parents.len(), 2);
    assert_eq!(found.commits[0].refs, ["main"]);
    assert_eq!(found.commits[0].author, "Nguyễn A");
    let all = history(&repo.root, None, 10, false).unwrap();
    assert!(!all.has_more);
    assert_eq!(all.commits.last().unwrap().id, first);
    let tagged = all.commits.iter().find(|item| item.refs == ["v1"]);
    assert_eq!(tagged.unwrap().subject, "chính, có dấu phẩy");
}

#[test]
fn diff_của_commit_đầu_commit_merge_và_khi_bỏ_qua_khoảng_trắng() {
    let repo = Repo::new();
    let first = repo.commit("a.ts", "một\nhai\n", "đầu\n\nthân bài");
    let shown = commit_detail(&repo.root, &first, false).unwrap();
    assert_eq!(shown.message, "đầu\n\nthân bài");
    assert_eq!(shown.diff.files[0].hunks[0].lines.len(), 2);

    fs::write(repo.root.join("b.ts"), "b\n").unwrap();
    let second = repo.commit("a.ts", "  một\nhai\n", "thụt lề");
    let paths = |ignores| {
        let diff = commit_detail(&repo.root, &second, ignores).unwrap().diff;
        let files = diff.files.into_iter().map(|file| file.path);
        let omitted = diff
            .omitted
            .into_iter()
            .map(|file| (file.path, file.reason));
        (files.collect::<Vec<_>>(), omitted.collect::<Vec<_>>())
    };
    assert_eq!(paths(false).0, ["a.ts", "b.ts"]);
    let (files, omitted) = paths(true);
    assert_eq!(files, ["b.ts"]);
    assert_eq!(omitted, [("a.ts".to_owned(), "whitespace_only".to_owned())]);

    for wrong in ["HEAD", "--output=/tmp/x", &first[..12], &"0".repeat(40)] {
        assert!(commit_detail(&repo.root, wrong, false).is_err(), "{wrong}");
    }
}

#[test]
fn đọc_đúng_phiên_bản_tệp_và_che_bí_mật() {
    let repo = Repo::new();
    let write = |path: &str, text: &str| fs::write(repo.root.join(path), text).unwrap();
    let first = repo.commit("src/a.ts", "một\r\nhai\n", "đầu");
    repo.commit("src/a.ts", "commit\n", "sau");
    repo.git(&["branch", "bên"]);
    let secret = ["token = \"ghp_", &"a1B2".repeat(9), "\"\nsau\n"].concat();
    write("src/a.ts", &secret);
    repo.git(&["add", "."]);
    write("src/a.ts", "đĩa\n");
    let lines = |version: FileVersion| file_version(&repo.root, "src/a.ts", &version).unwrap();
    assert_eq!(lines(FileVersion::Worktree).lines, ["đĩa"]);
    let staged = lines(FileVersion::Staged);
    assert_eq!(staged.lines, ["[redacted]", "sau"]);
    assert_eq!(staged.redacted_lines, 1);
    let branch = "bên".to_owned();
    assert_eq!(lines(FileVersion::Branch { branch }).lines, ["commit"]);
    let commit = first.clone();
    assert_eq!(lines(FileVersion::Commit { commit }).lines, ["một", "hai"]);

    write(".env", "A=1\n");
    write("anh.bin", "a\0b\n");
    repo.git(&["add", "-f", "."]);
    for path in [
        ".env",
        "../a.ts",
        "/etc/hosts",
        "",
        "không-có.ts",
        "anh.bin",
    ] {
        for version in [FileVersion::Worktree, FileVersion::Staged] {
            assert!(file_version(&repo.root, path, &version).is_err(), "{path}");
        }
    }
    for wrong in ["--all", "HEAD", "bên~1"] {
        let branch = wrong.to_owned();
        let version = FileVersion::Branch { branch };
        assert!(file_version(&repo.root, "src/a.ts", &version).is_err());
        let commit = wrong.to_owned();
        let version = FileVersion::Commit { commit };
        assert!(file_version(&repo.root, "src/a.ts", &version).is_err());
    }
}

#[test]
fn blame_nêu_commit_từng_dòng_và_để_trống_dòng_chưa_commit() {
    let repo = Repo::new();
    let write = |path: &str, text: &str| fs::write(repo.root.join(path), text).unwrap();
    let first = repo.commit("src/a.ts", "một\nhai\nba\n", "đầu tiên");
    let second = repo.commit("src/a.ts", "một\nHAI\nba\n", "sửa dòng hai");
    repo.git(&["mv", "src/a.ts", "src/b.ts"]);
    repo.git(&["commit", "-qm", "đổi tên"]);
    write("src/b.ts", "mới\nmột\nHAI\nba\n");
    let found = blame(&repo.root, "src/b.ts").unwrap();
    let ids = found
        .lines
        .iter()
        .map(|at| at.map(|at| &*found.commits[at].id));
    let ids = ids.collect::<Vec<_>>();
    assert_eq!(ids, [None, Some(&*first), Some(&*second), Some(&*first)]);
    let newer = found.commits.iter().find(|item| item.id == second).unwrap();
    assert_eq!(newer.subject, "sửa dòng hai");
    assert_eq!(newer.author, "Nguyễn A");
    assert!(newer.authored_at > 0);

    write("mới.ts", "a\nb\n");
    let fresh = blame(&repo.root, "mới.ts").unwrap();
    assert_eq!((fresh.commits.len(), fresh.lines), (0, vec![None, None]));
    write(".env", "A=1\n");
    for path in [".env", "../a.ts", "không-có.ts", "--all"] {
        assert!(blame(&repo.root, path).is_err(), "{path}");
    }
}
