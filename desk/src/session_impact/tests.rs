use super::*;
use serde_json::json;

const BASE: &str = "one\ntwo\n";
const FIRST: &str = "ONE\ntwo\n";
const BOTH: &str = "ONE\nTWO\n";
const PATH: &str = "sample.txt";

fn edit(
    link: &mut Link,
    thread: &str,
    root: &Path,
    first: bool,
    after: &str,
) -> Result<(), Failure> {
    let diff = if after == "new\ntwo\n" {
        "@@ -1,2 +1,2 @@\n-ONE\n+new\n two\n"
    } else if first {
        "@@ -1,2 +1,2 @@\n-one\n+ONE\n two\n"
    } else {
        "@@ -1,2 +1,2 @@\n ONE\n-two\n+TWO\n"
    };
    for method in [
        "turn/started",
        "item/started",
        "item/completed",
        "turn/completed",
    ] {
        let mut params = json!({"threadId":thread});
        if method.starts_with("turn/") {
            params["turn"] = json!({"id":"turn"})
        } else {
            params["turnId"] = json!("turn");
            params["item"] = json!({"id":"op","type":"fileChange","status":if method=="item/started"{"inProgress"}else{"completed"},"changes":[{"path":root.join(PATH),"kind":{"type":"update"},"diff":diff}]});
        }
        link.event(&json!({"method":method,"params":params}), |_| {
            Ok(Some(after.to_owned()))
        })?;
    }
    Ok(())
}

#[test]
fn hai_phiên_cùng_cây_xem_đúng_dòng_của_mình() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(41, &root).unwrap();
    let mut b = registry.join(42, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    b.track("b", PATH, BASE).unwrap();
    edit(&mut a, "a", &root, true, FIRST).unwrap();
    edit(&mut b, "b", &root, false, BOTH).unwrap();
    let left = a.review(PATH, BOTH).unwrap();
    assert_eq!(left.lines, [1]);
    assert_eq!(left.history, ["- one", "+ ONE"]);
    drop(a);
    let right = b.review(PATH, BOTH).unwrap();
    assert_eq!(right.lines, [2]);
    assert_eq!(right.history, ["- two", "+ TWO"]);
}

#[test]
fn cùng_đường_dẫn_nhưng_cây_được_tạo_lại_không_dùng_chung_mốc() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap().join("tree");
    std::fs::create_dir(&root).unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    edit(&mut a, "a", &root, true, FIRST).unwrap();
    std::fs::rename(&root, root.with_extension("old")).unwrap();
    std::fs::create_dir(&root).unwrap();
    assert!(registry.diff(1, &root).is_err());
    let mut b = registry.join(2, &root).unwrap();
    assert!(registry.diff(1, &root).is_err());
    b.track("b", PATH, BASE).unwrap();
    edit(&mut b, "b", &root, true, FIRST).unwrap();
    assert!(a.review(PATH, FIRST).is_err());
    assert_eq!(b.review(PATH, FIRST).unwrap().lines, [1]);
}

#[test]
fn phiên_khác_không_mượn_được_mã_luồng_hoặc_lịch_sử() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    let mut b = registry.join(2, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    assert_eq!(b.track("a", PATH, BASE), Err(Failure::Identity));
    b.track("b", PATH, BASE).unwrap();
    edit(&mut a, "a", &root, true, FIRST).unwrap();
    assert!(b.review(PATH, FIRST).is_err());
    assert_eq!(
        edit(&mut b, "a", &root, false, BOTH),
        Err(Failure::Identity)
    );
}

#[test]
fn mất_kết_nối_giữa_thao_tác_phải_đăng_ký_lại() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    let mut b = registry.join(2, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    b.track("b", PATH, BASE).unwrap();
    edit(&mut a, "a", &root, true, FIRST).unwrap();
    b.event(
        &json!({"method":"turn/started","params":{"threadId":"b","turn":{"id":"turn"}}}),
        |_| panic!(),
    )
    .unwrap();
    b.event(&json!({"method":"item/started","params":{"threadId":"b","turnId":"turn","item":{"id":"op","type":"fileChange","status":"inProgress","changes":[{"path":root.join(PATH),"kind":{"type":"update"},"diff":"pending"}]}}}),|_|panic!()).unwrap();
    assert!(a.review(PATH, FIRST).is_err());
    drop(b);
    assert!(a.review(PATH, FIRST).is_err());
    a.track("a", PATH, FIRST).unwrap();
    edit(&mut a, "a", &root, false, BOTH).unwrap();
    assert_eq!(a.review(PATH, BOTH).unwrap().lines, [2]);
}

#[test]
fn tiến_trình_con_có_đúng_danh_tính_mới_được_ghi() {
    const KEY: &str = "FLOW_TEST_IMPACT_SOCKET";
    if let Some(folder) = std::env::var_os(KEY) {
        let root = std::env::current_dir().unwrap();
        let mut b = Link::connect(&root, Path::new(&folder)).unwrap();
        b.track("b", PATH, FIRST).unwrap();
        edit(&mut b, "b", &root, false, BOTH).unwrap();
        assert_eq!(b.review(PATH, BOTH).unwrap().lines, [2]);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    edit(&mut a, "a", &root, true, FIRST).unwrap();
    let listener = Listener::bind(&root).unwrap();
    let wrong = std::os::unix::net::UnixStream::connect(root.join("impact")).unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!(
                "{}::tiến_trình_con_có_đúng_danh_tính_mới_được_ghi",
                module_path!().split_once("::").unwrap().1
            ),
        ])
        .stdout(std::process::Stdio::null())
        .env(KEY, &root)
        .env(
            super::IMPACT_SERVER_VARIABLE,
            std::process::id().to_string(),
        )
        .current_dir(&root)
        .spawn()
        .unwrap();
    listener.serve(&registry, 2, &root, child.id()).unwrap();
    assert!(child.wait().unwrap().success());
    drop(wrong);
    assert!(!root.join("impact").exists());
    assert_eq!(a.review(PATH, BOTH).unwrap().lines, [1]);
}

#[test]
fn ghi_đè_cùng_dòng_chỉ_còn_phiên_sau_nhưng_giữ_lịch_sử() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    let mut b = registry.join(2, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    b.track("b", PATH, BASE).unwrap();
    edit(&mut a, "a", &root, true, FIRST).unwrap();
    let now = "new\ntwo\n";
    edit(&mut b, "b", &root, false, now).unwrap();
    let previous = a.review(PATH, now).unwrap();
    assert!(previous.lines.is_empty());
    assert_eq!(previous.history, ["- one", "+ ONE"]);
    assert_eq!(b.review(PATH, now).unwrap().lines, [1]);
    assert!(a.review(PATH, FIRST).is_err());
    drop((a, b));
    let mut next = registry.join(3, &root).unwrap();
    next.track("a", PATH, BASE).unwrap();
    assert!(next.review(PATH, BASE).is_err());
}

#[test]
fn đăng_ký_lại_báo_mất_lịch_sử_và_quên_tệp_cũ() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    let mut b = registry.join(2, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    a.track("a", "other.txt", BASE).unwrap();
    b.track("b", PATH, BASE).unwrap();
    edit(&mut a, "a", &root, true, FIRST).unwrap();
    assert!(edit(&mut b, "b", &root, false, "unexpected\n").is_err());
    assert!(registry.diff(1, &root).is_err());
    assert!(registry.diff(2, &root).is_err());
    let _new = registry.join(3, &root).unwrap();
    assert!(registry.diff(3, &root).unwrap().files.is_empty());
    assert!(a.track("a", PATH, FIRST).unwrap());
    assert!(registry.diff(1, &root).unwrap().files.is_empty());
    assert!(registry.diff(2, &root).is_err());
    assert!(!a.registered("other.txt"));
    assert!(!a.track("a", "other.txt", BASE).unwrap());
}

#[test]
fn bảng_diff_tách_đúng_dòng_xóa_và_thêm_giữa_hai_tab() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    let mut b = registry.join(2, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    b.track("b", PATH, BASE).unwrap();
    edit(&mut a, "a", &root, true, FIRST).unwrap();
    edit(&mut b, "b", &root, false, BOTH).unwrap();
    std::fs::write(root.join(PATH), BOTH).unwrap();
    let left = registry.diff(1, &root).unwrap();
    let right = registry.diff(2, &root).unwrap();
    assert_eq!(left.files[0].added, [(1, "ONE".to_owned())]);
    assert_eq!(left.files[0].removed, [(1, "one".to_owned())]);
    assert_eq!(right.files[0].added, [(2, "TWO".to_owned())]);
    assert_eq!(right.files[0].removed, [(2, "two".to_owned())]);
    assert!(registry.diff(3, &root).is_err());
    let other = registry.join(3, &root).unwrap();
    assert!(registry.diff(3, &root).unwrap().files.is_empty());
    drop(other);
    assert!(registry.diff(3, &root).is_err());
    std::fs::write(root.join(PATH), "other\n").unwrap();
    let changed = registry.diff(1, &root).unwrap();
    assert_eq!(changed.files[0].problem, None);
    assert!(changed.files[0].added.is_empty() && changed.files[0].removed.is_empty());
    assert!(changed.files[0].outside > 0);
}

fn file_event(
    link: &mut Link,
    changes: Value,
    read: impl FnMut(&str) -> Result<Option<String>, Failure>,
) -> Result<usize, Failure> {
    thread_event(link, "a", changes, read)
}

fn thread_event(
    link: &mut Link,
    thread: &str,
    changes: Value,
    read: impl FnMut(&str) -> Result<Option<String>, Failure>,
) -> Result<usize, Failure> {
    link.event(
        &json!({"method":"turn/started","params":{"threadId":thread,"turn":{"id":"t"}}}),
        |_| panic!(),
    )?;
    let event = |method: &str, status: &str| json!({"method":method,"params":{"threadId":thread,"turnId":"t","item":{"type":"fileChange","id":"i","status":status,"changes":changes}}});
    link.event(&event("item/started", "inProgress"), |_| panic!())?;
    link.event(&event("item/completed", "completed"), read)
}

#[test]
fn chuyển_tệp_kèm_sửa_không_nhận_công_dòng_giữ_nguyên() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    a.track("a", "new.txt", None).unwrap();
    let dest = root.join("new.txt");
    std::fs::write(&dest, FIRST).unwrap();
    let patch = format!(
        "@@ -1,2 +1,2 @@\n-one\n+ONE\n two\n\n\nMoved to: {}",
        dest.display()
    );
    let changes =
        json!([{"path":root.join(PATH),"kind":{"type":"update","move_path":dest},"diff":patch}]);
    assert_eq!(file_event(&mut a, changes, |p| snapshot(&root, p)), Ok(2));
    let report = registry.diff(1, &root).unwrap();
    assert_eq!(report.files[0].status.as_deref(), Some("renamed"));
    assert_eq!(report.files[1].status.as_deref(), Some("deleted"));
    assert_eq!(report.files[0].added, [(1, "ONE".to_owned())]);
    assert_eq!(report.files[1].removed, [(1, "one".to_owned())]);
    assert_eq!(a.review("new.txt", FIRST).unwrap().lines, [1]);
}

#[test]
fn xóa_phải_mất_tệp_và_không_nhầm_với_tệp_trống() {
    for present in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let registry = SessionImpactRegistry::default();
        let mut a = registry.join(1, &root).unwrap();
        a.track("a", PATH, BASE).unwrap();
        if present {
            std::fs::write(root.join(PATH), "").unwrap();
        }
        let changes = json!([{"path":root.join(PATH),"kind":{"type":"delete"},"diff":BASE}]);
        let result = file_event(&mut a, changes, |p| snapshot(&root, p));
        if present {
            assert_eq!(result, Err(Failure::Revision));
        } else {
            assert_eq!(result, Ok(1));
            assert_eq!(registry.diff(1, &root).unwrap().files[0].removed.len(), 2);
            std::fs::write(root.join(PATH), "").unwrap();
            let file = &registry.diff(1, &root).unwrap().files[0];
            assert_eq!((file.status.as_deref(), file.outside), (None, 1));
        }
    }
}

#[test]
fn không_chấp_nhận_đích_chưa_đăng_ký_hoặc_đi_qua_liên_kết() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    let changes = json!([{"path":root.join(PATH),"kind":{"type":"update","move_path":root.join("other.txt")},"diff":"invalid"}]);
    assert_eq!(
        file_event(&mut a, changes, |_| panic!()),
        Err(Failure::Path)
    );
    std::os::unix::fs::symlink(&root, root.join("alias")).unwrap();
    for path in [
        "alias/missing.txt",
        "alias/unknown/missing.txt",
        ".env",
        "../outside",
    ] {
        assert!(snapshot(&root, path).is_err());
    }
    assert_eq!(snapshot(&root, "unknown/missing.txt"), Ok(None));
}

#[test]
fn đọc_mốc_dotfile_và_lockfile_nhưng_từ_chối_secret_thư_mục_git_và_tệp_bị_ignore() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for folder in [".git", ".github/workflows", "build"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    std::fs::write(root.join(".gitignore"), "debug.txt\n").unwrap();
    let large = "x\n".repeat(20_000);
    for (path, text) in [
        (".github/workflows/ci.yml", BASE),
        (".eslintrc", BASE),
        ("Cargo.lock", BASE),
        ("build/out.txt", BASE),
        ("package-lock.json", &large),
    ] {
        std::fs::write(root.join(path), text).unwrap();
        assert_eq!(snapshot(&root, path), Ok(Some(text.to_owned())), "{path}");
    }
    for path in [
        ".git/config",
        ".GIT/config",
        ".env",
        ".ENV",
        ".npmrc",
        "debug.txt",
    ] {
        std::fs::write(root.join(path), BASE).unwrap();
        assert!(snapshot(&root, path).is_err(), "{path}");
    }
}

#[test]
fn chuyển_nguyên_tệp_và_tạo_tệp_trống_vẫn_có_trạng_thái_dù_không_có_dòng() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    a.track("a", PATH, BASE).unwrap();
    a.track("a", "new.txt", None).unwrap();
    a.track("a", "empty.txt", None).unwrap();
    let dest = root.join("new.txt");
    std::fs::write(&dest, BASE).unwrap();
    std::fs::write(root.join("empty.txt"), "").unwrap();
    let changes = json!([
        {"path":root.join(PATH),"kind":{"type":"update","move_path":dest},"diff":format!("\n\nMoved to: {}",dest.display())},
        {"path":root.join("empty.txt"),"kind":{"type":"add"},"diff":""}
    ]);
    assert_eq!(file_event(&mut a, changes, |p| snapshot(&root, p)), Ok(3));
    let report = registry.diff(1, &root).unwrap();
    assert_eq!(
        report
            .files
            .iter()
            .map(|file| file.status.as_deref())
            .collect::<Vec<_>>(),
        [Some("added"), Some("renamed"), Some("deleted")]
    );
    assert!(
        report
            .files
            .iter()
            .all(|file| file.added.is_empty() && file.removed.is_empty() && file.problem.is_none())
    );
}

#[test]
fn nội_dung_tạo_sai_không_ghi_một_phần_lô() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    a.track("a", "a.txt", None).unwrap();
    a.track("a", "b.txt", None).unwrap();
    let changes = json!([
        {"path":root.join("a.txt"),"kind":{"type":"add"},"diff":BASE},
        {"path":root.join("b.txt"),"kind":{"type":"add"},"diff":FIRST}
    ]);
    assert_eq!(
        file_event(&mut a, changes, |_| Ok(Some(BASE.into()))),
        Err(Failure::Patch)
    );
    assert_eq!(registry.diff(1, &root).err(), Some(Failure::HistoryReset));
    a.track("a", "a.txt", None).unwrap();
    assert!(registry.diff(1, &root).unwrap().files.is_empty());
}

#[test]
fn chuyển_tệp_tự_theo_dòng_còn_thuộc_phiên_và_từ_chối_phiên_khác() {
    for registered in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let registry = SessionImpactRegistry::default();
        let mut editor = registry.join(1, &root).unwrap();
        let mut mover = registry.join(2, &root).unwrap();
        let path = "dest.txt";
        editor.track("b", PATH, BASE).unwrap();
        mover.track("a", PATH, BASE).unwrap();
        mover.track("a", path, None).unwrap();
        if registered {
            editor.track("b", path, None).unwrap();
        }
        edit(&mut editor, "b", &root, true, FIRST).unwrap();
        let dest = root.join(path);
        let moved = "ONE\nONE\nTWO\n";
        std::fs::write(&dest, moved).unwrap();
        let patch = format!(
            "@@ -1,2 +1,3 @@\n+ONE\n ONE\n-two\n+TWO\n\n\nMoved to: {}",
            dest.display()
        );
        let changes = json!([{"path":root.join(PATH),"kind":{"type":"update","move_path":dest},"diff":patch}]);
        assert_eq!(
            file_event(&mut mover, changes, |p| snapshot(&root, p)),
            Ok(2)
        );
        assert_eq!(mover.review(path, moved).unwrap().lines, [1, 3]);
        assert!(editor.review(PATH, None).unwrap().lines.is_empty());
        let mut outsider = registry.join(3, &root).unwrap();
        outsider.track("c", PATH, None).unwrap();
        assert!(outsider.follow(path, false).is_err());
        assert!(outsider.follow(path, true).is_err());
        assert!(outsider.review(path, moved).is_err());
        assert!(registry.diff(3, &root).unwrap().files.is_empty());
        let report = registry.diff(1, &root).unwrap();
        let file = report.files.iter().find(|file| file.path == path).unwrap();
        editor.follow(path, false).unwrap();
        assert_eq!(editor.review(path, moved).unwrap().lines, [2]);
        assert_eq!(editor.registered(path), registered);
        assert_eq!(file.status.as_deref(), Some("modified"));
        assert_eq!(file.added, [(2, "ONE".into())]);
        std::fs::write(&dest, BASE).unwrap();
        let report = registry.diff(1, &root).unwrap();
        let file = report.files.iter().find(|file| file.path == path).unwrap();
        assert!(file.added.is_empty() && file.outside > 0);
    }
}

#[test]
fn chuyển_hai_lần_rồi_ghi_đè_thì_chỉ_còn_tác_giả_cuối() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut editor = registry.join(1, &root).unwrap();
    editor.track("b", PATH, BASE).unwrap();
    edit(&mut editor, "b", &root, true, FIRST).unwrap();
    for (id, thread, source, target) in [
        (2, "c", PATH, "middle.txt"),
        (3, "d", "middle.txt", "end.txt"),
    ] {
        let mut mover = registry.join(id, &root).unwrap();
        mover.track(thread, source, FIRST).unwrap();
        mover.track(thread, target, None).unwrap();

        let dest = root.join(target);
        let changes = json!([{"path":root.join(source),"kind":{"type":"update","move_path":dest},"diff":format!("\n\nMoved to: {}",dest.display())}]);
        assert_eq!(
            thread_event(&mut mover, thread, changes, |path| Ok(
                (path == target).then(|| FIRST.to_owned())
            )),
            Ok(2)
        );
        assert_eq!(editor.review(target, FIRST).unwrap().lines, [1]);
        assert!(mover.review(target, FIRST).unwrap().lines.is_empty());
    }
    let mut writer = registry.join(4, &root).unwrap();
    writer.track("e", "end.txt", FIRST).unwrap();
    let changes = json!([{"path":root.join("end.txt"),"kind":{"type":"update"},"diff":"@@ -1,2 +1,2 @@\n-ONE\n+new\n two\n"}]);
    let now = "new\ntwo\n";
    assert_eq!(
        thread_event(&mut writer, "e", changes, |_| Ok(Some(now.into()))),
        Ok(1)
    );
    assert_eq!(writer.review("end.txt", now).unwrap().lines, [1]);
    assert!(editor.follow("end.txt", false).is_err());
    assert!(editor.review("end.txt", now).is_err());
    assert_eq!(
        editor.review(PATH, None).unwrap().history,
        ["- one", "+ ONE"]
    );
    assert_eq!(registry.diff(1, &root).unwrap().files.len(), 1);
}

#[test]
fn chỉ_tự_theo_đích_vắng_từ_nguồn_đã_đăng_ký() {
    for (target, exists, allowed) in [
        ("dest.txt", false, true),
        ("taken.txt", true, false),
        ("../other.txt", false, false),
        (".env", false, false),
        ("alias/file.txt", false, false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let registry = SessionImpactRegistry::default();
        let mut mover = registry.join(1, &root).unwrap();
        mover.track("a", PATH, BASE).unwrap();
        std::os::unix::fs::symlink(&root, root.join("alias")).unwrap();
        let dest = root.join(target);
        if exists {
            std::fs::write(&dest, "").unwrap();
        }
        let changes = json!([{"path":root.join(PATH),"kind":{"type":"update","move_path":dest},"diff":format!("\n\nMoved to: {}",dest.display())}]);
        let result = file_event(&mut mover, changes, |path| {
            assert!(allowed);
            Ok((path == target).then(|| BASE.to_owned()))
        });
        if allowed {
            assert_eq!(result, Ok(2));
            assert_eq!(
                mover.review(target, BASE).unwrap().history,
                ["Moved from: sample.txt"]
            );
        } else {
            assert!(result.is_err());
            assert!(!mover.registered(target));
        }
    }
}

#[test]
fn sửa_tiếp_đích_chưa_xem_diff_không_cần_đăng_ký_lại() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut editor = registry.join(1, &root).unwrap();
    let mut mover = registry.join(2, &root).unwrap();
    editor.track("b", PATH, BASE).unwrap();
    mover.track("a", PATH, BASE).unwrap();
    edit(&mut editor, "b", &root, true, FIRST).unwrap();
    let dest = root.join("new.txt");
    let changes = json!([{"path":root.join(PATH),"kind":{"type":"update","move_path":dest},"diff":format!("\n\nMoved to: {}",dest.display())}]);
    file_event(&mut mover, changes, |path| {
        Ok((path == "new.txt").then(|| FIRST.into()))
    })
    .unwrap();
    let update = json!([{"path":dest,"kind":{"type":"update"},"diff":"@@ -1,2 +1,2 @@\n ONE\n-two\n+TWO\n"}]);
    assert_eq!(
        thread_event(&mut editor, "b", update, |_| Ok(Some(BOTH.into()))),
        Ok(1)
    );
    assert_eq!(editor.review("new.txt", BOTH).unwrap().lines, [1, 2]);
    assert!(mover.review("new.txt", BOTH).unwrap().lines.is_empty());
}

#[test]
fn tự_lấy_mốc_cả_lô_tạo_xóa_chuyển_không_cần_đăng_ký() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut link = registry.join(1, &root).unwrap();
    std::fs::write(root.join(PATH), BASE).unwrap();
    std::fs::write(root.join("old.txt"), FIRST).unwrap();
    let dest = root.join("dest.txt");
    let changes = json!([
        {"kind":{"type":"delete"},"path":root.join("old.txt"),"diff":FIRST},
        {"kind":{"type":"add"},"path":root.join("created.txt"),"diff":"new\n"},
        {"kind":{"type":"update","move_path":dest},"path":root.join(PATH),"diff":format!("\n\nMoved to: {}",dest.display())}
    ]);
    link.event(
        &json!({"method":"turn/started","params":{"threadId":"a","turn":{"id":"t"}}}),
        |_| panic!(),
    )
    .unwrap();
    let event = |method: &str, status: &str| json!({"method":method,"params":{"threadId":"a","turnId":"t","item":{"id":"i","type":"fileChange","status":status,"changes":changes}}});
    link.event(&event("item/started", "inProgress"), |path| {
        snapshot(&root, path)
    })
    .unwrap();
    assert!(registry.diff(1, &root).unwrap().files.is_empty());
    std::fs::remove_file(root.join("old.txt")).unwrap();
    std::fs::write(root.join("created.txt"), "new\n").unwrap();
    std::fs::rename(root.join(PATH), &dest).unwrap();
    assert_eq!(
        link.event(&event("item/completed", "completed"), |path| snapshot(
            &root, path
        )),
        Ok(4)
    );
    let diff = registry.diff(1, &root).unwrap();
    assert_eq!(diff.files.len(), 4);
    assert!(diff.files.iter().all(|file| file.problem.is_none()));
    assert_eq!(
        link.review("old.txt", None).unwrap().history,
        ["Deleted file", "- ONE", "- two"]
    );
    assert_eq!(link.review("created.txt", "new\n").unwrap().lines, [1]);
}

#[test]
fn không_tự_đọc_đường_dẫn_cấm_hoặc_sự_kiện_sai_lượt() {
    for (name, turn) in [
        ("../out", "t"),
        (".env", "t"),
        ("a/../b", "t"),
        (PATH, "wrong"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let registry = SessionImpactRegistry::default();
        let mut link = registry.join(1, &root).unwrap();
        link.event(
            &json!({"method":"turn/started","params":{"threadId":"a","turn":{"id":"t"}}}),
            |_| panic!(),
        )
        .unwrap();
        let frame = json!({"method":"item/started","params":{"threadId":"a","turnId":turn,"item":{"type":"fileChange","id":"op","status":"inProgress","changes":[{"kind":{"type":"update"},"path":root.join(name),"diff":"invalid"}]}}});
        assert!(link.event(&frame, |_| panic!()).is_err());
        assert!(!link.tracking());
    }
}

struct Codex {
    link: Link,
    root: PathBuf,
}

impl Codex {
    fn turn(&mut self, method: &str, turn: &str) {
        let frame = json!({"method":method,"params":{"threadId":"codex","turn":{"id":turn}}});
        self.link.event(&frame, |_| Err(Failure::Path)).unwrap();
    }

    fn change(&mut self, turn: &str, path: &str, kind: &str, diff: &str, after: &str) {
        let target = self.root.join(path);
        for method in ["item/started", "item/completed"] {
            let changes = json!([{"path":target,"kind":{"type":kind},"diff":diff}]);
            let status = if method == "item/started" {
                "inProgress"
            } else {
                std::fs::write(&target, after).unwrap();
                "completed"
            };
            let item = json!({"id":format!("{turn}-{path}"),"type":"fileChange","status":status,"changes":changes});
            let params = json!({"threadId":"codex","turnId":turn,"item":item});
            let root = self.root.clone();
            self.link
                .event(&json!({"method":method,"params":params}), |p| {
                    snapshot(&root, p)
                })
                .unwrap();
        }
    }
}

#[test]
fn codex_tự_đổi_nhánh_giữa_lượt_vẫn_giữ_lịch_sử_của_cả_hai_nhánh() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let git = |args: &[&str]| {
        let done = std::process::Command::new("git")
            .current_dir(&root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .status();
        assert!(done.unwrap().success(), "git {args:?}");
    };
    std::fs::write(root.join(PATH), BASE).unwrap();
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "base"]);
    git(&["switch", "-qc", "feat/a"]);
    let registry = SessionImpactRegistry::default();
    let mut codex = Codex {
        link: registry.join(1, &root).unwrap(),
        root: root.clone(),
    };
    let top = "@@ -1,2 +1,2 @@\n-one\n+ONE\n two\n";
    let bottom = "@@ -1,2 +1,2 @@\n one\n-two\n+TWO\n";
    codex.turn("turn/started", "t1");
    codex.change("t1", PATH, "update", top, FIRST);
    codex.change("t1", "new.txt", "add", "a\n", "a\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "a"]);
    git(&["switch", "-qc", "feat/b", "main"]);
    codex.turn("turn/completed", "t1");
    codex.turn("turn/started", "t2");
    codex.change("t2", PATH, "update", bottom, "one\nTWO\n");
    codex.change("t2", "new.txt", "add", "b\n", "b\n");

    type Shown<'a> = (String, Vec<(usize, String)>, Option<&'a str>);
    fn paths(files: &[diff::FileDiff]) -> Vec<Shown<'_>> {
        files
            .iter()
            .map(|file| {
                (
                    file.path.clone(),
                    file.added.clone(),
                    file.status.as_deref(),
                )
            })
            .collect()
    }
    let on_a = [
        (
            "new.txt".to_owned(),
            vec![(1, "a".to_owned())],
            Some("added"),
        ),
        (
            PATH.to_owned(),
            vec![(1, "ONE".to_owned())],
            Some("modified"),
        ),
    ];
    let on_b = [
        (
            "new.txt".to_owned(),
            vec![(1, "b".to_owned())],
            Some("added"),
        ),
        (
            PATH.to_owned(),
            vec![(2, "TWO".to_owned())],
            Some("modified"),
        ),
    ];
    let report = registry.diff(1, &root).unwrap();
    assert_eq!(paths(&report.files), on_b);
    assert_eq!(report.elsewhere[0].branch, "feat/a");
    assert_eq!(paths(&report.elsewhere[0].files), on_a);

    let trees = [root.clone()];
    let owners = |branch, text| registry.owners(&trees, branch, PATH, text);
    assert_eq!(
        owners("feat/a", Some(FIRST)),
        BTreeMap::from([(1, vec![1])])
    );
    assert_eq!(
        owners("feat/b", Some("one\nTWO\n")),
        BTreeMap::from([(1, vec![2])])
    );
    assert!(owners("main", Some(BASE)).is_empty());

    git(&["add", "."]);
    git(&["commit", "-qm", "b"]);
    git(&["switch", "-q", "feat/a"]);
    codex.change("t2", "late.txt", "add", "c\n", "c\n");
    codex.turn("turn/completed", "t2");
    let report = registry.diff(1, &root).unwrap();
    assert_eq!(paths(&report.files)[1..], on_a);
    assert_eq!(report.files[0].path, "late.txt");
    assert_eq!(report.elsewhere[0].branch, "feat/b");
    assert_eq!(paths(&report.elsewhere[0].files), on_b);
}

fn now_ms() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_millis() as u64
}

fn reported_after_write(
    (link, thread): (&mut Link, &str),
    root: &Path,
    turn: &str,
    changes: Value,
    started: u64,
) -> Result<usize, Failure> {
    let read = |path: &str| snapshot(root, path);
    let whole =
        |method: &str| json!({"method":method,"params":{"threadId":thread,"turn":{"id":turn}}});
    let item = |method: &str, status: &str| json!({"method":method,"params":{"threadId":thread,"turnId":turn,"item":{"type":"fileChange","id":turn,"status":status,"changes":changes,"startedAtMs":started}}});
    link.event(&whole("turn/started"), read)?;
    link.event(&item("item/started", "inProgress"), read)?;
    let count = link.event(&item("item/completed", "completed"), read)?;
    link.event(&whole("turn/completed"), read)?;
    Ok(count)
}

fn update(root: &Path, path: &str, diff: &str) -> Value {
    json!([{"path":root.join(path),"kind":{"type":"update","move_path":null},"diff":diff}])
}

#[test]
fn codex_ghi_xong_trước_khi_desk_kịp_đọc_vẫn_đúng_dòng_của_từng_phiên() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let write = |text: &str| std::fs::write(root.join(PATH), text).unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    let mut b = registry.join(2, &root).unwrap();
    write("1\nA\n3\n4\n5\n6\n");
    let first = update(&root, PATH, "@@ -1,3 +1,3 @@\n 1\n-2\n+A\n 3\n");
    assert_eq!(
        reported_after_write((&mut a, "a"), &root, "t1", first, now_ms()),
        Ok(1)
    );
    write("1\nA\n3\nB\n5\n6\n");
    let second = update(&root, PATH, "@@ -3,3 +3,3 @@\n 3\n-4\n+B\n 5\n");
    assert_eq!(
        reported_after_write((&mut b, "b"), &root, "t1", second, now_ms()),
        Ok(1)
    );
    let last = "1\nA\n3\nB\n5\n6\nC\n";
    write(last);
    let third = update(&root, PATH, "@@ -6 +6,2 @@\n 6\n+C\n");
    assert_eq!(
        reported_after_write((&mut a, "a"), &root, "t2", third, now_ms()),
        Ok(1)
    );
    assert_eq!(a.review(PATH, last).unwrap().lines, [2, 7]);
    assert_eq!(a.review(PATH, last).unwrap().history, ["- 2", "+ A", "+ C"]);
    assert_eq!(b.review(PATH, last).unwrap().lines, [4]);
}

#[test]
fn người_sửa_giữa_hai_lần_codex_ghi_không_làm_mất_dấu_và_không_bị_gán() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let write = |text: &str| std::fs::write(root.join(PATH), text).unwrap();
    let registry = SessionImpactRegistry::default();
    let mut a = registry.join(1, &root).unwrap();
    write("1\nA\n3\n4\n5\n");
    let first = update(&root, PATH, "@@ -1,3 +1,3 @@\n 1\n-2\n+A\n 3\n");
    reported_after_write((&mut a, "a"), &root, "t1", first, now_ms()).unwrap();
    write("1\nA\nME\n4\nB\n");
    let second = update(&root, PATH, "@@ -4,2 +4,2 @@\n 4\n-5\n+B\n");
    assert_eq!(
        reported_after_write((&mut a, "a"), &root, "t2", second, now_ms()),
        Ok(1)
    );
    let view = a.review(PATH, "1\nA\nME\n4\nB\n").unwrap();
    assert_eq!(view.lines, [2, 5]);
    assert_eq!(view.history, ["- 2", "+ A", "- 5", "+ B"]);
}

#[test]
fn codex_tạo_xóa_chuyển_xong_trước_khi_desk_đọc_vẫn_được_ghi() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut link = registry.join(1, &root).unwrap();
    let started = now_ms();
    std::fs::write(root.join("made.txt"), "new\n").unwrap();
    std::fs::write(root.join("dest.txt"), FIRST).unwrap();
    let dest = root.join("dest.txt");
    let moved = format!(
        "@@ -1,2 +1,2 @@\n-one\n+ONE\n two\n\n\nMoved to: {}",
        dest.display()
    );
    let changes = json!([
        {"kind":{"type":"delete"},"path":root.join("gone.txt"),"diff":BASE},
        {"kind":{"type":"add"},"path":root.join("made.txt"),"diff":"new\n"},
        {"kind":{"type":"update","move_path":dest},"path":root.join(PATH),"diff":moved}
    ]);
    assert_eq!(
        reported_after_write((&mut link, "a"), &root, "t", changes, started),
        Ok(4)
    );
    let history =
        |path: &str, text: Option<&str>, link: &mut Link| link.review(path, text).unwrap();
    assert_eq!(
        history("gone.txt", None, &mut link).history,
        ["Deleted file", "- one", "- two"]
    );
    assert_eq!(history("made.txt", Some("new\n"), &mut link).lines, [1]);
    assert_eq!(history("dest.txt", Some(FIRST), &mut link).lines, [1]);
}

#[test]
fn tệp_có_từ_trước_bị_ghi_đè_không_được_coi_là_tạo_mới() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut link = registry.join(1, &root).unwrap();
    std::fs::write(root.join(PATH), "old\n").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    let started = now_ms();
    std::fs::write(root.join(PATH), "new\n").unwrap();
    let changes = json!([{"kind":{"type":"add"},"path":root.join(PATH),"diff":"new\n"}]);
    assert_eq!(
        reported_after_write((&mut link, "a"), &root, "t", changes, started),
        Err(Failure::Path)
    );
}

#[test]
fn bản_vá_không_khớp_tệp_trên_đĩa_thì_vẫn_từ_chối() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let registry = SessionImpactRegistry::default();
    let mut link = registry.join(1, &root).unwrap();
    std::fs::write(root.join(PATH), "1\nother\n3\n").unwrap();
    let changes = update(&root, PATH, "@@ -1,3 +1,3 @@\n 1\n-2\n+A\n 3\n");
    assert_eq!(
        reported_after_write((&mut link, "a"), &root, "t", changes, now_ms()),
        Err(Failure::Patch)
    );
}
