use std::fs;
use std::path::PathBuf;
use std::process::Command;

use flow_local::git_branches::{ConflictSide, GitAction, GitOutcome, branches};
use flow_local::git_write::{Pending, Pick, Writer, changes};
use tempfile::TempDir;

struct Repo {
    dir: TempDir,
    root: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().canonicalize().unwrap().join("repo");
        fs::create_dir(&root).unwrap();
        let repo = Self { dir, root };
        repo.git(&["init", "-qb", "main"]);
        for (name, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
        ] {
            repo.git(&["config", name, value]);
        }
        repo.commit("a.txt", "một\n");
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

    fn commit(&self, path: &str, text: &str) {
        fs::write(self.root.join(path), text).unwrap();
        self.git(&["add", path]);
        self.git(&["commit", "-qm", text.trim_end()]);
    }

    fn text(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }

    fn act(&self, action: GitAction) -> Result<GitOutcome, String> {
        let branch = changes(&self.root).unwrap().branch;
        let writer = Writer::open(&self.root, &[]).unwrap();
        writer
            .act(&action, branch.as_deref())
            .map_err(|error| error.to_string())
    }

    fn diverged_from(&self, path: &str) {
        self.git(&["switch", "-qc", "xa"]);
        self.commit(path, "xa\n");
        self.git(&["switch", "-q", "main"]);
        self.commit(path, "gần\n");
    }

    fn diverged(&self) {
        self.git(&["switch", "-qc", "bên"]);
        self.commit("a.txt", "bên\n");
        self.git(&["switch", "-q", "main"]);
        self.commit("a.txt", "chính\n");
    }
}

fn switch(branch: &str) -> GitAction {
    GitAction::Switch {
        branch: branch.to_owned(),
    }
}

fn create(name: &str, from: Option<&str>) -> GitAction {
    GitAction::CreateBranch {
        name: name.to_owned(),
        from: from.map(str::to_owned),
    }
}

#[test]
fn tạo_và_đổi_nhánh_giữ_thay_đổi_chưa_commit_và_từ_chối_tên_sai() {
    let repo = Repo::new();
    fs::write(repo.root.join("a.txt"), "đang sửa\n").unwrap();
    assert_eq!(repo.act(create("feat/x", None)), Ok(GitOutcome::Done));
    assert_eq!(repo.git(&["branch", "--show-current"]), "feat/x");
    assert_eq!(repo.act(switch("main")), Ok(GitOutcome::Done));
    assert_eq!(repo.text("a.txt"), "đang sửa\n");
    for wrong in [
        create("--force", None),
        create("có cách", None),
        create("y", Some("không-có")),
        create("main", None),
        switch("--detach"),
        switch("HEAD"),
        switch("không-có"),
    ] {
        assert!(repo.act(wrong).is_err());
    }
    let writer = Writer::open(&repo.root, &[]).unwrap();
    assert!(writer.act(&switch("feat/x"), Some("khác")).is_err());
    assert_eq!(repo.git(&["branch", "--show-current"]), "main");
}

#[test]
fn liệt_kê_nhánh_cùng_cây_đang_giữ_nó_và_stash() {
    let repo = Repo::new();
    let tree = repo.dir.path().canonicalize().unwrap().join("cây");
    repo.git(&["worktree", "add", "-qb", "agent/x", tree.to_str().unwrap()]);
    fs::write(repo.root.join("mới.txt"), "mới\n").unwrap();
    let stash = GitAction::Stash {
        message: "để dành".to_owned(),
    };
    assert_eq!(repo.act(stash.clone()), Ok(GitOutcome::Done));
    assert!(!repo.root.join("mới.txt").exists());
    assert!(repo.act(stash).unwrap_err().contains("no change to stash"));
    let found = branches(&repo.root).unwrap();
    let held = found.local.iter().find(|item| item.name == "agent/x");
    assert_eq!(held.unwrap().worktree.as_deref(), tree.to_str());
    let own = found.local.iter().find(|item| item.name == "main");
    assert_eq!(own.unwrap().worktree, None);
    assert!(found.stashes[0].message.contains("để dành"));
    assert!(repo.act(switch("agent/x")).is_err());
    let commit = found.stashes[0].commit.clone();
    let pop = GitAction::Unstash { commit };
    assert_eq!(repo.act(pop.clone()), Ok(GitOutcome::Done));
    assert_eq!(repo.text("mới.txt"), "mới\n");
    assert!(repo.act(pop).is_err());
}

#[test]
fn merge_xung_đột_thì_chọn_bản_rồi_tiếp_tục_hoặc_huỷ() {
    let repo = Repo::new();
    repo.diverged();
    let merge = || GitAction::Merge {
        branch: "bên".to_owned(),
    };
    assert!(repo.act(GitAction::Abort).is_err());
    assert_eq!(repo.act(merge()), Ok(GitOutcome::Conflicted));
    assert!(
        repo.act(GitAction::Continue)
            .is_ok_and(|done| done == GitOutcome::Conflicted)
    );
    let writer = Writer::open(&repo.root, &[]).unwrap();
    let pick = Pick {
        path: "a.txt".to_owned(),
        old_path: None,
        lines: None,
    };
    let marked = writer.stage(std::slice::from_ref(&pick)).unwrap_err();
    assert!(marked.to_string().contains("conflict markers"));
    assert_eq!(repo.act(GitAction::Abort), Ok(GitOutcome::Done));
    assert_eq!(repo.text("a.txt"), "chính\n");

    assert_eq!(repo.act(merge()), Ok(GitOutcome::Conflicted));
    let resolve = GitAction::Resolve {
        path: "a.txt".to_owned(),
        side: ConflictSide::Incoming,
    };
    assert_eq!(repo.act(resolve), Ok(GitOutcome::Done));
    assert_eq!(repo.text("a.txt"), "bên\n");
    assert_eq!(repo.act(GitAction::Continue), Ok(GitOutcome::Done));
    assert_eq!(changes(&repo.root).unwrap().pending, None);
    assert_eq!(repo.git(&["rev-list", "--count", "--merges", "HEAD"]), "1");
}

#[test]
fn rebase_xung_đột_thì_sửa_stage_và_tiếp_tục() {
    let repo = Repo::new();
    repo.diverged();
    let rebase = GitAction::Rebase {
        onto: "bên".to_owned(),
    };
    assert_eq!(repo.act(rebase), Ok(GitOutcome::Conflicted));
    let found = changes(&repo.root).unwrap();
    assert_eq!((found.branch, found.pending), (None, Some(Pending::Rebase)));
    fs::write(repo.root.join("a.txt"), "cả hai\n").unwrap();
    let pick = Pick {
        path: "a.txt".to_owned(),
        old_path: None,
        lines: None,
    };
    let writer = Writer::open(&repo.root, &[]).unwrap();
    writer.stage(&[pick]).unwrap();
    assert_eq!(repo.act(GitAction::Continue), Ok(GitOutcome::Done));
    assert_eq!(repo.git(&["branch", "--show-current"]), "main");
    assert_eq!(repo.text("a.txt"), "cả hai\n");
    assert_eq!(repo.git(&["rev-list", "--count", "bên..main"]), "1");
}

#[test]
fn cherry_pick_và_revert_kể_cả_commit_merge_và_dừng_khi_xung_đột() {
    let repo = Repo::new();
    repo.git(&["switch", "-qc", "bên"]);
    repo.commit("b.txt", "b\n");
    let picked = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["switch", "-q", "main"]);
    let pick = |commit: &str| GitAction::CherryPick {
        commit: commit.to_owned(),
    };
    let revert = |commit: &str| GitAction::Revert {
        commit: commit.to_owned(),
    };
    assert!(repo.act(pick("bên")).is_err());
    assert!(repo.act(pick(&"0".repeat(40))).is_err());
    assert_eq!(repo.act(pick(&picked)), Ok(GitOutcome::Done));
    assert_eq!(repo.text("b.txt"), "b\n");
    let head = repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(repo.act(revert(&head)), Ok(GitOutcome::Done));
    assert!(!repo.root.join("b.txt").exists());

    repo.git(&["switch", "-qc", "ba", "bên"]);
    repo.commit("c.txt", "c\n");
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["merge", "-q", "--no-edit", "ba"]);
    let merge = repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(repo.act(revert(&merge)), Ok(GitOutcome::Done));
    assert!(!repo.root.join("c.txt").exists());

    repo.diverged_from("a.txt");
    let other = repo.git(&["rev-parse", "xa"]);
    assert_eq!(repo.act(pick(&other)), Ok(GitOutcome::Conflicted));
    let found = changes(&repo.root).unwrap().pending;
    assert_eq!(found, Some(Pending::CherryPick));
    assert_eq!(repo.act(GitAction::Abort), Ok(GitOutcome::Done));
}

#[test]
fn push_fetch_pull_qua_remote_và_không_bao_giờ_ghi_đè_lịch_sử() {
    let repo = Repo::new();
    assert!(repo.act(GitAction::Push).unwrap_err().contains("no remote"));
    let home = repo.dir.path().canonicalize().unwrap();
    let bare = home.join("remote.git");
    let other = home.join("other");
    repo.git(&["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    let target = branches(&repo.root).unwrap().push_target.unwrap();
    assert_eq!(target.address, bare.to_str().unwrap());
    assert_eq!(repo.act(GitAction::Push), Ok(GitOutcome::Done));
    assert_eq!(
        changes(&repo.root).unwrap().upstream.as_deref(),
        Some("origin/main")
    );

    repo.git(&[
        "clone",
        "-q",
        bare.to_str().unwrap(),
        other.to_str().unwrap(),
    ]);
    let far = |args: &[&str]| {
        let mut all = vec!["-C", other.to_str().unwrap()];
        all.extend(["-c", "user.name=T", "-c", "user.email=t@example.invalid"]);
        all.extend(args);
        repo.git(&all)
    };
    far(&["commit", "-q", "--allow-empty", "-m", "xa"]);
    far(&["push", "-q"]);
    assert_eq!(repo.act(GitAction::Fetch), Ok(GitOutcome::Done));
    let found = changes(&repo.root).unwrap();
    assert_eq!((found.ahead, found.behind), (0, 1));
    assert_eq!(repo.act(GitAction::Pull), Ok(GitOutcome::Done));
    assert_eq!(changes(&repo.root).unwrap().behind, 0);

    far(&["commit", "-q", "--allow-empty", "-m", "xa hơn"]);
    far(&["push", "-q"]);
    repo.commit("b.txt", "gần\n");
    repo.git(&["config", "remote.origin.push", "+refs/heads/*:refs/heads/*"]);
    let tip = far(&["rev-parse", "HEAD"]);
    assert!(repo.act(GitAction::Push).is_err());
    assert_eq!(
        far(&["ls-remote", "origin", "refs/heads/main"])
            .split('\t')
            .next(),
        Some(&*tip)
    );
}

#[test]
fn địa_chỉ_remote_và_lỗi_không_lộ_mật_khẩu_trong_url() {
    let repo = Repo::new();
    let address = ["https://user:", "hunter2", "@127.0.0.1:1/x.git"].concat();
    repo.git(&["remote", "add", "origin", &address]);
    let target = branches(&repo.root).unwrap().push_target.unwrap();
    assert_eq!(target.address, "https://127.0.0.1:1/x.git");
    let refused = repo.act(GitAction::Push).unwrap_err();
    assert!(!refused.contains("hunter2"), "{refused}");
    assert!(refused.contains("127.0.0.1"), "{refused}");
}
