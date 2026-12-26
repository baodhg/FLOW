use flow_desk::impact::{Change, Journal, Operation, Target};

const X: Target<'static> = Target {
    tree: 1,
    path: "src/main.rs",
};
const A: Operation = Operation {
    session: 1,
    turn: 1,
    item: 1,
};
const B: Operation = Operation {
    session: 2,
    turn: 1,
    item: 1,
};
const BASE: &str = "timeout = 30\npermission = ask\n";
const FIRST: &str = "timeout = 60\npermission = ask\n";
const SECOND: &str = "timeout = 60\npermission = auto\n";

fn change<'a>(operation: Operation, revision: u64, before: &'a str, after: &'a str) -> Change<'a> {
    Change {
        operation,
        target: X,
        revision,
        before,
        after,
    }
}

#[test]
fn hai_phiên_sửa_hai_dòng_liền_nhau_không_nhận_nhầm_phần_của_nhau() {
    let mut journal = Journal::default();
    journal.record(change(A, 1, BASE, FIRST), PATCH).unwrap();
    journal.record(change(B, 2, FIRST, SECOND), OTHER).unwrap();
    assert_eq!(journal.owner(X, 1, SECOND), Ok(Some(A)));
    assert_eq!(journal.owner(X, 2, SECOND), Ok(Some(B)));
}

#[test]
fn hoàn_tác_trả_dòng_về_mốc_gốc() {
    let mut journal = Journal::default();
    journal.record(change(A, 1, BASE, FIRST), PATCH).unwrap();
    journal
        .record(
            change(B, 2, FIRST, BASE),
            "@@ -1 +1 @@
-timeout = 60
+timeout = 30
",
        )
        .unwrap();
    assert_eq!(journal.owner(X, 1, BASE), Ok(None));
}

use flow_desk::impact::{CodexReceipt, Failure};
use std::path::Path;

fn receipt() -> CodexReceipt<'static> {
    CodexReceipt {
        thread: "first",
        turn: "turn-1",
        item: "op-1",
        root: Path::new("/fixture"),
    }
}

const PATCH: &str = "@@ -1,2 +1,2 @@\n-timeout = 30\n+timeout = 60\n permission = ask\n";
const OTHER: &str = "@@ -1,2 +1,2 @@\n timeout = 60\n-permission = ask\n+permission = auto\n";
fn event(thread: &str, patch: &str) -> serde_json::Value {
    serde_json::json!({"method":"item/completed","params":{
        "threadId":thread,"turnId":"turn-1","item":{"id":"op-1","type":"fileChange","status":"completed",
        "changes":[{"path":"/fixture/src/main.rs","kind":{"type":"update","move_path":null},"diff":patch}]}}})
}

#[test]
fn hai_luồng_codex_cùng_mã_lượt_và_thao_tác_vẫn_tách_được() {
    let mut journal = Journal::default();
    let first = event("first", PATCH).to_string();
    let second = event("second", OTHER).to_string();
    journal
        .record_codex(receipt(), change(A, 1, BASE, FIRST), first.as_bytes())
        .unwrap();
    journal
        .record_codex(
            CodexReceipt {
                thread: "second",
                ..receipt()
            },
            change(B, 2, FIRST, SECOND),
            second.as_bytes(),
        )
        .unwrap();
    assert_eq!(journal.owner(X, 1, SECOND), Ok(Some(A)));
    assert_eq!(journal.owner(X, 2, SECOND), Ok(Some(B)));
}

#[test]
fn từ_chối_sự_kiện_lỗi_lệch_đích_hoặc_thiếu_bằng_chứng() {
    let mut journal = Journal::default();
    let mut record = |e: serde_json::Value| {
        journal.record_codex(
            receipt(),
            change(A, 1, BASE, FIRST),
            e.to_string().as_bytes(),
        )
    };
    let mut message = event("first", PATCH);
    message["params"]["item"]["status"] = "failed".into();
    assert_eq!(record(message), Err(Failure::Incomplete));
    assert_eq!(record(event("wrong", PATCH)), Err(Failure::Identity));
    let mut message = event("first", PATCH);
    message["params"]["item"]["changes"][0]["path"] = "/other/src/main.rs".into();
    assert_eq!(record(message), Err(Failure::Path));
    assert_eq!(record(event("first", OTHER)), Err(Failure::Patch));
    assert_eq!(record(event("first", PATCH)), Ok(()));
    assert_eq!(record(event("first", PATCH)), Err(Failure::Duplicate));
}

#[test]
fn không_nhận_phần_ngoài_patch_hoặc_đường_dẫn_nhạy_cảm() {
    let mut journal = Journal::default();
    for path in [
        "../main.rs",
        "/tmp/other",
        "a//b",
        "config/.env",
        "src/./file",
        ".git/config",
    ] {
        assert_eq!(
            journal.record(
                Change {
                    target: Target { path, ..X },
                    ..change(A, 1, BASE, FIRST)
                },
                PATCH
            ),
            Err(Failure::Path)
        );
    }
    assert_eq!(
        journal.record(change(A, 1, BASE, SECOND), PATCH),
        Err(Failure::Patch)
    );
    assert_eq!(
        journal.record(change(A, 1, BASE, "API_KEY=abcdefghijk12345\n"), PATCH),
        Err(Failure::Sensitive)
    );
    for patch in [
        "",
        "@@ -2 +1 @@\n-a\n+b",
        "@@ -0 +1 @@\n-a\n+b",
        "@@ -1,999999 +1 @@\n-a\n+b",
    ] {
        assert_eq!(
            journal.record(change(A, 1, BASE, FIRST), patch),
            Err(Failure::Patch)
        );
    }
}
