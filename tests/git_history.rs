use std::fs;
use std::path::PathBuf;
use std::process::Command;

use flow_local::git_history::{commit_detail, history};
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
