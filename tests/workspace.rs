use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use flow_local::error::ErrorCode;
use flow_local::workspace::{MAX_LISTED_FILES, list_files, locate_folder, read_file};
use tempfile::TempDir;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn refusal(root: &Path, path: &str) -> String {
    let error = read_file(root, path).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgument, "{path}");
    error.to_string()
}

#[test]
fn đọc_cả_tệp_và_đếm_dòng_bị_che() {
    let root = TempDir::new().unwrap();
    let value = "z".repeat(20);
    write(
        root.path(),
        "src/a.ts",
        &format!("const before = 1\nconst apiKey = \"{value}\"\nconst after = 2"),
    );
    let (file, redacted_lines) = read_file(root.path(), "src/a.ts").unwrap();
    assert_eq!(file.path, "src/a.ts");
    assert_eq!(
        file.lines,
        ["const before = 1", "[redacted]", "const after = 2"]
    );
    assert_eq!(redacted_lines, 1);
}

#[test]
fn từ_chối_đường_dẫn_ra_ngoài_thư_mục_đã_chọn() {
    let parent = TempDir::new().unwrap();
    write(parent.path(), "private.ts", "outside");
    write(parent.path(), "repo/src/a.ts", "inside");
    let root = parent.path().join("repo");
    let absolute = parent.path().join("private.ts");
    for path in [
        "../private.ts",
        "src/../../private.ts",
        "src/../src/a.ts",
        "./src/a.ts",
        "",
        absolute.to_str().unwrap(),
    ] {
        assert!(refusal(&root, path).contains("outside"), "{path}");
    }
}

#[test]
fn từ_chối_đường_dẫn_đi_qua_liên_kết_tượng_trưng() {
    let outside = TempDir::new().unwrap();
    write(outside.path(), "private.ts", "outside");
    let root = TempDir::new().unwrap();
    write(root.path(), "src/a.ts", "inside");
    symlink(outside.path(), root.path().join("linked")).unwrap();
    symlink(
        outside.path().join("private.ts"),
        root.path().join("alias.ts"),
    )
    .unwrap();
    symlink(root.path().join("src"), root.path().join("inner")).unwrap();
    for path in ["linked/private.ts", "alias.ts", "inner/a.ts"] {
        assert!(refusal(root.path(), path).contains("symbolic link"));
    }
}

#[test]
fn từ_chối_tệp_mà_tìm_mã_không_đọc_kèm_lý_do() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".gitignore", "ignored.ts\n");
    write(root.path(), "ignored.ts", "text");
    write(root.path(), "deploy/prod.env", "KEY=1");
    write(root.path(), ".github/ci.yml", "on: push");
    write(root.path(), "node_modules/a/index.js", "text");
    write(root.path(), "src/a.ts", "text");
    for (path, reason) in [
        ("ignored.ts", "ignored"),
        ("deploy/prod.env", "secret_path"),
        (".github/ci.yml", "hidden"),
        ("node_modules/a/index.js", "build_directory"),
        ("src", "not a file"),
        ("src/missing.ts", "no such file"),
    ] {
        let message = refusal(root.path(), path);
        assert!(message.contains(reason), "{path}: {message}");
    }
}

#[test]
fn chỉ_nhận_thư_mục_nằm_trong_thư_mục_đã_chọn() {
    let parent = TempDir::new().unwrap();
    write(parent.path(), "repo/.worktrees/fix/a.ts", "inside");
    fs::create_dir(parent.path().join("outside")).unwrap();
    symlink(
        parent.path().join("outside"),
        parent.path().join("repo/linked"),
    )
    .unwrap();
    let root = parent.path().join("repo");
    let canonical = root.canonicalize().unwrap();
    assert_eq!(locate_folder(&root, "").unwrap(), canonical);
    assert_eq!(
        locate_folder(&root, ".worktrees/fix").unwrap(),
        canonical.join(".worktrees/fix")
    );
    let absolute = parent.path().join("outside");
    for (path, reason) in [
        ("../outside", "open that folder"),
        (".worktrees/../../outside", "open that folder"),
        (absolute.to_str().unwrap(), "open that folder"),
        ("linked", "symbolic link"),
        ("missing", "no such file"),
        (".worktrees/fix/a.ts", "is not a folder"),
    ] {
        let error = locate_folder(&root, path).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgument, "{path}");
        assert!(error.to_string().contains(reason), "{error}");
    }
}

#[test]
fn liệt_kê_tên_tệp_và_đếm_phần_không_hiện_theo_lý_do() {
    let root = TempDir::new().unwrap();
    for path in [
        "src/a.ts",
        "src/deep/b.ts",
        "logo.png",
        ".env",
        ".github/ci.yml",
        "keys/server.pem",
        "node_modules/x/index.js",
        "Cargo.lock",
        "debug.log",
        "src/trace.log",
        "generated/one.ts",
        "generated/two.ts",
        "nested/.git/HEAD",
        "nested/inner.ts",
        ".git/HEAD",
    ] {
        write(root.path(), path, "text\0");
    }
    write(root.path(), ".gitignore", "*.log\ngenerated/\n");
    symlink(root.path().join("src"), root.path().join("linked")).unwrap();
    let list = list_files(root.path(), ".").unwrap();
    assert_eq!(list.paths, ["logo.png", "src/a.ts", "src/deep/b.ts"]);
    assert_eq!(list.capped, 0);
    assert_eq!(
        serde_json::to_value(&list.omitted).unwrap(),
        serde_json::json!({
            "ignored": 3,
            "not_regular": 1,
            "nested_repository": 1,
            "secret_path": 2,
            "hidden": 2,
            "build_directory": 1,
            "lock_or_minified": 1,
        })
    );
}

#[test]
fn danh_sách_tệp_dừng_ở_giới_hạn_và_đếm_phần_bị_cắt() {
    let root = TempDir::new().unwrap();
    for index in 0..MAX_LISTED_FILES + 3 {
        fs::write(root.path().join(format!("{index:05}.ts")), "").unwrap();
    }
    let list = list_files(root.path(), ".").unwrap();
    assert_eq!(list.paths.len(), MAX_LISTED_FILES);
    assert_eq!(list.paths[0], "00000.ts");
    assert_eq!(list.capped, 3);
}

#[test]
fn danh_sách_tệp_nêu_lỗi_và_đếm_thư_mục_không_đọc_được() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.ts", "");
    write(root.path(), "locked/b.ts", "");
    write(root.path(), ".hidden/c.ts", "");
    let locked = root.path().join("locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let list = list_files(root.path(), ".");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let list = list.unwrap();
    assert_eq!(list.paths, ["a.ts"]);
    assert_eq!(
        serde_json::to_value(&list.omitted).unwrap(),
        serde_json::json!({ "hidden": 1, "unreadable": 1 })
    );
    assert_eq!(list_files(root.path(), "locked").unwrap().paths, ["b.ts"]);
    for path in ["..", ".hidden", "a.ts", "missing", "/etc"] {
        assert!(list_files(root.path(), path).is_err(), "{path}");
    }
}

#[test]
#[ignore = "requires a generated workspace and an explicit sample count"]
fn đo_quét_song_song_và_huỷ_giữa_chừng() {
    use flow_local::workspace::Workspace;
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    let root = std::env::var_os("FLOW_SCAN_ROOT").unwrap();
    let root = Path::new(&root);
    let number = |name| std::env::var(name).unwrap().parse::<usize>().unwrap();
    let mode = std::env::var("FLOW_SCAN_MODE").unwrap();
    assert!(matches!(mode.as_str(), "scan" | "cancel"));
    let count = number("FLOW_SCAN_FILES");
    let workers = number("FLOW_SCAN_WORKERS");
    let rounds = number("FLOW_SCAN_ROUNDS");
    assert!(matches!(workers, 1 | 4 | 8));
    assert!(count >= 1000 && rounds > 0);
    for round in 0..rounds {
        let ready = Barrier::new(workers);
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    ready.wait();
                    if mode == "scan" {
                        let started = Instant::now();
                        let found = Workspace::scan_with(root, || false, |_| {}).unwrap();
                        let elapsed = started.elapsed();
                        assert_eq!(found.files.len(), count);
                        eprintln!("scan round={round} us={}", elapsed.as_micros());
                        return;
                    }
                    let stop = AtomicBool::new(false);
                    let cancelled_at = std::sync::OnceLock::new();
                    let partial = Workspace::scan_with(
                        root,
                        || stop.load(Ordering::SeqCst),
                        |_| {
                            cancelled_at.get_or_init(Instant::now);
                            stop.store(true, Ordering::SeqCst);
                        },
                    )
                    .unwrap();
                    let delay = cancelled_at.get().unwrap().elapsed();
                    assert!(partial.files.len() < count);
                    eprintln!("cancel round={round} us={}", delay.as_micros());
                });
            }
        });
    }
}
