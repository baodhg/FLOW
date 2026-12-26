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
            Ok(after.to_owned())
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
    assert!(changed.files[0].problem.is_some());
    assert!(changed.files[0].added.is_empty() && changed.files[0].removed.is_empty());
}
