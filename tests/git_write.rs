#[path = "support/program.rs"]
mod program;

#[path = "support/interrupted_git.rs"]
mod interrupted_git;

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

use flow_local::error::ErrorCode;
use flow_local::git::DiffReport;
use flow_local::git_write::{Lines, Pending, Pick, Writer, changes, changes_revision};
use interrupted_git::git_interrupted_by;
use program::install_program;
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

    fn whole(&self, path: &str) -> Pick {
        Pick {
            path: path.to_owned(),
            old_path: None,
            seen: changes(&self.root).unwrap().stamps.remove(path),
            lines: None,
        }
    }

    fn revision(&self) -> String {
        changes(&self.root).unwrap().staged_revision.unwrap()
    }

    fn writer(&self) -> Writer<'static> {
        Writer::open(&self.root, &[]).unwrap()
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
        seen: None,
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
    let picks = ["a.txt", "mới/[a].txt", "gone.txt"].map(|path| repo.whole(path));
    repo.writer().stage(&picks).unwrap();
    let found = changes(&repo.root).unwrap();
    assert_eq!(paths(&found.staged), ["a.txt", "gone.txt", "mới/[a].txt"]);
    assert!(found.unstaged.files.is_empty());
    repo.writer().unstage(&picks, &repo.revision()).unwrap();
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
    repo.writer().unstage(&[back], &repo.revision()).unwrap();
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
        .stage(&[repo.whole("thư mục/tệp mới.txt")])
        .unwrap();
    let picks = lines("thư mục/tệp mới.txt", &[], &[(1, "một")]);
    repo.writer().unstage(&[picks], &repo.revision()).unwrap();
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
        repo.whole("../a.txt"),
        repo.whole("/etc/hosts"),
        repo.whole(".git/config"),
        repo.whole(""),
    ] {
        assert!(repo.writer().stage(std::slice::from_ref(&wrong)).is_err());
        assert!(repo.writer().discard(&[wrong]).is_err());
    }
    std::os::unix::fs::symlink("/etc", repo.root.join("link")).unwrap();
    assert!(repo.writer().discard(&[repo.whole("link/hosts")]).is_err());
    assert_eq!(repo.git(&["write-tree"]), before);
    assert_eq!(repo.text("a.txt"), "một\nHAI\nba\nbốn\nnăm\n");
}

#[test]
fn bỏ_thay_đổi_giữ_phần_đã_stage_và_hoàn_tác_được() {
    let repo = Repo::new();
    repo.write("a.txt", "MỘT\nhai\nba\nbốn\nnăm\n");
    repo.writer().stage(&[repo.whole("a.txt")]).unwrap();
    repo.write("a.txt", "MỘT\nHAI\nBA\nbốn\nnăm\n");
    fs::write(repo.root.join("new.bin"), [0, 159, 146, 150]).unwrap();
    let executable = fs::Permissions::from_mode(0o755);
    fs::set_permissions(repo.root.join("new.bin"), executable).unwrap();

    let mine = lines("a.txt", &[(2, "hai")], &[(2, "HAI")]);
    let undo = repo
        .writer()
        .discard(&[mine, repo.whole("new.bin")])
        .unwrap();
    assert_eq!(repo.text("a.txt"), "MỘT\nhai\nBA\nbốn\nnăm\n");
    assert!(!repo.root.join("new.bin").exists());

    repo.writer().restore(&undo).unwrap();
    assert_eq!(repo.text("a.txt"), "MỘT\nHAI\nBA\nbốn\nnăm\n");
    let bytes = fs::read(repo.root.join("new.bin")).unwrap();
    assert_eq!(bytes, [0, 159, 146, 150]);
    let mode = fs::metadata(repo.root.join("new.bin")).unwrap();
    assert_eq!(mode.permissions().mode() & 0o777, 0o755);

    let undo = repo.writer().discard(&[repo.whole("a.txt")]).unwrap();
    assert_eq!(repo.text("a.txt"), "MỘT\nhai\nba\nbốn\nnăm\n");
    repo.write("a.txt", "agent sửa tiếp\n");
    assert!(repo.writer().restore(&undo).is_err());
    assert_eq!(repo.text("a.txt"), "agent sửa tiếp\n");
}

#[test]
fn bỏ_tệp_lớn_hơn_trần_đầu_ra_vẫn_hoàn_tác_đủ() {
    let repo = Repo::new();
    let size = flow_local::process::MAX_ANSWER_BYTES + 1;
    let mut bytes = vec![7; size];
    bytes[size - 1] = 9;
    fs::write(repo.root.join("big.bin"), &bytes).unwrap();
    let undo = repo.writer().discard(&[repo.whole("big.bin")]).unwrap();
    assert!(!repo.root.join("big.bin").exists());
    repo.writer().restore(&undo).unwrap();
    assert!(fs::read(repo.root.join("big.bin")).unwrap() == bytes);
}

#[test]
fn lý_do_dài_của_hook_đếm_đủ_phần_bị_bỏ() {
    let repo = Repo::new();
    repo.write("a.txt", "hai\n");
    repo.writer().stage(&[repo.whole("a.txt")]).unwrap();
    let tree = repo.revision();
    let hook = repo.root.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    let script = "#!/bin/sh\nhead -c 3000000 /dev/zero | tr '\\0' x >&2\nexit 1\n";
    install_program(&hook, script);
    let commit = repo.writer().commit("x", Some("main"), &tree, &[], false);
    let reason = commit.unwrap_err().to_string();
    let (note, kept) = reason.split_once('\n').unwrap();
    assert_eq!(note, format!("[{} bytes omitted]", 3_000_000 - kept.len()));
}

#[test]
fn commit_đúng_phần_đã_xem_chạy_hook_và_từ_chối_khi_nội_dung_hoặc_nhánh_đổi() {
    let repo = Repo::new();
    repo.write("a.txt", "một\nHAI\nBA\nbốn\nnăm\n");
    let mine = lines("a.txt", &[(2, "hai")], &[(2, "HAI")]);
    repo.writer().stage(&[mine]).unwrap();
    let tree = repo.revision();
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
    install_program(&hook, "#!/bin/sh\necho hook nói không >&2\nexit 1\n");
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
    let shown = repo.revision();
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
        let shown = repo.revision();
        let writer = repo.writer();
        writer.commit(message, Some("main"), &shown, &[], true)
    };
    let subject = || repo.git(&["log", "-1", "--format=%s"]).trim().to_owned();
    repo.write("b.txt", "b\n");
    repo.git(&["add", "b.txt"]);
    repo.git(&["commit", "-qm", "thêm b"]);
    repo.write("b.txt", "b sửa\n");
    repo.writer().stage(&[repo.whole("b.txt")]).unwrap();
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
    repo.writer().stage(&[repo.whole("b.txt")]).unwrap();
    repo.writer()
        .unstage(&[repo.whole("b.txt")], &repo.revision())
        .unwrap();
    assert!(changes(&repo.root).unwrap().staged.files.is_empty());
    repo.writer().stage(&[repo.whole("b.txt")]).unwrap();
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
    let refused = repo.writer().discard(&[repo.whole("lib")]).unwrap_err();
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
    repo.writer()
        .unstage(&[repo.whole("lib")], &repo.revision())
        .unwrap();
    assert!(changes(&repo.root).unwrap().staged.files.is_empty());
    repo.writer().stage(&[repo.whole("lib")]).unwrap();
    let seen = changes(&repo.root).unwrap();
    assert_eq!(paths(&seen.staged), ["lib"]);
    assert!(seen.unstaged.files.is_empty());
}

#[test]
fn tệp_đổi_sau_khi_xem_thì_không_stage_bỏ_hay_commit_cả_tệp() {
    let repo = Repo::new();
    let place = repo.root.join("a.txt");
    let edits: [&dyn Fn(); 4] = [
        &|| repo.write("a.txt", "AGENT\n"),
        &|| repo.write("a.txt", "agent sửa thêm vào\n"),
        &|| fs::set_permissions(&place, fs::Permissions::from_mode(0o755)).unwrap(),
        &|| fs::remove_file(&place).unwrap(),
    ];
    let head = repo.git(&["rev-parse", "HEAD"]);
    let tree = repo.git(&["write-tree"]);
    for edit in edits {
        repo.write("a.txt", "đã xem\n");
        fs::set_permissions(&place, fs::Permissions::from_mode(0o644)).unwrap();
        let shown = repo.revision();
        let picks = [repo.whole("a.txt")];
        edit();
        let left = fs::read(&place).ok();
        let writer = repo.writer();
        for refused in [
            writer.stage(&picks).unwrap_err(),
            writer.discard(&picks).unwrap_err(),
            writer
                .commit("x", Some("main"), &shown, &picks, false)
                .unwrap_err(),
        ] {
            let refused = refused.to_string();
            assert!(refused.contains("a.txt changed since"), "{refused}");
        }
        assert_eq!(fs::read(&place).ok(), left);
        assert_eq!(repo.git(&["write-tree"]), tree);
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    }
}

#[test]
fn chọn_cả_tệp_phải_kèm_dấu_của_bản_đã_xem() {
    let repo = Repo::new();
    repo.write("a.txt", "khác\n");
    let blind = Pick {
        seen: None,
        ..repo.whole("a.txt")
    };
    assert!(repo.writer().stage(std::slice::from_ref(&blind)).is_err());
    assert!(repo.writer().discard(&[blind]).is_err());
    assert_eq!(repo.text("a.txt"), "khác\n");
}

#[test]
fn mọi_loại_tệp_chưa_stage_đều_có_dấu() {
    let repo = Repo::new();
    repo.write("gone.txt", "x\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "more"]);
    fs::remove_file(repo.root.join("gone.txt")).unwrap();
    repo.write("a.txt", "khác\n");
    repo.write("thư mục/có cách.txt", "mới\n");
    std::os::unix::fs::symlink("a.txt", repo.root.join("link")).unwrap();
    let found = changes(&repo.root).unwrap();
    let names = found.stamps.keys().map(String::as_str).collect::<Vec<_>>();
    assert_eq!(names, ["a.txt", "gone.txt", "link", "thư mục/có cách.txt"]);
    let picks = names.iter().map(|path| repo.whole(path));
    repo.writer().stage(&picks.collect::<Vec<_>>()).unwrap();
    assert!(changes(&repo.root).unwrap().stamps.is_empty());
}

#[test]
fn tệp_đổi_ngay_trong_lúc_stage_thì_index_trở_lại_như_cũ() {
    let repo = Repo::new();
    repo.write(".git/info/attributes", "*.txt filter=late\n");
    let late = "sh -c 'cat; echo muộn >> \"$1\"' - %f";
    repo.git(&["config", "filter.late.clean", late]);
    for path in ["a.txt", "new.txt"] {
        repo.write(path, "đã xem\n");
        let pick = repo.whole(path);
        let before = repo.git(&["ls-files", "-s"]);
        let refused = repo.writer().stage(&[pick]).unwrap_err().to_string();
        assert!(refused.contains("changed since"), "{refused}");
        assert_eq!(repo.git(&["ls-files", "-s"]), before);
        assert_eq!(repo.text(path), "đã xem\nmuộn\n");
    }
}

#[test]
fn tệp_đổi_trong_lúc_bỏ_tệp_khác_thì_giữ_nguyên_bản_mới_và_không_bỏ_gì() {
    let repo = Repo::new();
    repo.write("b.txt", BASE);
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "b"]);
    repo.write(".git/info/attributes", "a.txt filter=busy\n");
    let busy = "sh -c 'cat; echo agent > b.txt'";
    repo.git(&["config", "filter.busy.smudge", busy]);
    repo.write("a.txt", "đã xem\n");
    repo.write("b.txt", "đã xem\n");
    let picks = [repo.whole("a.txt"), repo.whole("b.txt")];
    let refused = repo.writer().discard(&picks).unwrap_err().to_string();
    assert!(refused.contains("b.txt changed since"), "{refused}");
    assert_eq!(repo.text("b.txt"), "agent\n");
    assert_eq!(repo.text("a.txt"), "đã xem\n");
    let status = repo.git(&["status", "--porcelain", "-uall"]);
    assert_eq!(status, " M a.txt\n M b.txt\n");
}

#[test]
fn bỏ_và_hoàn_tác_được_tệp_có_tên_dài_sát_giới_hạn() {
    let repo = Repo::new();
    fs::create_dir(repo.root.join("sâu")).unwrap();
    let path = format!("sâu/{}", "n".repeat(250));
    fs::write(repo.root.join(&path), "mới\n").unwrap();
    let kept = repo.writer().discard(&[repo.whole(&path)]).unwrap();
    assert_eq!(fs::read_dir(repo.root.join("sâu")).unwrap().count(), 0);
    repo.writer().restore(&kept).unwrap();
    assert_eq!(fs::read_to_string(repo.root.join(&path)).unwrap(), "mới\n");
}

#[cfg(test)]
fn hook(repo: &Repo, script: &str) {
    let hook = repo.root.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    install_program(&hook, &format!("#!/bin/sh\n{script}\n"));
}

const AS_AGENT: &str = "env -u GIT_INDEX_FILE git";

#[test]
fn agent_stage_trong_lúc_hook_chạy_thì_không_lọt_vào_commit_của_người_dùng() {
    let repo = Repo::new();
    repo.write("a.txt", "người dùng\n");
    repo.write("agent.txt", "agent\n");
    repo.writer().stage(&[repo.whole("a.txt")]).unwrap();
    let shown = repo.revision();
    let late = format!("{AS_AGENT} add agent.txt; echo mới > a.txt; {AS_AGENT} add a.txt");
    hook(&repo, &late);
    repo.writer()
        .commit("x", Some("main"), &shown, &[], false)
        .unwrap();
    assert_eq!(
        repo.git(&["show", "--format=", "--name-only", "HEAD"]),
        "a.txt\n"
    );
    assert_eq!(repo.git(&["show", "HEAD:a.txt"]), "người dùng\n");
    assert_eq!(repo.staged("a.txt"), "mới\n");
    assert_eq!(repo.staged("agent.txt"), "agent\n");
}

#[test]
fn hook_tự_sửa_và_stage_lại_thì_commit_có_bản_sửa_và_index_không_còn_lệch() {
    let repo = Repo::new();
    repo.write("a.txt", "chưa gọn\n");
    let shown = repo.revision();
    hook(&repo, "echo gọn > a.txt; git add a.txt");
    let picks = [repo.whole("a.txt")];
    repo.writer()
        .commit("x", Some("main"), &shown, &picks, false)
        .unwrap();
    assert_eq!(repo.git(&["show", "HEAD:a.txt"]), "gọn\n");
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
}

#[test]
fn commit_kèm_phần_được_chọn_mà_hook_từ_chối_thì_index_giữ_nguyên() {
    let repo = Repo::new();
    repo.write("a.txt", "mới\n");
    let before = repo.git(&["ls-files", "-s"]);
    let shown = repo.revision();
    hook(&repo, "exit 1");
    let picks = [repo.whole("a.txt")];
    let commit = repo
        .writer()
        .commit("x", Some("main"), &shown, &picks, false);
    assert!(commit.is_err());
    assert_eq!(repo.git(&["ls-files", "-s"]), before);
    let kept = fs::read_dir(repo.root.join(".git")).unwrap();
    let kept = kept.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    assert!(!kept.into_iter().any(|name| name.starts_with("flow-index")));
}

#[test]
fn agent_đang_giữ_khoá_index_thì_stage_và_bỏ_stage_chờ_rồi_làm_tiếp() {
    let repo = Repo::new();
    repo.write("a.txt", "mới\n");
    let pick = [repo.whole("a.txt")];
    let lock = repo.root.join(".git/index.lock");
    let while_locked = |run: &(dyn Fn() + Sync)| {
        fs::write(&lock, "").unwrap();
        std::thread::scope(|scope| {
            let running = scope.spawn(run);
            std::thread::sleep(std::time::Duration::from_millis(300));
            fs::remove_file(&lock).unwrap();
            running.join().unwrap();
        });
    };
    while_locked(&|| repo.writer().stage(&pick).unwrap());
    assert_eq!(repo.staged("a.txt"), "mới\n");
    while_locked(&|| repo.writer().unstage(&pick, &repo.revision()).unwrap());
    assert_eq!(repo.staged("a.txt"), BASE);
}

#[test]
fn tệp_sửa_cùng_thời_khắc_và_cùng_độ_dài_với_index_vẫn_được_stage() {
    let repo = Repo::new();
    repo.git(&["config", "core.trustctime", "false"]);
    let moment = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let at_moment = |path: &str| {
        let file = fs::File::options().write(true).open(repo.root.join(path));
        file.unwrap().set_modified(moment).unwrap();
    };
    at_moment("a.txt");
    repo.git(&["add", "a.txt"]);
    at_moment(".git/index");
    let edited = BASE.replace("hai", "HAI");
    repo.write("a.txt", &edited);
    at_moment("a.txt");
    repo.writer().stage(&[repo.whole("a.txt")]).unwrap();
    assert_eq!(repo.staged("a.txt"), edited);
}

#[test]
fn một_tệp_đã_ghi_lại_thì_hoàn_tác_vẫn_trả_các_tệp_khác_và_nêu_tên_tệp_đó() {
    let repo = Repo::new();
    for path in ["a.txt", "b.txt", "c.txt"] {
        repo.write(path, "đã bỏ\n");
    }
    let picks = ["a.txt", "b.txt", "c.txt"].map(|path| repo.whole(path));
    let kept = repo.writer().discard(&picks).unwrap();
    repo.write("b.txt", "agent\n");
    let stuck = repo.writer().restore(&kept).unwrap_err();
    assert_eq!(stuck.to_string(), "b.txt changed after the discard");
    let texts = || ["a.txt", "b.txt", "c.txt"].map(|path| repo.text(path));
    assert_eq!(texts(), ["đã bỏ\n", "agent\n", "đã bỏ\n"]);

    repo.write("a.txt", "sửa sau khi hoàn tác\n");
    fs::remove_file(repo.root.join("b.txt")).unwrap();
    let left: Vec<_> = stuck.files.into_iter().map(|(file, _)| file).collect();
    repo.writer().restore(&left).unwrap();
    assert_eq!(texts(), ["sửa sau khi hoàn tác\n", "đã bỏ\n", "đã bỏ\n"]);
}

#[test]
fn agent_ghi_tệp_đúng_lúc_hoàn_tác_thì_giữ_bản_của_agent() {
    let repo = Repo::new();
    repo.write("a.txt", "đã bỏ\n");
    let kept = repo.writer().discard(&[repo.whole("a.txt")]).unwrap();
    let path = git_interrupted_by(repo._dir.path(), "cat-file blob", "echo agent > a.txt");
    let environment = [("PATH", &*path)];
    let writer = Writer::open(&repo.root, &environment).unwrap();
    let refused = writer.restore(&kept).unwrap_err().to_string();
    assert!(refused.contains("changed after the discard"), "{refused}");
    assert_eq!(repo.text("a.txt"), "agent\n");
    assert_eq!(repo.git(&["status", "--porcelain", "-uall"]), " M a.txt\n");
}

#[test]
fn agent_ghi_ngay_sau_khi_bỏ_thì_hoàn_tác_không_xoá_bản_của_agent() {
    let edited = BASE.replace("hai", "HAI").replace("bốn", "BỐN");
    let one_line = lines("a.txt", &[(2, "hai")], &[(2, "HAI")]);
    let one_left = BASE.replace("bốn", "BỐN");
    let after_reading = (
        "hash-object",
        "cmp -s a.txt ../left.txt && echo agent >> a.txt",
    );
    let after_applying = (
        "apply",
        "PATH=${PATH#*:} git \"$@\"; echo agent >> a.txt; exit 0",
    );
    for (is_whole, left, (during, agent)) in [
        (true, BASE, after_reading),
        (false, &*one_left, after_reading),
        (false, &*one_left, after_applying),
    ] {
        let repo = Repo::new();
        repo.write("a.txt", &edited);
        repo.write("../left.txt", left);
        let pick = match is_whole {
            true => repo.whole("a.txt"),
            false => one_line.clone(),
        };
        let path = git_interrupted_by(repo._dir.path(), during, agent);
        let environment = [("PATH", &*path)];
        let writer = Writer::open(&repo.root, &environment).unwrap();
        let kept = writer.discard(&[pick]).unwrap();
        repo.write("a.txt", &format!("{left}agent\n"));
        let refused = repo.writer().restore(&kept).unwrap_err().to_string();
        assert!(refused.contains("changed after the discard"), "{refused}");
        assert_eq!(repo.text("a.txt"), format!("{left}agent\n"));
    }
}

#[test]
fn bỏ_tệp_có_bộ_lọc_quyền_chạy_hoặc_liên_kết_trong_index_vẫn_đúng_như_git() {
    let repo = Repo::new();
    repo.write(".git/info/attributes", "*.up filter=up\n");
    repo.git(&["config", "filter.up.clean", "tr A-Z a-z"]);
    repo.git(&["config", "filter.up.smudge", "tr a-z A-Z"]);
    repo.write("sâu/x.up", "GIT\n");
    repo.write("chạy.sh", "một\n");
    let runnable = repo.root.join("chạy.sh");
    fs::set_permissions(&runnable, fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("không-có", repo.root.join("nối")).unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "thêm"]);
    repo.write("sâu/x.up", "SỬA\n");
    repo.write("chạy.sh", "sửa\n");
    fs::remove_file(repo.root.join("nối")).unwrap();
    repo.write("nối", "tệp thường\n");
    let paths = ["sâu/x.up", "chạy.sh", "nối"];
    let picks = paths.map(|path| repo.whole(path));
    let kept = repo.writer().discard(&picks).unwrap();
    assert_eq!(repo.git(&["status", "--porcelain", "-uall"]), "");
    assert_eq!(repo.text("sâu/x.up"), "GIT\n");
    repo.writer().restore(&kept).unwrap();
    assert_eq!(repo.text("sâu/x.up"), "SỬA\n");
    assert_eq!(repo.text("chạy.sh"), "sửa\n");
    assert_eq!(repo.text("nối"), "tệp thường\n");
}

#[test]
fn agent_ghi_tệp_đúng_lúc_bỏ_từng_dòng_thì_giữ_bản_của_agent() {
    let repo = Repo::new();
    repo.write("a.txt", &BASE.replace("hai", "HAI").replace("bốn", "BỐN"));
    let mine = lines("a.txt", &[(2, "hai")], &[(2, "HAI")]);
    let late = BASE.replace("hai", "HAI").replace("bốn", "agent");
    repo.write("../late.txt", &late);
    let path = git_interrupted_by(repo._dir.path(), "apply", "cp ../late.txt a.txt");
    let environment = [("PATH", &*path)];
    let writer = Writer::open(&repo.root, &environment).unwrap();
    let refused = writer.discard(std::slice::from_ref(&mine)).unwrap_err();
    assert!(refused.to_string().contains("a.txt"), "{refused}");
    assert_eq!(repo.text("a.txt"), late);
    repo.writer().discard(&[mine]).unwrap();
    assert_eq!(repo.text("a.txt"), BASE.replace("bốn", "agent"));
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "");
}

#[test]
fn bỏ_từng_dòng_giữ_quyền_chạy_và_kiểu_xuống_dòng() {
    let repo = Repo::new();
    repo.git(&["config", "core.autocrlf", "true"]);
    let shown = BASE.replace("hai", "HAI").replace("bốn", "BỐN");
    repo.write("a.txt", &shown.replace('\n', "\r\n"));
    let executable = fs::Permissions::from_mode(0o755);
    fs::set_permissions(repo.root.join("a.txt"), executable).unwrap();
    let mine = lines("a.txt", &[(2, "hai")], &[(2, "HAI")]);
    let undo = repo.writer().discard(&[mine]).unwrap();
    let left = BASE.replace("bốn", "BỐN").replace('\n', "\r\n");
    assert_eq!(repo.text("a.txt"), left);
    let mode = fs::metadata(repo.root.join("a.txt")).unwrap().permissions();
    assert_eq!(mode.mode() & 0o777, 0o755);
    repo.writer().restore(&undo).unwrap();
    assert_eq!(repo.text("a.txt"), shown.replace('\n', "\r\n"));
}

#[test]
fn agent_commit_ngay_sau_thì_vẫn_trả_đúng_commit_của_người_dùng() {
    let repo = Repo::new();
    repo.write("a.txt", "mới\n");
    repo.writer().stage(&[repo.whole("a.txt")]).unwrap();
    let shown = repo.revision();
    let after = repo.root.join(".git/hooks/post-commit");
    fs::create_dir_all(after.parent().unwrap()).unwrap();
    let agent = "#!/bin/sh\n[ -e .git/once ] && exit 0\ntouch .git/once\n";
    let agent = format!("{agent}{AS_AGENT} commit -q --allow-empty -m agent\n");
    install_program(&after, &agent);
    let made = repo
        .writer()
        .commit("của tôi", Some("main"), &shown, &[], false)
        .unwrap();
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "agent\n");
    assert_eq!(repo.git(&["log", "-1", "--format=%s", &made]), "của tôi\n");
}

#[test]
fn commit_xong_mà_index_còn_bị_khoá_thì_nói_là_đã_xong_một_phần() {
    let repo = Repo::new();
    repo.write("a.txt", "mới\n");
    let shown = repo.revision();
    let after = repo.root.join(".git/hooks/post-commit");
    fs::create_dir_all(after.parent().unwrap()).unwrap();
    install_program(&after, "#!/bin/sh\ntouch .git/index.lock\n");
    let picks = [repo.whole("a.txt")];
    let error = repo
        .writer()
        .commit("đã xong", Some("main"), &shown, &picks, false)
        .unwrap_err();
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "đã xong\n");
    assert!(error.to_string().starts_with("the commit is done"));
    assert_eq!(error.code, ErrorCode::PartlyDone);
}

#[test]
fn bản_sao_index_bỏ_lại_từ_lâu_được_dọn_còn_bản_mới_thì_giữ() {
    let repo = Repo::new();
    let days = |count: u64| std::time::Duration::from_secs(count * 24 * 3600);
    let place = |name: &str| repo.root.join(".git").join(name);
    for (name, age) in [("flow-index-old", 2), ("flow-index-new", 0), ("other", 2)] {
        fs::create_dir(place(name)).unwrap();
        let folder = fs::File::open(place(name)).unwrap();
        folder
            .set_modified(std::time::SystemTime::now() - days(age))
            .unwrap();
    }
    repo.write("a.txt", "mới\n");
    repo.writer().stage(&[repo.whole("a.txt")]).unwrap();
    assert!(!place("flow-index-old").exists());
    assert!(place("flow-index-new").exists());
    assert!(place("other").exists());
}

const READER: &str = "FLOW_TEST_READS_CHANGES";

fn changes_while(repo: &Repo, name: &str, during: &str, agent: &str) -> serde_json::Value {
    let agent = format!(
        "export PATH='{}'; cd '{}'; {agent}",
        std::env::var("PATH").unwrap(),
        repo.root.display()
    );
    let path = git_interrupted_by(repo.root.parent().unwrap(), during, &agent);
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("PATH", path)
        .env(READER, &repo.root)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    let line = said.lines().find_map(|line| line.split_once("READ "));
    serde_json::from_str(line.unwrap_or_else(|| panic!("{said}")).1).unwrap()
}

fn is_reader() -> bool {
    reads_up_to(1)
}

fn is_reader_until_settled() -> bool {
    reads_up_to(20)
}

fn reads_up_to(limit: usize) -> bool {
    let Ok(root) = std::env::var(READER) else {
        return false;
    };
    let mut found = changes(root.as_ref()).unwrap();
    for _ in 1..limit {
        if found.is_settled {
            break;
        }
        found = changes(root.as_ref()).unwrap();
    }
    println!("\nREAD {}", serde_json::to_string(&found).unwrap());
    true
}

#[test]
fn agent_commit_giữa_lúc_đọc_thì_mọi_phần_cùng_một_thời_điểm() {
    if is_reader_until_settled() {
        return;
    }
    let repo = Repo::new();
    repo.write("a.txt", "agent\n");
    repo.git(&["add", "a.txt"]);
    let once = "if mkdir ../done 2>/dev/null; then git commit -qm agent || exit; fi";
    let read = changes_while(
        &repo,
        "agent_commit_giữa_lúc_đọc_thì_mọi_phần_cùng_một_thời_điểm",
        "--raw",
        once,
    );
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "agent");
    assert_eq!(read["head"], repo.git(&["rev-parse", "HEAD"]).trim());
    assert_eq!(read["is_settled"], true);
    assert_eq!(
        read,
        serde_json::to_value(changes(&repo.root).unwrap()).unwrap()
    );
}

#[test]
fn agent_stage_và_sửa_tệp_giữa_lúc_đọc_thì_diff_khớp_các_bản_mới() {
    if is_reader_until_settled() {
        return;
    }
    let repo = Repo::new();
    repo.write("a.txt", "agent\n");
    let once = "if mkdir ../done 2>/dev/null; then git add a.txt && echo more >> a.txt || exit; fi";
    let read = changes_while(
        &repo,
        "agent_stage_và_sửa_tệp_giữa_lúc_đọc_thì_diff_khớp_các_bản_mới",
        "--raw",
        once,
    );
    assert_eq!(read["is_settled"], true);
    assert_eq!(repo.staged("a.txt"), "agent\n");
    assert_eq!(repo.text("a.txt"), "agent\nmore\n");
    assert_eq!(read["staged"]["files"][0]["path"], "a.txt");
    assert_eq!(read["unstaged"]["files"][0]["path"], "a.txt");
    assert_eq!(
        read,
        serde_json::to_value(changes(&repo.root).unwrap()).unwrap()
    );
}

#[test]
fn agent_ghi_không_ngừng_thì_trả_bản_cuối_và_nói_là_chưa_yên() {
    if is_reader() {
        return;
    }
    let repo = Repo::new();
    repo.write("a.txt", "agent\n");
    let read = changes_while(
        &repo,
        "agent_ghi_không_ngừng_thì_trả_bản_cuối_và_nói_là_chưa_yên",
        "--raw",
        "echo more >> a.txt",
    );
    assert_eq!(read["is_settled"], false);
    assert_eq!(read["staged_revision"], repo.revision());
    assert_eq!(read["unstaged"]["files"][0]["path"], "a.txt");
    assert!(changes(&repo.root).unwrap().is_settled);
}

#[test]
fn index_đổi_rồi_trở_lại_thì_không_ghép_diff_khác_với_mã_stage() {
    if is_reader_until_settled() {
        return;
    }
    let repo = Repo::new();
    repo.write("a.txt", "shown\n");
    repo.git(&["add", "a.txt"]);
    repo.write("b.txt", "temporary\n");
    let original = repo.git(&["rev-parse", ":a.txt"]);
    let temporary = repo.git(&["hash-object", "-w", "b.txt"]);
    let once = format!(
        r#"case " $* " in
        *" --cached "*)
            if mkdir ../done 2>/dev/null; then
                git update-index --cacheinfo 100644,{},a.txt || exit
                git "$@"
                result=$?
                git update-index --cacheinfo 100644,{},a.txt || exit
                exit "$result"
            fi
            ;;
        esac"#,
        temporary.trim(),
        original.trim()
    );
    let read = changes_while(
        &repo,
        "index_đổi_rồi_trở_lại_thì_không_ghép_diff_khác_với_mã_stage",
        "--unified=3",
        &once,
    );
    assert!(repo.root.join("../done").is_dir());
    assert_eq!(repo.staged("a.txt"), "shown\n");
    assert_eq!(read["is_settled"], true);
    assert_eq!(
        read,
        serde_json::to_value(changes(&repo.root).unwrap()).unwrap()
    );
}

#[test]
fn agent_stage_không_ngừng_thì_không_cấp_mã_để_ghi() {
    if is_reader() {
        return;
    }
    let repo = Repo::new();
    repo.write("a.txt", "agent\n");
    let read = changes_while(
        &repo,
        "agent_stage_không_ngừng_thì_không_cấp_mã_để_ghi",
        "--raw",
        "echo more >> a.txt && git add a.txt || exit",
    );
    assert_eq!(read["is_settled"], false);
    assert!(read["staged_revision"].is_null(), "{read}");
    assert_eq!(read["staged"]["files"][0]["path"], "a.txt");
    assert!(changes(&repo.root).unwrap().is_settled);
}

#[test]
fn bỏ_stage_theo_bản_cũ_không_đụng_bản_agent_vừa_stage_lại() {
    let repo = Repo::new();
    repo.write("a.txt", "v1\n");
    repo.git(&["add", "."]);
    let shown = repo.revision();
    let pick = repo.whole("a.txt");
    repo.write("a.txt", "v2\n");
    repo.git(&["add", "."]);
    assert!(repo.writer().unstage(&[pick], &shown).is_err());
    assert_eq!(repo.staged("a.txt"), "v2\n");
}

#[test]
fn agent_commit_khi_đang_bỏ_stage_thì_không_tạo_thay_đổi_đảo_ngược() {
    let repo = Repo::new();
    repo.write("a.txt", "v1\n");
    repo.git(&["add", "."]);
    let shown = repo.revision();
    let path = git_interrupted_by(
        repo._dir.path(),
        "ls-files",
        "if mkdir ../once 2>/dev/null; then (unset GIT_INDEX_FILE; git commit -qm agent); fi",
    );
    let environment = [("PATH", &*path)];
    let writer = Writer::open(&repo.root, &environment).unwrap();
    let result = writer.unstage(&[repo.whole("a.txt")], &shown);
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "agent");
    assert_eq!(repo.staged("a.txt"), "v1\n");
    assert!(result.is_err());
}
