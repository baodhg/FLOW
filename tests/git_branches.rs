#[path = "support/program.rs"]
mod program;

#[path = "support/interrupted_git.rs"]
mod interrupted_git;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

use flow_local::error::ErrorCode;
use flow_local::git_branches::{GitAction, GitOutcome, branches};
use flow_local::git_conflicts::{ConflictSide, Solution, conflict};
use flow_local::git_write::{Pending, Pick, Writer, changes};
use interrupted_git::git_interrupted_by;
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

    fn program(&self) -> String {
        let found = Command::new("/bin/sh")
            .args(["-c", "command -v git"])
            .output()
            .unwrap();
        String::from_utf8(found.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, path: &str, text: &str) {
        fs::write(self.root.join(path), text).unwrap();
        self.git(&["add", path]);
        self.git(&["commit", "-qm", text.trim_end()]);
    }

    fn text(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }

    fn resolve(&self, side: ConflictSide) -> Result<(), String> {
        let said = |error: flow_local::error::Error| error.to_string();
        let shown = conflict(&self.root, "a.txt").map_err(said)?;
        let writer = Writer::open(&self.root, &[]).unwrap();
        let done = writer.resolve("a.txt", &shown.revision, &Solution::Side { side });
        done.map(drop).map_err(said)
    }

    fn act(&self, action: GitAction) -> Result<GitOutcome, String> {
        self.attempt(action).map_err(|error| error.to_string())
    }

    fn attempt(&self, action: GitAction) -> flow_local::error::Result<GitOutcome> {
        let branch = changes(&self.root).unwrap().branch;
        let writer = Writer::open(&self.root, &[]).unwrap();
        writer.act(&action, branch.as_deref())
    }

    fn shown(&self) -> Vec<String> {
        let target = branches(&self.root).unwrap().push_target;
        target.map_or_else(Vec::new, |target| target.addresses)
    }

    fn seen(&self) -> (String, String) {
        let outgoing = branches(&self.root).unwrap().outgoing;
        outgoing.map_or_else(Default::default, |seen| (seen.branch, seen.commit))
    }

    fn push(&self) -> Result<GitOutcome, String> {
        self.act(self.pushing())
    }

    fn pushing(&self) -> GitAction {
        let (branch, commit) = self.seen();
        let to = self.shown();
        GitAction::Push { branch, commit, to }
    }

    fn sync(&self) -> Result<GitOutcome, String> {
        self.act(self.syncing())
    }

    fn syncing(&self) -> GitAction {
        let (branch, commit) = self.seen();
        let to = self.shown();
        GitAction::Sync { branch, commit, to }
    }

    fn merge(&self, branch: &str) -> GitAction {
        GitAction::Merge {
            branch: branch.to_owned(),
            commit: self.git(&["rev-parse", branch]),
        }
    }

    fn rebase(&self, onto: &str) -> GitAction {
        GitAction::Rebase {
            onto: onto.to_owned(),
            commit: self.git(&["rev-parse", onto]),
        }
    }

    fn bare(&self, name: &str) -> String {
        let place = self.dir.path().canonicalize().unwrap().join(name);
        let place = place.to_str().unwrap().to_owned();
        self.git(&["init", "-q", "--bare", "-b", "main", &place]);
        place
    }

    fn tip(&self, bare: &str, branch: &str) -> String {
        let name = format!("refs/heads/{branch}");
        self.git(&["-C", bare, "for-each-ref", "--format=%(objectname)", &name])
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
    let merge = || repo.merge("bên");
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
        seen: changes(&repo.root).unwrap().stamps.remove("a.txt"),
        lines: None,
    };
    let marked = writer.stage(std::slice::from_ref(&pick)).unwrap_err();
    assert!(marked.to_string().contains("conflict markers"));
    assert_eq!(repo.act(GitAction::Abort), Ok(GitOutcome::Done));
    assert_eq!(repo.text("a.txt"), "chính\n");

    assert_eq!(repo.act(merge()), Ok(GitOutcome::Conflicted));
    repo.resolve(ConflictSide::Incoming).unwrap();
    assert_eq!(repo.text("a.txt"), "bên\n");
    assert_eq!(repo.act(GitAction::Continue), Ok(GitOutcome::Done));
    assert_eq!(changes(&repo.root).unwrap().pending, None);
    assert_eq!(repo.git(&["rev-list", "--count", "--merges", "HEAD"]), "1");
}

#[test]
fn xung_đột_sửa_và_xoá_thì_chọn_bản_đã_xoá_là_xoá_tệp() {
    let repo = Repo::new();
    repo.git(&["switch", "-qc", "bên"]);
    repo.commit("a.txt", "bên\n");
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["rm", "-q", "a.txt"]);
    repo.git(&["commit", "-qm", "xoá"]);
    let merge = || repo.merge("bên");
    assert_eq!(repo.act(merge()), Ok(GitOutcome::Conflicted));
    repo.resolve(ConflictSide::Current).unwrap();
    assert!(!repo.root.join("a.txt").exists());
    assert!(changes(&repo.root).unwrap().conflicts.is_empty());
    assert!(repo.resolve(ConflictSide::Current).is_err());
    assert_eq!(repo.act(GitAction::Abort), Ok(GitOutcome::Done));

    assert_eq!(repo.act(merge()), Ok(GitOutcome::Conflicted));
    repo.resolve(ConflictSide::Incoming).unwrap();
    assert_eq!(repo.text("a.txt"), "bên\n");
    assert_eq!(repo.act(GitAction::Continue), Ok(GitOutcome::Done));
}

#[test]
fn rebase_xung_đột_thì_sửa_stage_và_tiếp_tục() {
    let repo = Repo::new();
    repo.diverged();
    let rebase = repo.rebase("bên");
    assert_eq!(repo.act(rebase), Ok(GitOutcome::Conflicted));
    let found = changes(&repo.root).unwrap();
    assert_eq!((found.branch, found.pending), (None, Some(Pending::Rebase)));
    fs::write(repo.root.join("a.txt"), "cả hai\n").unwrap();
    let pick = Pick {
        path: "a.txt".to_owned(),
        old_path: None,
        seen: changes(&repo.root).unwrap().stamps.remove("a.txt"),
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
fn bỏ_qua_commit_đang_dở_khi_kết_quả_rỗng_và_khi_còn_xung_đột() {
    let repo = Repo::new();
    assert!(repo.act(GitAction::Skip).is_err());
    repo.diverged();
    let other = repo.git(&["rev-parse", "bên"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let pick = GitAction::CherryPick {
        commit: other.clone(),
    };
    assert_eq!(repo.act(pick.clone()), Ok(GitOutcome::Conflicted));
    repo.resolve(ConflictSide::Current).unwrap();
    assert!(repo.act(GitAction::Continue).is_err());
    fs::write(repo.root.join("riêng.txt"), "riêng\n").unwrap();
    assert_eq!(repo.act(GitAction::Skip), Ok(GitOutcome::Done));
    assert_eq!(changes(&repo.root).unwrap().pending, None);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(repo.text("riêng.txt"), "riêng\n");

    assert_eq!(repo.act(pick), Ok(GitOutcome::Conflicted));
    assert_eq!(repo.act(GitAction::Skip), Ok(GitOutcome::Done));
    assert_eq!(repo.text("a.txt"), "chính\n");

    repo.commit("a.txt", "sau\n");
    let revert = GitAction::Revert { commit: head };
    assert_eq!(repo.act(revert), Ok(GitOutcome::Conflicted));
    repo.resolve(ConflictSide::Current).unwrap();
    assert_eq!(repo.act(GitAction::Skip), Ok(GitOutcome::Done));
    assert_eq!(changes(&repo.root).unwrap().pending, None);
    assert_eq!(repo.text("a.txt"), "sau\n");

    let merge = repo.merge("bên");
    assert_eq!(repo.act(merge), Ok(GitOutcome::Conflicted));
    let refused = repo.act(GitAction::Skip).unwrap_err();
    assert!(refused.contains("no commit to skip"), "{refused}");
    assert_eq!(changes(&repo.root).unwrap().pending, Some(Pending::Merge));
}

#[test]
fn bỏ_qua_khi_rebase_thì_dừng_ở_commit_xung_đột_kế_tiếp() {
    let repo = Repo::new();
    repo.diverged();
    repo.commit("a.txt", "chính hai\n");
    repo.commit("b.txt", "b\n");
    let rebase = repo.rebase("bên");
    assert_eq!(repo.act(rebase), Ok(GitOutcome::Conflicted));
    assert_eq!(repo.act(GitAction::Skip), Ok(GitOutcome::Conflicted));
    assert_eq!(repo.act(GitAction::Skip), Ok(GitOutcome::Done));
    assert_eq!(repo.git(&["branch", "--show-current"]), "main");
    assert_eq!(repo.text("a.txt"), "bên\n");
    assert_eq!(repo.text("b.txt"), "b\n");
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
fn xoá_nhánh_nêu_commit_sẽ_mất_và_khôi_phục_được() {
    let repo = Repo::new();
    let home = repo.dir.path().canonicalize().unwrap();
    let bare = home.join("remote.git");
    repo.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    repo.diverged();
    let tip = |name: &str| {
        let found = branches(&repo.root).unwrap().local;
        let found = found.into_iter().find(|item| item.name == name);
        found.map(|item| (item.commit, item.upstream))
    };
    let delete = |branch: &str, commit: &str, loses_commits| GitAction::DeleteBranch {
        branch: branch.to_owned(),
        commit: commit.to_owned(),
        loses_commits,
    };
    let (commit, _) = tip("bên").unwrap();
    assert_eq!(
        repo.act(delete("bên", &commit, false)),
        Ok(GitOutcome::LosesCommits(1))
    );
    assert!(tip("bên").is_some());
    repo.git(&["push", "-qu", "origin", "bên"]);
    let stale = repo.git(&["rev-parse", "main"]);
    assert!(repo.act(delete("bên", &stale, true)).is_err());
    assert_eq!(
        repo.act(delete("bên", &commit, false)),
        Ok(GitOutcome::Done)
    );
    assert_eq!(tip("bên"), None);
    let restore = GitAction::RestoreBranch {
        branch: "bên".to_owned(),
        commit: commit.clone(),
        upstream: Some("origin/bên".to_owned()),
    };
    assert_eq!(repo.act(restore.clone()), Ok(GitOutcome::Done));
    assert_eq!(
        tip("bên"),
        Some((commit.clone(), Some("origin/bên".to_owned())))
    );
    assert!(repo.act(restore).is_err());

    assert!(repo.act(delete("main", &stale, true)).is_err());
    let tree = home.join("cây");
    repo.git(&["worktree", "add", "-q", tree.to_str().unwrap(), "bên"]);
    assert!(repo.act(delete("bên", &commit, true)).is_err());
    assert!(tip("bên").is_some());
}

#[test]
fn xoá_stash_rồi_khôi_phục_đúng_tên_và_nội_dung() {
    let repo = Repo::new();
    for text in ["đầu", "sau"] {
        fs::write(repo.root.join("a.txt"), text).unwrap();
        let message = text.to_owned();
        repo.act(GitAction::Stash { message }).unwrap();
    }
    let first = branches(&repo.root).unwrap().stashes.remove(1);
    let commit = || first.commit.clone();
    let drop = GitAction::DropStash { commit: commit() };
    assert_eq!(repo.act(drop.clone()), Ok(GitOutcome::Done));
    let left = branches(&repo.root).unwrap().stashes;
    assert_eq!(left.len(), 1);
    assert!(left[0].message.contains("sau"));
    assert!(repo.act(drop).is_err());
    let restore = GitAction::RestoreStash {
        commit: commit(),
        message: first.message.clone(),
    };
    assert_eq!(repo.act(restore.clone()), Ok(GitOutcome::Done));
    assert!(repo.act(restore).is_err());
    let back = branches(&repo.root).unwrap().stashes.remove(0);
    assert_eq!(
        (&back.commit, &back.message),
        (&first.commit, &first.message)
    );
    repo.act(GitAction::Unstash { commit: commit() }).unwrap();
    assert_eq!(repo.text("a.txt"), "đầu");
    let head = repo.git(&["rev-parse", "HEAD"]);
    let fake = GitAction::RestoreStash {
        commit: head,
        message: "giả".to_owned(),
    };
    assert!(repo.act(fake).is_err());
}

#[test]
fn push_fetch_pull_qua_remote_và_không_bao_giờ_ghi_đè_lịch_sử() {
    let repo = Repo::new();
    assert!(repo.push().unwrap_err().contains("no remote"));
    let home = repo.dir.path().canonicalize().unwrap();
    let bare = home.join("remote.git");
    let other = home.join("other");
    repo.git(&["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    let target = branches(&repo.root).unwrap().push_target.unwrap();
    assert_eq!(target.addresses, [bare.to_str().unwrap()]);
    assert_eq!(repo.push(), Ok(GitOutcome::Done));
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
    assert!(repo.push().is_err());
    assert_eq!(
        far(&["ls-remote", "origin", "refs/heads/main"])
            .split('\t')
            .next(),
        Some(&*tip)
    );
}

#[test]
fn sync_kéo_rồi_đẩy_và_dừng_lại_khi_xung_đột() {
    let repo = Repo::new();
    let home = repo.dir.path().canonicalize().unwrap();
    let [bare, other] = ["remote.git", "other"].map(|name| home.join(name));
    let [bare, other] = [&bare, &other].map(|path| path.to_str().unwrap());
    repo.git(&["init", "-q", "--bare", "-b", "main", bare]);
    repo.git(&["remote", "add", "origin", bare]);
    repo.push().unwrap();
    repo.git(&["clone", "-q", bare, other]);
    let from_other = |path: &str, text: &str| {
        fs::write(PathBuf::from(other).join(path), text).unwrap();
        let name = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
        repo.git(&["-C", other, "add", "."]);
        repo.git(&[&["-C", other], &name[..], &["commit", "-qm", text]].concat());
        repo.git(&["-C", other, "push", "-q"]);
    };
    let remote_tip = || repo.git(&["-C", bare, "rev-parse", "main"]);
    let head = || repo.git(&["rev-parse", "HEAD"]);
    let writer = Writer::open(&repo.root, &[]).unwrap();

    repo.commit("b.txt", "gần\n");
    assert!(!writer.sync_changes_files("main").unwrap());
    assert_eq!(repo.sync(), Ok(GitOutcome::Done));
    assert_eq!(remote_tip(), head());

    repo.git(&["-C", other, "pull", "-q"]);
    from_other("c.txt", "xa\n");
    repo.commit("b.txt", "gần hai\n");
    assert!(writer.sync_changes_files("main").unwrap());
    assert_eq!(repo.sync(), Ok(GitOutcome::Done));
    assert_eq!(repo.text("c.txt"), "xa\n");
    assert_eq!(remote_tip(), head());

    repo.git(&["-C", other, "pull", "-q"]);
    from_other("a.txt", "xa\n");
    let far = remote_tip();
    repo.commit("a.txt", "gần\n");
    assert_eq!(repo.sync(), Ok(GitOutcome::Conflicted));
    assert_eq!(remote_tip(), far);
}

#[test]
fn địa_chỉ_remote_và_lỗi_không_lộ_mật_khẩu_trong_url() {
    let repo = Repo::new();
    let address = ["https://user:", "hunter2", "@127.0.0.1:1/x.git"].concat();
    repo.git(&["remote", "add", "origin", &address]);
    let target = branches(&repo.root).unwrap().push_target.unwrap();
    assert_eq!(target.addresses, ["https://127.0.0.1:1/x.git"]);
    assert_eq!(target.fetch_address, "https://127.0.0.1:1/x.git");
    let refused = repo.push().unwrap_err();
    assert!(!refused.contains("hunter2"), "{refused}");
    assert!(refused.contains("127.0.0.1"), "{refused}");
}

#[test]
fn nhánh_theo_dõi_main_thì_push_vào_nhánh_cùng_tên_và_main_giữ_nguyên() {
    let repo = Repo::new();
    let bare = repo.bare("remote.git");
    repo.git(&["remote", "add", "origin", &bare]);
    repo.push().unwrap();
    let main = repo.tip(&bare, "main");
    repo.git(&["switch", "-q", "--create", "feat/x", "origin/main"]);
    repo.commit("b.txt", "mới\n");
    assert_eq!(
        changes(&repo.root).unwrap().upstream.as_deref(),
        Some("origin/main")
    );
    assert_eq!(repo.push(), Ok(GitOutcome::Done));
    assert_eq!(repo.tip(&bare, "main"), main);
    assert_eq!(
        repo.tip(&bare, "feat/x"),
        repo.git(&["rev-parse", "feat/x"])
    );
    assert_eq!(
        changes(&repo.root).unwrap().upstream.as_deref(),
        Some("origin/feat/x")
    );
}

#[test]
fn remote_nhiều_nơi_nhận_thì_nêu_đủ_và_tách_địa_chỉ_fetch() {
    let repo = Repo::new();
    let [from, one, two] = ["from.git", "one.git", "two.git"].map(|name| repo.bare(name));
    repo.git(&["remote", "add", "origin", &from]);
    for place in [&one, &two] {
        repo.git(&["remote", "set-url", "--add", "--push", "origin", place]);
    }
    let target = branches(&repo.root).unwrap().push_target.unwrap();
    assert_eq!(target.addresses, [&*one, &*two]);
    assert_eq!(target.fetch_address, from);
    assert_eq!(repo.push(), Ok(GitOutcome::Done));
    let head = repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(repo.tip(&one, "main"), head);
    assert_eq!(repo.tip(&two, "main"), head);
    assert_eq!(repo.tip(&from, "main"), "");
}

#[test]
fn nơi_nhận_đổi_sau_khi_hiện_thì_push_và_sync_bị_từ_chối() {
    let repo = Repo::new();
    let [one, two] = ["one.git", "two.git"].map(|name| repo.bare(name));
    repo.git(&["remote", "add", "origin", &one]);
    let shown = repo.shown();
    let (branch, commit) = repo.seen();
    for place in [&one, &two] {
        repo.git(&["remote", "set-url", "--add", "--push", "origin", place]);
    }
    for action in [
        GitAction::Push {
            branch: branch.clone(),
            commit: commit.clone(),
            to: shown.clone(),
        },
        GitAction::Sync {
            branch,
            commit,
            to: shown,
        },
    ] {
        let refused = repo.act(action).unwrap_err();
        assert!(
            refused.contains("the push destination changed"),
            "{refused}"
        );
    }
    assert_eq!(repo.tip(&one, "main") + &repo.tip(&two, "main"), "");
}

#[test]
fn nơi_nhận_theo_cấu_hình_git_của_người_dùng() {
    let repo = Repo::new();
    let real = repo.bare("real.git");
    let config = repo.dir.path().join("personal");
    fs::write(
        &config,
        format!("[url \"{real}\"]\n\tpushInsteadOf = https://example.invalid/x.git\n"),
    )
    .unwrap();
    repo.git(&["remote", "add", "origin", "https://example.invalid/x.git"]);
    let environment = [("GIT_CONFIG_GLOBAL", config.to_str().unwrap())];
    let writer = Writer::open(&repo.root, &environment).unwrap();
    let push = |to: &str| {
        let to = vec![to.to_owned()];
        let (branch, commit) = repo.seen();
        writer.act(&GitAction::Push { branch, commit, to }, Some("main"))
    };
    assert!(push("https://example.invalid/x.git").is_err());
    assert_eq!(push(&real).unwrap(), GitOutcome::Done);
    assert_eq!(repo.tip(&real, "main"), repo.git(&["rev-parse", "HEAD"]));
}

#[test]
fn sync_kéo_xong_mà_đẩy_hỏng_thì_nói_rõ_phần_đã_xong() {
    let repo = Repo::new();
    let bare = repo.bare("remote.git");
    repo.git(&["remote", "add", "origin", &bare]);
    repo.git(&["switch", "-qc", "việc"]);
    repo.push().unwrap();
    repo.git(&["switch", "-qc", "xa"]);
    repo.commit("c.txt", "xa\n");
    repo.git(&["-C", &bare, "fetch", "-q", "../repo", "xa:việc"]);
    repo.git(&["switch", "-q", "việc"]);
    repo.commit("b.txt", "gần\n");
    refuse(&bare);
    let error = repo.attempt(repo.syncing()).unwrap_err();
    assert_eq!(error.code, ErrorCode::PartlyDone);
    let refused = error.to_string();
    assert!(
        refused.starts_with("the pull is done, but the push is not: "),
        "{refused}"
    );
    assert!(refused.contains("không nhận"), "{refused}");
    assert_eq!(repo.text("c.txt"), "xa\n");
    let error = repo.attempt(repo.syncing()).unwrap_err();
    assert_ne!(error.code, ErrorCode::PartlyDone);
    let refused = error.to_string();
    assert!(!refused.contains("the pull is done"), "{refused}");
}

#[test]
fn một_nơi_nhận_còn_nơi_kia_từ_chối_thì_nói_rõ_commit_đã_ra_ngoài() {
    let repo = Repo::new();
    let [first, second] = ["một.git", "hai.git"].map(|name| repo.bare(name));
    repo.git(&["remote", "add", "origin", &first]);
    for place in [&first, &second] {
        repo.git(&["remote", "set-url", "--add", "--push", "origin", place]);
    }
    repo.git(&["switch", "-qc", "việc"]);
    refuse(&second);
    let error = repo.attempt(repo.pushing()).unwrap_err();
    assert_eq!(error.code, ErrorCode::PartlyDone);
    let refused = error.to_string();
    assert!(
        refused.starts_with("at least one address has the commits"),
        "{refused}"
    );
    assert_eq!(repo.tip(&first, "việc"), repo.git(&["rev-parse", "HEAD"]));
    refuse(&first);
    repo.commit("b.txt", "nữa\n");
    let error = repo.attempt(repo.pushing()).unwrap_err();
    assert_ne!(error.code, ErrorCode::PartlyDone);
    let refused = error.to_string();
    assert!(!refused.contains("has the commits"), "{refused}");
}

#[test]
fn sync_kéo_xong_và_một_nơi_đã_nhận_thì_không_nói_là_chưa_đẩy() {
    let repo = Repo::new();
    let [first, second] = ["một.git", "hai.git"].map(|name| repo.bare(name));
    repo.git(&["remote", "add", "origin", &first]);
    repo.git(&["switch", "-qc", "việc"]);
    repo.push().unwrap();
    for place in [&first, &second] {
        repo.git(&["remote", "set-url", "--add", "--push", "origin", place]);
    }
    repo.git(&["switch", "-qc", "xa"]);
    repo.commit("c.txt", "xa\n");
    repo.git(&["-C", &first, "fetch", "-q", "../repo", "xa:việc"]);
    repo.git(&["switch", "-q", "việc"]);
    repo.commit("b.txt", "gần\n");
    refuse(&second);
    let error = repo.attempt(repo.syncing()).unwrap_err();
    assert_eq!(error.code, ErrorCode::PartlyDone);
    let said = error.to_string();
    assert!(
        said.starts_with("the pull is done; at least one address has the commits"),
        "{said}"
    );
}

fn cut_off(bare: &str, hook: &str, script: &str) {
    let hook = PathBuf::from(bare).join("hooks").join(hook);
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, format!("#!/bin/sh\n{script}\nkill -9 $PPID\n")).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
}

const LANDED: &str = "[ \"$1\" = committed ] || exit 0";

#[test]
fn đứt_kết_nối_sau_khi_remote_đã_nhận_thì_hỏi_lại_và_nói_là_đã_có_commit() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    assert!(!subjects(&repo).is_empty());
    cut_off(&bare, "reference-transaction", LANDED);
    let error = repo.attempt(repo.pushing()).unwrap_err();
    assert_eq!(repo.tip(&bare, "việc"), repo.git(&["rev-parse", "HEAD"]));
    let said = error.to_string();
    assert!(
        said.starts_with("the remote has the commits, but the push did not finish"),
        "{said}"
    );
    assert!(subjects(&repo).is_empty());
    assert_eq!(
        changes(&repo.root).unwrap().upstream.as_deref(),
        Some("origin/việc")
    );
    assert_eq!(error.code, ErrorCode::PartlyDone);
}

#[test]
fn đứt_kết_nối_trước_khi_remote_nhận_thì_hỏi_lại_và_giữ_lỗi_gốc() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    cut_off(&bare, "pre-receive", "");
    let error = repo.attempt(repo.pushing()).unwrap_err();
    assert_eq!(error.code, ErrorCode::WorkspaceUnreadable);
    let said = error.to_string();
    assert!(
        said.starts_with("the push did not finish, and the remote does not have the commits: "),
        "{said}"
    );
    assert!(!subjects(&repo).is_empty());
}

#[test]
fn đứt_kết_nối_và_không_hỏi_lại_được_thì_nói_là_chưa_biết() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    let gone = format!("{LANDED}\nmv '{bare}' '{bare}.gone'");
    cut_off(&bare, "reference-transaction", &gone);
    let error = repo.attempt(repo.pushing()).unwrap_err();
    assert_eq!(error.code, ErrorCode::OutcomeUnknown, "{error}");
}

#[test]
fn đứt_kết_nối_mà_nhánh_remote_đã_sang_commit_lạ_thì_nói_là_chưa_biết() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    let stranger = "export GIT_AUTHOR_NAME=x GIT_AUTHOR_EMAIL=x@example.invalid GIT_COMMITTER_NAME=x GIT_COMMITTER_EMAIL=x@example.invalid\nmade=$(git commit-tree -m x -p refs/heads/việc 'refs/heads/việc^{tree}')\nprintf '%s\\n' \"$made\" > refs/heads/việc";
    cut_off(
        &bare,
        "reference-transaction",
        &format!("{LANDED}\n{stranger}"),
    );
    let error = repo.attempt(repo.pushing()).unwrap_err();
    assert_ne!(repo.tip(&bare, "việc"), repo.git(&["rev-parse", "HEAD"]));
    assert_eq!(error.code, ErrorCode::OutcomeUnknown, "{error}");
}

#[test]
fn remote_đã_trả_lời_từ_chối_thì_không_hỏi_lại() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    let hook = PathBuf::from(&bare).join("hooks/pre-receive");
    refuse(&bare);
    let gone = format!("#!/bin/sh\nmv '{bare}' '{bare}.gone'\nexit 1\n");
    fs::write(&hook, gone).unwrap();
    let error = repo.attempt(repo.pushing()).unwrap_err();
    assert_eq!(error.code, ErrorCode::WorkspaceUnreadable, "{error}");
}

fn refuse(bare: &str) {
    let hook = PathBuf::from(bare).join("hooks/pre-receive");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\necho không nhận >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
}

fn on_branch(repo: &Repo) -> String {
    let bare = repo.bare("remote.git");
    repo.git(&["remote", "add", "origin", &bare]);
    repo.git(&["switch", "-qc", "việc"]);
    bare
}

fn subjects(repo: &Repo) -> Vec<String> {
    let outgoing = branches(&repo.root).unwrap().outgoing.unwrap();
    outgoing
        .commits
        .into_iter()
        .map(|one| one.subject)
        .collect()
}

#[test]
fn agent_commit_thêm_sau_khi_đã_thấy_thì_push_chỉ_gửi_phần_đã_thấy() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    repo.commit("b.txt", "đã thấy\n");
    let (branch, commit) = repo.seen();
    assert_eq!(subjects(&repo), ["đã thấy", "một"]);
    repo.commit("c.txt", "mới\n");
    let to = repo.shown();
    let push = GitAction::Push {
        branch,
        commit: commit.clone(),
        to,
    };
    assert_eq!(repo.act(push), Ok(GitOutcome::Done));
    assert_eq!(repo.tip(&bare, "việc"), commit);
    assert_eq!(subjects(&repo), ["mới"]);
    let upstream = changes(&repo.root).unwrap().upstream;
    assert_eq!(upstream.as_deref(), Some("origin/việc"));
    assert_eq!(repo.push(), Ok(GitOutcome::Done));
    assert!(subjects(&repo).is_empty());
}

#[test]
fn cây_đổi_sang_nhánh_khác_thì_push_vẫn_gửi_nhánh_đã_chọn() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    repo.commit("b.txt", "đã thấy\n");
    let (branch, commit) = repo.seen();
    let to = repo.shown();
    repo.git(&["switch", "-qc", "khác"]);
    repo.commit("c.txt", "khác\n");
    let push = GitAction::Push {
        branch,
        commit: commit.clone(),
        to,
    };
    assert_eq!(repo.act(push), Ok(GitOutcome::Done));
    assert_eq!(repo.tip(&bare, "việc"), commit);
    assert_eq!(repo.tip(&bare, "khác"), "");
}

#[test]
fn lịch_sử_bị_viết_lại_sau_khi_thấy_thì_push_và_sync_dừng_và_không_gửi_gì() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    repo.commit("b.txt", "đã thấy\n");
    let (branch, commit) = repo.seen();
    let to = repo.shown();
    repo.git(&["commit", "-q", "--amend", "-m", "viết lại"]);
    let push = GitAction::Push {
        branch: branch.clone(),
        commit: commit.clone(),
        to: to.clone(),
    };
    for action in [push, GitAction::Sync { branch, commit, to }] {
        let refused = repo.act(action).unwrap_err();
        assert!(refused.contains("is no longer on việc"), "{refused}");
    }
    assert_eq!(repo.tip(&bare, "việc"), "");
}

#[test]
fn sync_phải_pull_mà_có_commit_chưa_thấy_thì_dừng_trước_khi_push() {
    let repo = Repo::new();
    let bare = on_branch(&repo);
    repo.push().unwrap();
    repo.git(&["switch", "-qc", "xa"]);
    repo.commit("d.txt", "xa\n");
    repo.git(&["-C", &bare, "fetch", "-q", "../repo", "xa:việc"]);
    let far = repo.tip(&bare, "việc");
    repo.git(&["switch", "-q", "việc"]);
    repo.commit("b.txt", "đã thấy\n");
    let (branch, commit) = repo.seen();
    repo.commit("c.txt", "mới\n");
    let to = repo.shown();
    let sync = GitAction::Sync { branch, commit, to };
    assert_eq!(repo.act(sync), Ok(GitOutcome::NewCommits(1)));
    assert_eq!(repo.text("d.txt"), "xa\n");
    assert_eq!(repo.tip(&bare, "việc"), far);
    assert_eq!(repo.sync(), Ok(GitOutcome::Done));
    assert_eq!(repo.tip(&bare, "việc"), repo.git(&["rev-parse", "HEAD"]));
}

#[test]
fn danh_sách_sắp_push_đếm_phần_không_liệt_kê() {
    let repo = Repo::new();
    on_branch(&repo);
    for number in 0..105 {
        let message = number.to_string();
        repo.git(&["commit", "-q", "--allow-empty", "-m", &message]);
    }
    let outgoing = branches(&repo.root).unwrap().outgoing.unwrap();
    assert_eq!((outgoing.commits.len(), outgoing.omitted), (100, 6));
}

#[test]
fn nhánh_có_commit_mới_sau_khi_chọn_thì_chỉ_merge_phần_đã_thấy() {
    let repo = Repo::new();
    repo.git(&["switch", "-qc", "bên"]);
    repo.commit("b.txt", "đã thấy\n");
    let merge = repo.merge("bên");
    let seen = repo.git(&["rev-parse", "bên"]);
    repo.commit("c.txt", "agent làm dở\n");
    repo.git(&["switch", "-q", "main"]);
    repo.commit("a.txt", "chính\n");

    assert_eq!(repo.act(merge), Ok(GitOutcome::NewCommits(1)));
    assert_eq!(repo.git(&["rev-parse", "HEAD^2"]), seen);
    assert!(!repo.root.join("c.txt").exists());
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]),
        "Merge branch 'bên'"
    );

    assert_eq!(repo.act(repo.merge("bên")), Ok(GitOutcome::Done));
    assert_eq!(repo.text("c.txt"), "agent làm dở\n");
}

#[test]
fn nhánh_remote_nhích_thì_merge_vẫn_gọi_đúng_tên_nhánh() {
    let repo = Repo::new();
    let seen = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["switch", "-qc", "xa"]);
    repo.commit("b.txt", "đã thấy\n");
    let shown = repo.git(&["rev-parse", "HEAD"]);
    repo.commit("c.txt", "mới\n");
    repo.git(&["update-ref", "refs/remotes/origin/xa", "HEAD"]);
    repo.git(&["switch", "-qc", "đích", &seen]);
    repo.commit("a.txt", "đích\n");
    let merge = GitAction::Merge {
        branch: "origin/xa".to_owned(),
        commit: shown,
    };
    assert_eq!(repo.act(merge), Ok(GitOutcome::NewCommits(1)));
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]),
        "Merge remote-tracking branch 'origin/xa' into đích"
    );
}

#[test]
fn nhánh_có_commit_mới_sau_khi_chọn_thì_chỉ_rebase_lên_phần_đã_thấy() {
    let repo = Repo::new();
    repo.git(&["switch", "-qc", "bên"]);
    repo.commit("b.txt", "đã thấy\n");
    let rebase = repo.rebase("bên");
    let seen = repo.git(&["rev-parse", "bên"]);
    repo.commit("c.txt", "agent làm dở\n");
    repo.git(&["switch", "-q", "main"]);
    repo.commit("a.txt", "chính\n");

    assert_eq!(repo.act(rebase), Ok(GitOutcome::NewCommits(1)));
    assert_eq!(repo.git(&["rev-parse", "HEAD^"]), seen);
    assert_eq!(repo.git(&["branch", "--show-current"]), "main");
}

#[test]
fn nhánh_bị_viết_lại_sau_khi_chọn_thì_không_merge_hay_rebase() {
    let repo = Repo::new();
    repo.git(&["switch", "-qc", "bên"]);
    repo.commit("b.txt", "đã thấy\n");
    let picked = [repo.merge("bên"), repo.rebase("bên")];
    repo.git(&["commit", "-q", "--amend", "-m", "viết lại"]);
    repo.git(&["switch", "-q", "main"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    for action in picked {
        let refused = repo.act(action).unwrap_err();
        assert!(refused.contains("history was rewritten"), "{refused}");
    }
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
}

#[test]
fn tag_trùng_tên_nhánh_thì_vẫn_merge_đúng_nhánh() {
    let repo = Repo::new();
    repo.git(&["tag", "bên"]);
    repo.git(&["switch", "-qc", "bên"]);
    repo.commit("b.txt", "bên\n");
    let commit = repo.git(&["rev-parse", "refs/heads/bên"]);
    repo.git(&["switch", "-q", "main"]);
    let merge = GitAction::Merge {
        branch: "bên".to_owned(),
        commit,
    };
    assert_eq!(repo.act(merge), Ok(GitOutcome::Done));
    assert_eq!(repo.text("b.txt"), "bên\n");
}

#[test]
fn agent_commit_đúng_lúc_merge_hay_rebase_bắt_đầu_thì_vẫn_chỉ_lấy_phần_đã_thấy() {
    for during in ["merge", "rebase"] {
        let repo = Repo::new();
        repo.diverged();
        let seen = repo.git(&["rev-parse", "bên"]);
        let newer = repo.git(&["commit-tree", "-p", &seen, "-m", "dở", "bên^{tree}"]);
        let action = match during {
            "merge" => repo.merge("bên"),
            _ => repo.rebase("bên"),
        };
        let agent = format!("{} update-ref refs/heads/bên {newer}", repo.program());
        let path = git_interrupted_by(repo.dir.path(), during, &agent);
        let environment = [("PATH", &*path)];
        let writer = Writer::open(&repo.root, &environment).unwrap();
        let done = writer.act(&action, Some("main")).unwrap();
        assert_eq!(done, GitOutcome::Conflicted, "{during}");
        let taken = match during {
            "merge" => repo.git(&["rev-parse", "MERGE_HEAD"]),
            _ => repo.git(&["rev-parse", "HEAD"]),
        };
        assert_eq!(taken, seen, "{during}");
        assert!(repo.text("a.txt").contains(" bên-0-g") || during == "rebase");
    }
}

#[test]
fn sync_có_rebase_bỏ_commit_trùng_vẫn_nhận_ra_commit_agent_vừa_thêm() {
    let repo = Repo::new();
    let bare = repo.bare("xa.git");
    repo.git(&["remote", "add", "origin", &bare]);
    repo.push().unwrap();
    repo.git(&["config", "pull.rebase", "true"]);
    repo.git(&["switch", "-qc", "khác"]);
    repo.commit("c.txt", "xa\n");
    repo.commit("b.txt", "trùng\n");
    repo.git(&["push", "-q", "origin", "khác:main"]);
    let sent = repo.tip(&bare, "main");
    repo.git(&["switch", "-q", "main"]);
    repo.commit("b.txt", "trùng\n");
    let (branch, commit) = repo.seen();
    let action = GitAction::Sync {
        branch,
        commit,
        to: repo.shown(),
    };
    let agent = format!("{} commit -q --allow-empty -m agent", repo.program());
    let path = git_interrupted_by(repo.dir.path(), "pull", &agent);
    let environment = [("PATH", &*path)];
    let writer = Writer::open(&repo.root, &environment).unwrap();
    let done = writer.act(&action, Some("main")).unwrap();
    assert_eq!(done, GitOutcome::NewCommits(1));
    assert_eq!(repo.tip(&bare, "main"), sent);
}

fn sync_while(rebase: &str, far: &str, agent: &str) -> (Repo, String, GitOutcome) {
    let repo = Repo::new();
    let bare = repo.bare("xa.git");
    repo.git(&["remote", "add", "origin", &bare]);
    repo.push().unwrap();
    repo.git(&["config", "pull.rebase", rebase]);
    repo.git(&["switch", "-qc", "khác"]);
    repo.commit(far, "xa\n");
    repo.git(&["push", "-q", "origin", "khác:main"]);
    repo.git(&["switch", "-q", "main"]);
    repo.commit("b.txt", "đã thấy\n");
    let agent = agent.replace("GIT", &repo.program());
    let path = git_interrupted_by(repo.dir.path(), "pull", &agent);
    let environment = [("PATH", &*path)];
    let writer = Writer::open(&repo.root, &environment).unwrap();
    let done = writer.act(&repo.syncing(), Some("main")).unwrap();
    (repo, bare, done)
}

#[test]
fn agent_amend_hoặc_gộp_kèm_sửa_trong_lúc_sync_thì_không_push_phần_chưa_thấy() {
    let amend = "GIT add -A; GIT commit -q --amend --no-edit";
    let merge = "GIT fetch -q origin; GIT merge -q --no-ff --no-commit origin/main; echo lạ > e.txt; GIT add e.txt; GIT commit -qm gộp";
    let content = format!("echo lạ > e.txt; {amend}");
    let mode = format!("chmod +x b.txt; {amend}");
    let message = "GIT commit -q --amend -m 'đã thấy' -m 'thêm lời'".to_owned();
    for (rebase, agent) in [
        ("true", &content),
        ("false", &content),
        ("true", &mode),
        ("true", &message),
        ("false", &merge.to_owned()),
    ] {
        let (repo, bare, done) = sync_while(rebase, "c.txt", agent);
        assert_eq!(done, GitOutcome::NewCommits(1), "{rebase} {agent}");
        assert_eq!(repo.tip(&bare, "main"), repo.git(&["rev-parse", "khác"]));
        assert_eq!(repo.sync(), Ok(GitOutcome::Done));
        assert_eq!(repo.tip(&bare, "main"), repo.git(&["rev-parse", "HEAD"]));
    }
}

#[test]
fn sync_viết_lại_hay_gộp_sạch_commit_đã_thấy_thì_push_luôn() {
    for rebase in ["true", "false"] {
        let (repo, bare, done) = sync_while(rebase, "c.txt", ":");
        assert_eq!(done, GitOutcome::Done, "{rebase}");
        assert_eq!(repo.tip(&bare, "main"), repo.git(&["rev-parse", "HEAD"]));
        assert_eq!(repo.text("c.txt"), "xa\n");
    }
}
