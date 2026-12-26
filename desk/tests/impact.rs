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

const C: Operation = Operation {
    session: 1,
    turn: 2,
    item: 1,
};

#[test]
fn hoàn_tác_một_phần_giữ_nguyên_phần_của_phiên_khác() {
    let mut journal = Journal::default();
    journal.record(change(A, 1, BASE, FIRST), PATCH).unwrap();
    journal.record(change(B, 2, FIRST, SECOND), OTHER).unwrap();
    let current = "timeout = 30\npermission = auto\n";
    journal
        .record(
            change(C, 3, SECOND, current),
            "@@ -1 +1 @@\n-timeout = 60\n+timeout = 30\n",
        )
        .unwrap();
    assert_eq!(journal.owner(X, 1, current), Ok(None));
    assert_eq!(journal.owner(X, 2, current), Ok(Some(B)));
}

#[test]
fn không_cho_phép_patch_nhận_vơ_dòng_không_đổi() {
    let mut journal = Journal::default();
    assert_eq!(
        journal.record(
            change(A, 1, BASE, FIRST),
            "@@ -1,2 +1,2 @@\n-timeout = 30\n-permission = ask\n+timeout = 60\n+permission = ask\n"
        ),
        Err(Failure::Patch)
    );
}

use flow_desk::impact::{Impact, Scope};
#[test]
fn một_phiên_nhiều_cây_và_task_gồm_cả_phiên_con() {
    let mut journal = Journal::default();
    let y = Target { tree: 2, ..X };
    journal.record(change(A, 1, BASE, FIRST), PATCH).unwrap();
    journal
        .record(
            Change {
                target: y,
                ..change(C, 1, BASE, FIRST)
            },
            PATCH,
        )
        .unwrap();
    journal.record(change(B, 2, FIRST, SECOND), OTHER).unwrap();
    assert_eq!(journal.history(Scope::Session(1)).count(), 2);
    assert_eq!(journal.history(Scope::Task(&[1, 2])).count(), 3);
    assert_eq!(
        journal
            .history(Scope::Turn {
                session: 1,
                turn: 2
            })
            .next()
            .unwrap()
            .tree,
        2
    );
    assert_eq!(journal.history(Scope::Worktree(1)).count(), 2);
    assert_eq!(
        journal
            .history(Scope::Worktree(2))
            .next()
            .unwrap()
            .changes()
            .collect::<Vec<_>>(),
        [(vec!["timeout = 30"], vec!["timeout = 60"])]
    );
    assert_eq!(
        journal.current(Scope::Session(1), X, SECOND).unwrap(),
        Impact {
            added: vec![(1, A)],
            removed: vec![(1, A)]
        }
    );
    assert_eq!(
        journal.current(Scope::Session(2), y, FIRST).unwrap(),
        Impact::default()
    );
    assert_eq!(journal.owner(y, 1, FIRST), Ok(Some(C)));
}

#[test]
fn sửa_chồng_giữ_lịch_sử_và_chỉ_gán_phần_còn_lại() {
    let mut journal = Journal::default();
    let third = "timeout = 120\npermission = ask\n";
    journal.record(change(A, 1, BASE, FIRST), PATCH).unwrap();
    journal
        .record(
            change(B, 2, FIRST, third),
            "@@ -1 +1 @@\n-timeout = 60\n+timeout = 120\n",
        )
        .unwrap();
    assert_eq!(
        journal.current(Scope::Session(1), X, third).unwrap(),
        Impact::default()
    );
    assert_eq!(journal.history(Scope::Session(1)).count(), 1);
    assert_eq!(journal.owner(X, 1, third), Ok(Some(B)));
    assert_eq!(journal.owner(X, 1, FIRST), Err(Failure::Unverified));
}

#[test]
fn chèn_xóa_và_dịch_dòng_vẫn_nhớ_phiên_gốc() {
    let mut journal = Journal::default();
    let extra = "log\ntimeout = 60\npermission = ask\n";
    journal.record(change(A, 1, BASE, FIRST), PATCH).unwrap();
    journal
        .record(change(B, 2, FIRST, extra), "@@ -0,0 +1 @@\n+log\n")
        .unwrap();
    assert_eq!(journal.owner(X, 2, extra), Ok(Some(A)));
    assert_eq!(journal.owner(X, 1, extra), Ok(Some(B)));
    journal
        .record(change(C, 3, extra, FIRST), "@@ -1 +0,0 @@\n-log\n")
        .unwrap();
    assert_eq!(
        journal.current(Scope::Session(2), X, FIRST).unwrap(),
        Impact::default()
    );
    assert_eq!(journal.owner(X, 1, FIRST), Ok(Some(A)));
}

#[test]
fn ngắt_nguồn_thì_dừng_gán_cây_cũ_và_không_trộn_với_cây_tái_tạo() {
    let mut journal = Journal::default();
    journal.record(change(A, 1, BASE, FIRST), PATCH).unwrap();
    assert_eq!(
        journal.record(change(B, 3, FIRST, SECOND), OTHER),
        Err(Failure::Revision)
    );
    assert_eq!(
        journal.record(change(B, 2, BASE, FIRST), PATCH),
        Err(Failure::Revision)
    );
    journal.interrupt(1);
    assert_eq!(journal.owner(X, 1, FIRST), Err(Failure::Unverified));
    assert_eq!(
        journal.record(change(B, 2, FIRST, SECOND), OTHER),
        Err(Failure::Unverified)
    );
    let y = Target { tree: 2, ..X };
    journal
        .record(
            Change {
                target: y,
                ..change(B, 1, BASE, FIRST)
            },
            PATCH,
        )
        .unwrap();
    assert_eq!(journal.owner(y, 1, FIRST), Ok(Some(B)));
    assert_eq!(journal.history(Scope::Session(1)).count(), 1);
}

#[test]
fn nhiều_khối_kiểm_tra_cả_khoảng_trống() {
    let mut journal = Journal::default();
    let old = "a\nb\nc\n";
    let new = "x\ny\nb\nz\n";
    let patch = "@@ -1 +1,2 @@\n-a\n+x\n+y\n@@ -3 +4 @@\n-c\n+z\n";
    assert_eq!(
        journal.record(change(A, 1, old, "x\ny\np\nz\n"), patch),
        Err(Failure::Patch)
    );
    journal.record(change(A, 1, old, new), patch).unwrap();
    assert_eq!(journal.owner(X, 3, new), Ok(None));
    assert_eq!(journal.owner(X, 4, new), Ok(Some(A)));
}

#[test]
fn giới_hạn_không_nhận_thêm_nhưng_giữ_bằng_chứng_cũ() {
    let mut journal = Journal::default();
    journal.record(change(A, 1, BASE, FIRST), PATCH).unwrap();
    assert_eq!(
        journal.record(change(B, 2, FIRST, &"a\n".repeat(8193)), OTHER),
        Err(Failure::Limit)
    );
    assert_eq!(
        journal.record(change(B, 2, FIRST, SECOND), &"X".repeat(262145)),
        Err(Failure::Limit)
    );
    assert_eq!(journal.owner(X, 1, FIRST), Ok(Some(A)));
}
