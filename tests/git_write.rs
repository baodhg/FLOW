use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

use flow_local::git::DiffReport;
use flow_local::git_write::{Lines, Pending, Pick, Writer, changes, changes_revision};
use tempfile::TempDir;

struct Repo {
    _dir: TempDir,
    root: PathBuf,
}

const BASE: &str = "một\nhai\nba\nbốn\nnăm\n";

impl Repo {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().canonicalize().unwrap().join("repo");
        fs::create_dir(&root).unwrap();
        let repo = Self { _dir: dir, root };
        repo.git(&["init", "-qb", "main"]);
        repo.git(&["config", "user.name", "Test"]);
        repo.git(&["config", "user.email", "test@example.invalid"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        repo.write("a.txt", BASE);
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "base"]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let done = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(done.status.success(), "{args:?} {done:?}");
        String::from_utf8(done.stdout).unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn text(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }

    fn staged(&self, path: &str) -> String {
        self.git(&["show", &format!(":{path}")])
    }

    fn writer(&self) -> Writer<'static> {
        Writer::open(&self.root, &[]).unwrap()
    }
}

fn whole(path: &str) -> Pick {
    Pick {
        path: path.to_owned(),
        old_path: None,
        lines: None,
    }
}

fn lines(path: &str, removed: &[(usize, &str)], added: &[(usize, &str)]) -> Pick {
    let own = |side: &[(usize, &str)]| {
        let owned = side.iter().map(|(line, text)| (*line, (*text).to_owned()));
        owned.collect::<BTreeSet<_>>()
    };
    Pick {
        path: path.to_owned(),
        old_path: None,
        lines: Some(Lines {
            removed: own(removed),
            added: own(added),
        }),
    }
}

fn paths(report: &DiffReport) -> Vec<&str> {
    report.files.iter().map(|file| file.path.as_str()).collect()
}

#[test]
fn mã_thay_đổi_khác_đi_khi_sửa_tệp_stage_commit_và_giữ_nguyên_khi_không_có_gì_đổi() {
    let repo = Repo::new();
    let read = || changes_revision(&repo.root).unwrap();
    let mut seen = vec![read()];
    assert_eq!(read(), seen[0]);
    let steps: [&dyn Fn(); 7] = [
        &|| repo.write("a.txt", "một\nhai\n"),
        &|| repo.write("a.txt", "một\nhai lần nữa\n"),
        &|| drop(repo.git(&["add", "a.txt"])),
        &|| repo.write("thư mục/mới.txt", "mới\n"),
        &|| repo.write("thư mục/mới.txt", "mới, dài hơn\n"),
        &|| drop(repo.git(&["commit", "-qm", "hai"])),
        &|| drop(repo.git(&["switch", "-qc", "khác"])),
    ];
    for step in steps {
        step();
        let now = read();
        assert!(!seen.contains(&now));
        assert_eq!(read(), now);
        seen.push(now);
    }
}

#[test]
fn stage_và_bỏ_stage_cả_tệp_gồm_tệp_mới_và_tệp_bị_xoá() {
    let repo = Repo::new();
    repo.write("gone.txt", "x\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "more"]);
    repo.write("a.txt", "khác\n");
    repo.write("mới/[a].txt", "n\n");
    fs::remove_file(repo.root.join("gone.txt")).unwrap();
    let picks = ["a.txt", "mới/[a].txt", "gone.txt"].map(whole);
    repo.writer().stage(&picks).unwrap();
    let found = changes(&repo.root).unwrap();
    assert_eq!(paths(&found.staged), ["a.txt", "gone.txt", "mới/[a].txt"]);
    assert!(found.unstaged.files.is_empty());
    repo.writer().unstage(&picks).unwrap();
    let found = changes(&repo.root).unwrap();
    assert!(found.staged.files.is_empty());
    assert_eq!(paths(&found.unstaged), ["a.txt", "gone.txt", "mới/[a].txt"]);
}

#[test]
fn stage_riêng_dòng_của_một_agent_khi_hai_agent_sửa_xen_kẽ() {
    let repo = Repo::new();
    repo.write("a.txt", "một\nHAI\nBA\nbốn\nnăm\nsáu\n");
    let mine = lines("a.txt", &[(2, "hai")], &[(2, "HAI"), (6, "sáu")]);
    repo.writer().stage(std::slice::from_ref(&mine)).unwrap();
    assert_eq!(repo.staged("a.txt"), "một\nHAI\nba\nbốn\nnăm\nsáu\n");
    assert_eq!(repo.text("a.txt"), "một\nHAI\nBA\nbốn\nnăm\nsáu\n");

    let back = lines("a.txt", &[], &[(6, "sáu")]);
    repo.writer().unstage(&[back]).unwrap();
    assert_eq!(repo.staged("a.txt"), "một\nHAI\nba\nbốn\nnăm\n");

    let other = lines("a.txt", &[(3, "ba")], &[(3, "BA")]);
    repo.writer().stage(&[other]).unwrap();
    assert_eq!(repo.staged("a.txt"), "một\nHAI\nBA\nbốn\nnăm\n");
}

#[test]
fn chọn_dòng_ở_nhiều_khối_tệp_mới_tệp_xoá_và_tệp_thiếu_xuống_dòng_cuối() {
    let repo = Repo::new();
    let long: String = (1..=40).map(|line| format!("{line}\n")).collect();
    repo.write("long.txt", &long);
    repo.write("end.txt", "a\nb");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "more"]);
    let changed = long
        .replace("\n3\n", "\n3\nx\ny\n")
        .replace("\n20\n", "\n")
        .replace("\n35\n", "\n35\nz\n");
    repo.write("long.txt", &changed);
    let picks = lines("long.txt", &[(20, "20")], &[(5, "y"), (37, "z")]);
    repo.writer().stage(&[picks]).unwrap();
    let expected = long
        .replace("\n3\n", "\n3\ny\n")
        .replace("\n20\n", "\n")
        .replace("\n35\n", "\n35\nz\n");
    assert_eq!(repo.staged("long.txt"), expected);

    repo.write("new.txt", "một\nhai\n");
    let picks = lines("new.txt", &[], &[(2, "hai")]);
    repo.writer().stage(&[picks]).unwrap();
    assert_eq!(repo.staged("new.txt"), "hai\n");

    fs::remove_file(repo.root.join("a.txt")).unwrap();
    let picks = lines("a.txt", &[(1, "một")], &[]);
    repo.writer().stage(&[picks]).unwrap();
    assert_eq!(repo.staged("a.txt"), "hai\nba\nbốn\nnăm\n");

    repo.write("thư mục/tệp mới.txt", "một\r\nhai\r\n");
    repo.writer()
        .stage(&[whole("thư mục/tệp mới.txt")])
        .unwrap();
    let picks = lines("thư mục/tệp mới.txt", &[], &[(1, "một")]);
    repo.writer().unstage(&[picks]).unwrap();
    assert_eq!(repo.staged("thư mục/tệp mới.txt"), "hai\r\n");

    repo.write("end.txt", "A\nb");
    let picks = lines("end.txt", &[(1, "a")], &[(1, "A")]);
    repo.writer().stage(&[picks]).unwrap();
    assert_eq!(repo.staged("end.txt"), "A\nb");
}

#[test]
fn dòng_không_còn_đúng_hoặc_đường_dẫn_ra_ngoài_thì_từ_chối_và_không_đổi_gì() {
    let repo = Repo::new();
    repo.write("a.txt", "một\nHAI\nba\nbốn\nnăm\n");
    let before = repo.git(&["write-tree"]);
    for wrong in [
        lines("a.txt", &[], &[(2, "khác")]),
        lines("a.txt", &[], &[(3, "HAI")]),
        lines("a.txt", &[], &[]),
        whole("../a.txt"),
        whole("/etc/hosts"),
        whole(".git/config"),
        whole(""),
    ] {
        assert!(repo.writer().stage(std::slice::from_ref(&wrong)).is_err());
        assert!(repo.writer().discard(&[wrong]).is_err());
    }
    std::os::unix::fs::symlink("/etc", repo.root.join("link")).unwrap();
    assert!(repo.writer().discard(&[whole("link/hosts")]).is_err());
    assert_eq!(repo.git(&["write-tree"]), before);
    assert_eq!(repo.text("a.txt"), "một\nHAI\nba\nbốn\nnăm\n");
}

#[test]
fn bỏ_thay_đổi_giữ_phần_đã_stage_và_hoàn_tác_được() {
    let repo = Repo::new();
    repo.write("a.txt", "MỘT\nhai\nba\nbốn\nnăm\n");
    repo.writer().stage(&[whole("a.txt")]).unwrap();
    repo.write("a.txt", "MỘT\nHAI\nBA\nbốn\nnăm\n");
    fs::write(repo.root.join("new.bin"), [0, 159, 146, 150]).unwrap();
    let executable = fs::Permissions::from_mode(0o755);
    fs::set_permissions(repo.root.join("new.bin"), executable).unwrap();

    let mine = lines("a.txt", &[(2, "hai")], &[(2, "HAI")]);
    let undo = repo.writer().discard(&[mine, whole("new.bin")]).unwrap();
    assert_eq!(repo.text("a.txt"), "MỘT\nhai\nBA\nbốn\nnăm\n");
    assert!(!repo.root.join("new.bin").exists());

    repo.writer().restore(&undo).unwrap();
    assert_eq!(repo.text("a.txt"), "MỘT\nHAI\nBA\nbốn\nnăm\n");
    let bytes = fs::read(repo.root.join("new.bin")).unwrap();
    assert_eq!(bytes, [0, 159, 146, 150]);
    let mode = fs::metadata(repo.root.join("new.bin")).unwrap();
    assert_eq!(mode.permissions().mode() & 0o777, 0o755);

    let undo = repo.writer().discard(&[whole("a.txt")]).unwrap();
    assert_eq!(repo.text("a.txt"), "MỘT\nhai\nba\nbốn\nnăm\n");
    repo.write("a.txt", "agent sửa tiếp\n");
    assert!(repo.writer().restore(&undo).is_err());
    assert_eq!(repo.text("a.txt"), "agent sửa tiếp\n");
}

#[test]
fn commit_đúng_phần_đã_xem_chạy_hook_và_từ_chối_khi_nội_dung_hoặc_nhánh_đổi() {
    let repo = Repo::new();
    repo.write("a.txt", "một\nHAI\nBA\nbốn\nnăm\n");
    let mine = lines("a.txt", &[(2, "hai")], &[(2, "HAI")]);
    repo.writer().stage(&[mine]).unwrap();
    let tree = changes(&repo.root).unwrap().staged_revision.unwrap();
    let commit = |branch, tree: &str| {
        repo.writer()
            .commit("feat: hai\n\nthân", branch, tree, &[], false)
    };
    assert!(
        repo.writer()
            .commit("  ", Some("main"), &tree, &[], false)
            .is_err()
    );
    assert!(commit(Some("khác"), &tree).is_err());
    assert!(commit(Some("main"), "0000").is_err());

    let hook = repo.root.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\necho hook nói không >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let refused = commit(Some("main"), &tree).unwrap_err();
    assert!(refused.to_string().contains("hook nói không"));
    fs::remove_file(hook).unwrap();

    let done = commit(Some("main"), &tree).unwrap();
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), done);
    assert_eq!(
        repo.git(&["show", "HEAD:a.txt"]),
        "một\nHAI\nba\nbốn\nnăm\n"
    );
    assert_eq!(
        repo.git(&["log", "-1", "--format=%B"]).trim(),
        "feat: hai\n\nthân"
    );
    let after = changes(&repo.root).unwrap();
    assert!(after.staged.files.is_empty());
    assert_eq!(paths(&after.unstaged), ["a.txt"]);
}

#[test]
fn commit_kèm_phần_được_chọn_chỉ_lấy_đúng_dòng_đó_và_vẫn_đối_chiếu_bản_đã_xem() {
    let repo = Repo::new();
    repo.write("a.txt", "một\nHAI\nBA\nbốn\nnăm\n");
    let shown = changes(&repo.root).unwrap().staged_revision.unwrap();
    let mine = [lines("a.txt", &[(2, "hai")], &[(2, "HAI")])];
    let commit = |tree: &str| {
        repo.writer()
            .commit("hai", Some("main"), tree, &mine, false)
    };
    assert!(commit("0000").is_err());
    assert!(changes(&repo.root).unwrap().staged.files.is_empty());
    commit(&shown).unwrap();
    assert_eq!(
        repo.git(&["show", "HEAD:a.txt"]),
        "một\nHAI\nba\nbốn\nnăm\n"
    );
    assert_eq!(repo.text("a.txt"), "một\nHAI\nBA\nbốn\nnăm\n");
}

#[test]
fn amend_sửa_commit_cuối_khi_chưa_push_và_giữ_nội_dung_cũ_nếu_để_trống() {
    let repo = Repo::new();
    let base = repo.git(&["rev-parse", "HEAD"]);
    let amend = |message: &str| {
        let shown = changes(&repo.root).unwrap().staged_revision.unwrap();
        let writer = repo.writer();
        writer.commit(message, Some("main"), &shown, &[], true)
    };
    let subject = || repo.git(&["log", "-1", "--format=%s"]).trim().to_owned();
    repo.write("b.txt", "b\n");
    repo.git(&["add", "b.txt"]);
    repo.git(&["commit", "-qm", "thêm b"]);
    repo.write("b.txt", "b sửa\n");
    repo.writer().stage(&[whole("b.txt")]).unwrap();
    amend("").unwrap();
    assert_eq!(subject(), "thêm b");
    assert_eq!(repo.git(&["show", "HEAD:b.txt"]), "b sửa\n");
    amend("đổi tên").unwrap();
    assert_eq!(subject(), "đổi tên");
    assert_eq!(repo.git(&["rev-parse", "HEAD~1"]), base);

    let tip = repo.git(&["rev-parse", "HEAD"]);
    assert!(!changes(&repo.root).unwrap().is_pushed);
    repo.git(&["update-ref", "refs/remotes/origin/main", tip.trim()]);
    assert!(changes(&repo.root).unwrap().is_pushed);
    let refused = amend("sau khi push").unwrap_err();
    assert!(refused.to_string().contains("already pushed"), "{refused}");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), tip);
}

#[test]
fn repo_chưa_có_commit_vẫn_stage_bỏ_stage_và_commit_được() {
    let repo = Repo::new();
    repo.git(&["switch", "-q", "--orphan", "trống"]);
    repo.write("b.txt", "b\n");
    repo.writer().stage(&[whole("b.txt")]).unwrap();
    repo.writer().unstage(&[whole("b.txt")]).unwrap();
    assert!(changes(&repo.root).unwrap().staged.files.is_empty());
    repo.writer().stage(&[whole("b.txt")]).unwrap();
    let found = changes(&repo.root).unwrap();
    assert_eq!((found.head, paths(&found.staged)), (None, vec!["b.txt"]));
    let tree = found.staged_revision.unwrap();
    repo.writer()
        .commit("đầu", Some("trống"), &tree, &[], false)
        .unwrap();
}

#[test]
fn nêu_xung_đột_việc_đang_dở_và_số_commit_lệch_với_remote() {
    let repo = Repo::new();
    repo.git(&["branch", "gốc"]);
    repo.git(&["branch", "-u", "gốc"]);
    repo.git(&["switch", "-qc", "bên"]);
    repo.write("a.txt", "bên\n");
    repo.git(&["commit", "-qam", "bên"]);
    repo.git(&["switch", "-q", "main"]);
    repo.write("a.txt", "main\n");
    repo.git(&["commit", "-qam", "main"]);
    let found = changes(&repo.root).unwrap();
    assert_eq!(found.upstream.as_deref(), Some("gốc"));
    assert_eq!((found.ahead, found.behind, found.pending), (1, 0, None));
    let merge = Command::new("git")
        .args(["merge", "-q", "bên"])
        .current_dir(&repo.root)
        .output()
        .unwrap();
    assert!(!merge.status.success());
    let found = changes(&repo.root).unwrap();
    assert_eq!(found.pending, Some(Pending::Merge));
    assert_eq!(found.conflicts, ["a.txt"]);
    assert!(found.staged_revision.is_none());
}

#[test]
fn con_trỏ_submodule_được_nêu_stage_được_và_không_bỏ_được() {
    let repo = Repo::new();
    let inner = repo.root.join("lib");
    fs::create_dir(&inner).unwrap();
    let inside = |args: &[&str]| {
        let done = Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&inner)
            .output()
            .unwrap();
        assert!(done.status.success(), "{args:?} {done:?}");
        String::from_utf8(done.stdout).unwrap().trim().to_owned()
    };
    inside(&["init", "-qb", "main"]);
    inside(&["commit", "-q", "--allow-empty", "-m", "một"]);
    repo.git(&["add", "lib"]);
    repo.git(&["commit", "-qm", "submodule"]);
    let old = inside(&["rev-parse", "HEAD"]);
    fs::write(inner.join("bẩn.txt"), "chưa commit\n").unwrap();
    assert!(paths(&changes(&repo.root).unwrap().unstaged).is_empty());
    inside(&["commit", "-q", "--allow-empty", "-m", "hai"]);
    let new = inside(&["rev-parse", "HEAD"]);

    let seen = changes(&repo.root).unwrap();
    assert_eq!(paths(&seen.unstaged), ["lib"]);
    let refused = repo.writer().discard(&[whole("lib")]).unwrap_err();
    assert!(refused.to_string().contains("submodule"), "{refused}");
    assert_eq!(inside(&["rev-parse", "HEAD"]), new);

    let (from, to) = (
        format!("Subproject commit {old}"),
        format!("Subproject commit {new}"),
    );
    let half = lines("lib", &[], &[(1, &to)]);
    assert!(repo.writer().stage(&[half]).is_err());
    let both = lines("lib", &[(1, &from)], &[(1, &to)]);
    repo.writer().stage(&[both]).unwrap();
    assert_eq!(paths(&changes(&repo.root).unwrap().staged), ["lib"]);
    repo.writer().unstage(&[whole("lib")]).unwrap();
    assert!(changes(&repo.root).unwrap().staged.files.is_empty());
    repo.writer().stage(&[whole("lib")]).unwrap();
    let seen = changes(&repo.root).unwrap();
    assert_eq!(paths(&seen.staged), ["lib"]);
    assert!(seen.unstaged.files.is_empty());
}
