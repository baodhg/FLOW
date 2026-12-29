use std::fs;
use std::path::PathBuf;
use std::process::Command;

use flow_local::git_history::{
    FileVersion, added_lines, blame, commit_detail, file_diff, file_on_disk, file_version, history,
    image_version,
};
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
    assert_eq!(lines(FileVersion::Head).lines, ["commit"]);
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
fn chỉ_nêu_vị_trí_tệp_thật_trong_cây() {
    let repo = Repo::new();
    repo.commit("src/a.ts", "a\n", "đầu");
    let real = repo.root.join("src/a.ts");
    assert_eq!(file_on_disk(&repo.root, "src/a.ts").unwrap(), real);
    std::os::unix::fs::symlink("/etc/hosts", repo.root.join("link")).unwrap();
    for path in ["../a.ts", "/etc/hosts", "", "src", "link", "mất.ts"] {
        assert!(file_on_disk(&repo.root, path).is_err(), "{path}");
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

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

#[test]
fn đọc_ảnh_ở_từng_bản_và_nêu_bản_không_có() {
    let repo = Repo::new();
    let empty = repo.commit("a.ts", "a\n", "chưa có ảnh");
    let image = |tail: &[u8]| [PNG, tail].concat();
    fs::write(repo.root.join("logo.png"), image(b"1")).unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "ảnh"]);
    let first = repo.git(&["rev-parse", "HEAD"]);
    fs::write(repo.root.join("logo.png"), image(b"2")).unwrap();
    repo.git(&["add", "."]);
    fs::write(repo.root.join("logo.png"), image(b"3")).unwrap();
    let bytes = |version: &FileVersion| {
        image_version(&repo.root, "logo.png", version)
            .unwrap()
            .map(|image| {
                assert_eq!(image.media_type, "image/png");
                image.bytes
            })
    };
    let main = FileVersion::Branch {
        branch: "main".to_owned(),
    };
    assert_eq!(bytes(&FileVersion::Commit { commit: empty }), None);
    assert_eq!(
        bytes(&FileVersion::Commit { commit: first }),
        Some(image(b"1"))
    );
    assert_eq!(bytes(&main), Some(image(b"1")));
    assert_eq!(bytes(&FileVersion::Staged), Some(image(b"2")));
    assert_eq!(bytes(&FileVersion::Worktree), Some(image(b"3")));
    fs::remove_file(repo.root.join("logo.png")).unwrap();
    assert_eq!(bytes(&FileVersion::Worktree), None);
}

#[test]
fn chỉ_trả_ảnh_trong_repo_và_nêu_lý_do_từ_chối() {
    let repo = Repo::new();
    fs::write(repo.root.join("fake.png"), b"khong phai anh\0").unwrap();
    fs::write(repo.root.join("big.png"), [PNG, &vec![0; 8 << 20]].concat()).unwrap();
    fs::create_dir(repo.root.join(".secret")).unwrap();
    fs::write(repo.root.join(".secret/a.png"), PNG).unwrap();
    let outside = repo.root.parent().unwrap().join("outside.png");
    fs::write(&outside, PNG).unwrap();
    std::os::unix::fs::symlink(&outside, repo.root.join("link.png")).unwrap();
    std::os::unix::fs::symlink(outside.parent().unwrap(), repo.root.join("up")).unwrap();
    repo.git(&["add", "fake.png", "big.png", ".secret", "link.png"]);
    let refused = |path: &str, version: &FileVersion| {
        image_version(&repo.root, path, version)
            .unwrap_err()
            .to_string()
    };
    for version in [FileVersion::Worktree, FileVersion::Staged] {
        assert!(refused("fake.png", &version).contains("not an image"));
        assert!(refused("big.png", &version).contains("too_large"));
        assert!(refused(".aws/a.png", &version).contains("sensitive_path"));
        assert!(
            image_version(&repo.root, ".secret/a.png", &version)
                .unwrap()
                .is_some()
        );
        assert!(refused("../outside.png", &version).contains("not a file"));
        refused("link.png", &version);
    }
    refused("up/outside.png", &FileVersion::Worktree);
}

#[test]
fn commit_đổi_con_trỏ_submodule_được_nêu() {
    let repo = Repo::new();
    let first = repo.commit("a.ts", "a\n", "đầu");
    let second = repo.commit("a.ts", "b\n", "hai");
    let point = |commit: &str| {
        let entry = format!("160000,{commit},lib");
        repo.git(&["update-index", "--add", "--cacheinfo", &entry]);
        repo.git(&["commit", "-qm", "con trỏ"]);
        repo.git(&["rev-parse", "HEAD"])
    };
    point(&first);
    let moved = point(&second);
    let detail = commit_detail(&repo.root, &moved, false).unwrap();
    assert_eq!(detail.diff.files.len(), 1);
    let lines = detail.diff.files[0].hunks[0].lines.iter();
    assert_eq!(
        lines.map(|line| line.text.clone()).collect::<Vec<_>>(),
        [first, second].map(|id| format!("Subproject commit {id}"))
    );
}

#[test]
fn mở_diff_của_tệp_mặc_định_ẩn_ở_mọi_cặp_bản_trừ_tệp_giống_bí_mật() {
    let repo = Repo::new();
    let write = |path: &str, text: &str| fs::write(repo.root.join(path), text).unwrap();
    let commit = |commit: &str| FileVersion::Commit {
        commit: commit.to_owned(),
    };
    fs::create_dir_all(repo.root.join(".github/workflows")).unwrap();
    fs::create_dir_all(repo.root.join("dist")).unwrap();
    let ci = ".github/workflows/ci.yml";
    write(ci, "on: push\n");
    let first = repo.commit("Cargo.lock", "a = 1\n", "đầu");
    write(ci, "on: pull_request\n");
    let second = repo.commit("Cargo.lock", "a = 2\n", "sau");
    write("Cargo.lock", "a = 3\n");
    repo.git(&["add", "."]);
    write("Cargo.lock", "a = 4\n");
    write("dist/app.js", "mới\n");
    let branch = FileVersion::Branch {
        branch: "main".to_owned(),
    };
    let changed = |path: &str, before: Option<&FileVersion>, after: &FileVersion| {
        let found = file_diff(&repo.root, path, before, after, false).unwrap();
        assert!(found.omitted.is_empty(), "{found:?}");
        let [file] = &found.files[..] else {
            panic!("{path} {found:?}");
        };
        assert_eq!(file.path, path);
        let lines = file.hunks.iter().flat_map(|hunk| &hunk.lines);
        lines
            .map(|line| format!("{}{}", line.kind, line.text))
            .collect::<Vec<_>>()
    };
    let lock = "Cargo.lock";
    let (disk, staged) = (FileVersion::Worktree, FileVersion::Staged);
    for (before, after, expected) in [
        (Some(&staged), &disk, ["-a = 3", "+a = 4"]),
        (Some(&commit(&second)), &staged, ["-a = 2", "+a = 3"]),
        (Some(&commit(&first)), &disk, ["-a = 1", "+a = 4"]),
        (Some(&commit(&first)), &branch, ["-a = 1", "+a = 2"]),
    ] {
        assert_eq!(changed(lock, before, after), expected);
    }
    assert_eq!(changed(lock, None, &commit(&first)), ["+a = 1"]);
    let at_second = commit(&second);
    assert_eq!(
        changed(ci, Some(&commit(&first)), &at_second),
        ["-on: push", "+on: pull_request"]
    );
    assert_eq!(changed("dist/app.js", Some(&staged), &disk), ["+mới"]);
    assert_eq!(
        file_version(&repo.root, ci, &disk).unwrap().lines,
        ["on: pull_request"]
    );
    assert_eq!(
        file_version(&repo.root, lock, &staged).unwrap().lines,
        ["a = 3"]
    );

    write(ci, "token: \"ghp_a1B2a1B2a1B2a1B2a1B2a1B2a1B2a1B2a1B2\"\n");
    assert_eq!(
        changed(ci, Some(&staged), &disk),
        ["-on: pull_request", "+[redacted]"]
    );

    write(".env", "A=1\n");
    write(".npmrc", "_authToken=abc\n");
    for path in [
        ".env",
        ".npmrc",
        ".aws/credentials",
        "../a",
        ".git/../a",
        "",
    ] {
        let found = file_diff(&repo.root, path, Some(&staged), &disk, false);
        assert!(found.is_err(), "{path}");
        assert!(file_version(&repo.root, path, &disk).is_err(), "{path}");
    }
    for (before, after) in [(Some(&disk), &staged), (Some(&staged), &at_second)] {
        assert!(file_diff(&repo.root, lock, before, after, false).is_err());
    }
}

#[test]
fn diff_mở_riêng_đọc_tới_một_megabyte_và_nêu_phần_không_đọc_được() {
    let repo = Repo::new();
    repo.commit("a.ts", "a\n", "đầu");
    let write = |path: &str, text: &str| fs::write(repo.root.join(path), text).unwrap();
    let read = |path: &str| {
        let (before, after) = (FileVersion::Staged, FileVersion::Worktree);
        file_diff(&repo.root, path, Some(&before), &after, false).unwrap()
    };
    write("yarn.lock", &"0123456789\n".repeat(60_000));
    assert_eq!(read("yarn.lock").files[0].hunks[0].lines.len(), 60_000);
    write("yarn.lock", &"0123456789\n".repeat(120_000));
    let large = read("yarn.lock");
    assert!(large.files.is_empty());
    assert_eq!(large.omitted[0].reason, "too_large");
    write("a.min.js", "a\0b");
    assert_eq!(read("a.min.js").omitted[0].reason, "not_text");
    std::os::unix::fs::symlink("/etc/hosts", repo.root.join("go.sum")).unwrap();
    assert_eq!(read("go.sum").omitted[0].reason, "not_a_file");
    assert!(file_version(&repo.root, "go.sum", &FileVersion::Worktree).is_err());
    write(".gitignore", "pnpm-lock.yaml\n");
    write("pnpm-lock.yaml", "a\n");
    assert!(file_version(&repo.root, "pnpm-lock.yaml", &FileVersion::Worktree).is_err());
}

#[test]
fn số_dòng_mỗi_commit_thêm_vào_kể_cả_khi_nội_dung_giống_đầu_tệp_diff() {
    let repo = Repo::new();
    let first = repo.commit("src/a b.ts", "một\nhai\nba\n", "một");
    let second = repo.commit("src/a b.ts", "một\n++ b/giả\nba\nbốn\n", "hai");
    repo.git(&["rm", "-q", "src/a b.ts"]);
    let gone = repo.commit("đ.ts", "x", "ba");
    let ids = [first.clone(), second.clone(), gone.clone()];
    let found = added_lines(&repo.root, &ids).unwrap();
    let of = |commit: &str, path: &str| {
        let found = found.iter().find(|item| item.commit == commit).unwrap();
        assert!(found.committed_at > 0);
        let lines = found.files.as_ref().unwrap().get(path).cloned();
        lines.map(|lines| lines.map(|lines| lines.into_iter().collect::<Vec<_>>()))
    };
    assert_eq!(of(&first, "src/a b.ts"), Some(Some(vec![1, 2, 3])));
    assert_eq!(of(&second, "src/a b.ts"), Some(Some(vec![2, 4])));
    assert_eq!(of(&gone, "src/a b.ts"), Some(None));
    assert_eq!(of(&gone, "đ.ts"), Some(Some(vec![1])));
    assert!(added_lines(&repo.root, &["--all".to_owned()]).is_err());
}

#[test]
fn commit_có_diff_quá_lớn_được_nêu_riêng_và_không_làm_hỏng_commit_khác() {
    let repo = Repo::new();
    let small = repo.commit("a.ts", "một\n", "nhỏ");
    let large = repo.commit("b.ts", &"dòng rất dài\n".repeat(120_000), "lớn");
    let found = added_lines(&repo.root, &[large.clone(), small.clone()]).unwrap();
    let is_read = |commit: &str| {
        let found = found.iter().find(|item| item.commit == commit).unwrap();
        found.files.is_some()
    };
    assert!(is_read(&small) && !is_read(&large));
}
