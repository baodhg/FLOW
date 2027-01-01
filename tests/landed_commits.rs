use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use flow_local::landed_commits::{LandedFile, landed_commits, last_checkout};

struct Repo {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let repo = Self { _dir: dir, root };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write("app/a.txt", "a\nb\nc\nd\ne\nf\ng\nh\n");
        repo.commit(100);
        repo.git(&["switch", "-qc", "work"]);
        repo
    }

    fn run(&self, time: Option<i64>, args: &[&str]) -> std::process::Output {
        let mut git = Command::new("git");
        git.current_dir(&self.root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args);
        if let Some(time) = time {
            let time = format!("@{time} +0000");
            git.env("GIT_COMMITTER_DATE", &time);
            git.env("GIT_AUTHOR_DATE", &time);
        }
        git.output().unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        let done = self.run(None, args);
        assert!(done.status.success(), "git {args:?}: {done:?}");
        String::from_utf8(done.stdout).unwrap().trim().to_owned()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn replace(&self, path: &str, old: &str, new: &str) {
        let text = fs::read_to_string(self.root.join(path)).unwrap();
        assert!(text.contains(old));
        self.write(path, &text.replacen(old, new, 1));
    }

    fn commit(&self, time: i64) -> String {
        self.git(&["add", "."]);
        let done = self.run(Some(time), &["commit", "-qm", "work"]);
        assert!(done.status.success(), "{done:?}");
        self.git(&["rev-parse", "HEAD"])
    }

    fn landed(&self, from: &Path) -> BTreeMap<String, BTreeMap<String, LandedFile>> {
        let [tip, head] = ["work", "main"].map(|name| self.git(&["rev-parse", name]));
        landed_commits(from, &tip, &head).unwrap()
    }
}

fn changed(added: &[usize], removed: &[&str]) -> LandedFile {
    LandedFile {
        added: added.iter().copied().collect(),
        removed: removed.iter().map(|line| (*line).to_owned()).collect(),
    }
}

#[test]
fn squash_khi_nhánh_nhận_đã_đi_tiếp_cho_đúng_số_dòng_mới() {
    let repo = Repo::new();
    repo.replace("app/a.txt", "g\n", "G\n++ b/x\n");
    repo.commit(110);
    repo.write("app/new.txt", "one\ntwo\n");
    repo.commit(120);
    repo.git(&["switch", "-q", "main"]);
    repo.replace("app/a.txt", "a\n", "first\nsecond\na\n");
    repo.commit(130);
    repo.git(&["merge", "-q", "--squash", "work"]);
    let squashed = repo.commit(140);
    let files = BTreeMap::from([
        ("app/a.txt".to_owned(), changed(&[9, 10], &["g"])),
        ("app/new.txt".to_owned(), changed(&[1, 2], &[])),
    ]);
    assert_eq!(repo.landed(&repo.root), BTreeMap::from([(squashed, files)]));
}

#[test]
fn nhánh_đã_merge_thêm_main_rồi_squash_vẫn_nhận_ra() {
    let repo = Repo::new();
    repo.replace("app/a.txt", "b\n", "B\n");
    repo.commit(110);
    repo.git(&["switch", "-q", "main"]);
    repo.write("other.txt", "x\n");
    repo.commit(120);
    repo.git(&["switch", "-q", "work"]);
    repo.git(&["merge", "-q", "--no-edit", "main"]);
    repo.replace("app/a.txt", "g\n", "G\n");
    repo.commit(i64::from(u32::MAX));
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["merge", "-q", "--squash", "work"]);
    let squashed = repo.commit(i64::from(u32::MAX) + 1);
    let landed = repo.landed(&repo.root);
    assert_eq!(
        landed[&squashed]["app/a.txt"],
        changed(&[2, 7], &["b", "g"])
    );
}

#[test]
fn mở_từ_thư_mục_con_thì_tên_tệp_tính_từ_thư_mục_đó() {
    let repo = Repo::new();
    repo.replace("app/a.txt", "b\n", "B\n");
    repo.write("outside.txt", "x\n");
    repo.commit(110);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["merge", "-q", "--squash", "work"]);
    repo.commit(120);
    let landed = repo.landed(&repo.root.join("app"));
    let names: Vec<_> = landed.values().flat_map(BTreeMap::keys).collect();
    assert_eq!(names, ["a.txt"]);
}

#[test]
fn bản_vá_bị_sửa_khi_squash_thì_không_nhận() {
    let repo = Repo::new();
    repo.replace("app/a.txt", "b\n", "B\n");
    repo.replace("app/a.txt", "g\n", "G\n");
    repo.commit(110);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["merge", "-q", "--squash", "work"]);
    repo.replace("app/a.txt", "G\n", "sửa tay\n");
    repo.commit(120);
    assert!(repo.landed(&repo.root).is_empty());
}

#[test]
fn commit_giống_hệt_nhưng_có_trước_phiên_thì_không_nhận() {
    let repo = Repo::new();
    repo.replace("app/a.txt", "b\n", "B\n");
    repo.commit(110);
    repo.git(&["switch", "-q", "main"]);
    repo.replace("app/a.txt", "b\n", "B\n");
    repo.commit(105);
    assert!(repo.landed(&repo.root).is_empty());
}

#[test]
fn chỉ_khác_cách_xuống_dòng_thì_không_phải_cùng_bản_vá() {
    let repo = Repo::new();
    repo.replace("app/a.txt", "b\n", "B\n");
    repo.commit(110);
    repo.git(&["switch", "-q", "main"]);
    repo.replace("app/a.txt", "b\n", "B\r\n");
    repo.commit(120);
    assert!(repo.landed(&repo.root).is_empty());
}

#[test]
fn tệp_nhị_phân_khác_nội_dung_thì_không_phải_cùng_bản_vá() {
    let repo = Repo::new();
    repo.write("image", "\0one");
    repo.commit(110);
    repo.git(&["switch", "-q", "main"]);
    repo.write("image", "\0two");
    repo.commit(120);
    assert!(repo.landed(&repo.root).is_empty());
}

#[test]
fn nhánh_đã_xoá_lấy_commit_lúc_rời_nhánh() {
    let repo = Repo::new();
    repo.replace("app/a.txt", "b\n", "B\n");
    let tip = repo.commit(110);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-qD", "work"]);
    assert_eq!(last_checkout(&repo.root, "work"), Some(tip));
    assert_eq!(last_checkout(&repo.root, "wor"), None);
}
