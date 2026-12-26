use flow_desk::impact::{Failure, Scope, Target};
use flow_desk::live_impact::LiveImpact;
use serde_json::{Value, json};
use std::path::Path;

const PATH: &str = "settings.txt";
const BASE: &str = "timeout = 30\npermission = ask\n";
const FIRST: &str = "timeout = 60\npermission = ask\n";
const BOTH: &str = "timeout = 60\npermission = auto\n";
const ONE: &str = "@@ -1,2 +1,2 @@\n-timeout = 30\n+timeout = 60\n permission = ask\n";
const TWO: &str = "@@ -1,2 +1,2 @@\n timeout = 60\n-permission = ask\n+permission = auto\n";

fn frame(thread: &str, method: &str, patch: &str) -> Value {
    json!({"method":method,"params":{"threadId":thread,"turnId":"t","turn":{"id":"t","status":"completed"},"item":{"id":"op","type":"fileChange","status":if method=="item/started"{"inProgress"}else{"completed"},"changes":[{"kind":{"type":"update","move_path":null},"path":"/repo/settings.txt","diff":patch}]}}})
}

fn send(stream: &mut LiveImpact, event: Value, after: &str) -> Result<usize, Failure> {
    stream.receive(event.to_string().as_bytes(), |tree, path| {
        assert_eq!((tree, path), (7, PATH));
        Ok(after.to_owned())
    })
}

fn setup() -> LiveImpact {
    let mut stream = LiveImpact::default();
    for (session, thread) in [(1, "a"), (2, "b")] {
        assert_eq!(
            stream.bind(session, thread, 7, Path::new("/repo"), &[(PATH, BASE)]),
            Ok(())
        );
        assert_eq!(
            send(&mut stream, frame(thread, "turn/started", ""), BASE),
            Ok(0)
        );
    }
    stream
}

#[test]
fn hai_luồng_trực_tiếp_không_cần_truyền_lại_bản_trước_hay_mã_thao_tác() {
    let mut stream = setup();
    for (thread, patch, after) in [("a", ONE, FIRST), ("b", TWO, BOTH)] {
        send(&mut stream, frame(thread, "item/started", patch), after).unwrap();
        assert_eq!(
            send(&mut stream, frame(thread, "item/completed", patch), after),
            Ok(1)
        );
        send(&mut stream, frame(thread, "turn/completed", ""), after).unwrap();
    }
    for id in [1, 2] {
        let result = stream
            .journal()
            .current(
                Scope::Session(id),
                Target {
                    tree: 7,
                    path: PATH,
                },
                BOTH,
            )
            .unwrap();
        assert_eq!(result.added.len(), 1);
        assert_eq!(result.added[0].0, id as usize);
    }
}

#[test]
fn ngắt_luồng_khóa_cả_đăng_ký_mới() {
    let mut stream = LiveImpact::default();
    stream.interrupt();
    assert_eq!(
        stream.bind(1, "a", 7, Path::new("/repo"), &[(PATH, BASE)]),
        Err(Failure::Unverified)
    );
}

#[test]
fn không_đổi_patch_giữa_hai_mốc() {
    let mut stream = setup();
    send(&mut stream, frame("a", "item/started", TWO), BASE).unwrap();
    assert_eq!(
        send(&mut stream, frame("a", "item/completed", ONE), FIRST),
        Err(Failure::Incomplete)
    );
}

#[test]
fn hai_phiên_ghi_chồng_thì_dừng_xác_nhận() {
    let mut stream = setup();
    send(&mut stream, frame("a", "item/started", ONE), BASE).unwrap();
    assert_eq!(
        send(&mut stream, frame("b", "item/started", TWO), FIRST),
        Err(Failure::Unverified)
    );
    assert_eq!(
        send(&mut stream, frame("a", "item/completed", ONE), FIRST),
        Err(Failure::Unverified)
    );
}

#[test]
fn thiếu_đầu_hoặc_cuối_thao_tác_không_được_đọc_tệp() {
    let mut stream = setup();
    assert_eq!(
        stream.receive(
            frame("a", "item/completed", ONE).to_string().as_bytes(),
            |_, _| panic!()
        ),
        Err(Failure::Incomplete)
    );
    let mut stream = setup();
    send(&mut stream, frame("a", "item/started", ONE), BASE).unwrap();
    assert_eq!(
        send(&mut stream, frame("a", "turn/completed", ""), FIRST),
        Err(Failure::Incomplete)
    );
}

#[test]
fn sai_phiên_lượt_hoặc_đích_không_được_đọc_tệp() {
    let mut event = frame("a", "item/started", ONE);
    event["params"]["turnId"] = json!("other");
    let mut outside = frame("a", "item/started", ONE);
    outside["params"]["item"]["changes"][0]["path"] = json!("/other/settings.txt");
    for (event, error) in [
        (event, Failure::Identity),
        (outside, Failure::Path),
        (frame("other", "item/started", ONE), Failure::Identity),
    ] {
        assert_eq!(
            setup().receive(event.to_string().as_bytes(), |_, _| panic!()),
            Err(error)
        );
    }
}

#[test]
fn sửa_ngoài_patch_chỉ_giữ_lịch_sử_đã_xác_minh() {
    let mut stream = setup();
    send(&mut stream, frame("a", "item/started", ONE), BASE).unwrap();
    send(&mut stream, frame("a", "item/completed", ONE), FIRST).unwrap();
    send(&mut stream, frame("b", "item/started", TWO), FIRST).unwrap();
    assert!(
        send(
            &mut stream,
            frame("b", "item/completed", TWO),
            "extra\ntimeout = 60\npermission = auto\n"
        )
        .is_err()
    );
    assert_eq!(stream.journal().history(Scope::Session(1)).count(), 1);
    assert_eq!(stream.journal().history(Scope::Session(2)).count(), 0);
    assert!(matches!(
        stream.journal().current(
            Scope::Session(1),
            Target {
                tree: 7,
                path: PATH
            },
            FIRST
        ),
        Err(Failure::Unverified)
    ));
}

#[test]
fn một_phiên_sửa_hai_cây_cùng_tên_tệp() {
    let mut stream = LiveImpact::default();
    let trees = [(7, "/repo"), (8, "/other")];
    for (tree, root) in trees {
        stream
            .bind(1, "a", tree, Path::new(root), &[(PATH, BASE)])
            .unwrap();
    }
    send(&mut stream, frame("a", "turn/started", ""), BASE).unwrap();
    for (tree, root) in trees {
        for method in ["item/started", "item/completed"] {
            let mut event = frame("a", method, ONE);
            event["params"]["item"]["id"] = json!(tree.to_string());
            event["params"]["item"]["changes"][0]["path"] = json!(format!("{root}/{PATH}"));
            stream
                .receive(event.to_string().as_bytes(), |id, path| {
                    assert_eq!((id, path), (tree, PATH));
                    Ok(FIRST.to_owned())
                })
                .unwrap();
        }
    }
    assert_eq!(stream.journal().history(Scope::Session(1)).count(), 2);
}

#[test]
fn tệp_thứ_hai_sai_thì_hủy_cả_lô() {
    let mut stream = LiveImpact::default();
    stream
        .bind(
            1,
            "a",
            7,
            Path::new("/repo"),
            &[(PATH, BASE), ("z.txt", BASE)],
        )
        .unwrap();
    send(&mut stream, frame("a", "turn/started", ""), BASE).unwrap();
    for method in ["item/started", "item/completed"] {
        let mut event = frame("a", method, ONE);
        let changes = event["params"]["item"]["changes"].as_array_mut().unwrap();
        let mut second = changes[0].clone();
        second["path"] = json!("/repo/z.txt");
        changes.push(second);
        let result = stream.receive(event.to_string().as_bytes(), |_, path| {
            Ok(if path == PATH { FIRST } else { BOTH }.to_owned())
        });
        if method == "item/started" {
            assert_eq!(result, Ok(0))
        } else {
            assert!(result.is_err())
        }
    }
    assert_eq!(stream.journal().history(Scope::Session(1)).count(), 0);
}

#[test]
fn thiếu_loại_sự_kiện_thì_không_thể_bỏ_qua() {
    for method in ["item/started", "item/completed"] {
        for kind in [Value::Null, json!(1), json!("")] {
            let mut event = frame("a", method, ONE);
            event["params"]["item"]["type"] = kind;
            let mut stream = setup();
            assert_eq!(send(&mut stream, event, BASE), Err(Failure::Incomplete));
            assert_eq!(
                send(&mut stream, frame("a", "turn/completed", ""), BASE),
                Err(Failure::Unverified)
            );
        }
    }
}

#[test]
fn đổi_kích_thước_hai_tệp_khi_đã_đầy_ngân_sách() {
    let mut stream = LiveImpact::default();
    let root = Path::new("/repo");
    let block = format!("{}\n", " ".repeat(256 * 1024 - 1));
    for i in 0..63 {
        stream
            .bind(1, "a", 7, root, &[(&format!("{i}.txt"), &block)])
            .unwrap();
    }
    stream
        .bind(
            1,
            "a",
            7,
            root,
            &[
                (PATH, "a\n"),
                ("z.txt", "bb\n"),
                ("padding.txt", &block[5..]),
            ],
        )
        .unwrap();
    send(&mut stream, frame("a", "turn/started", ""), BASE).unwrap();
    for method in ["item/started", "item/completed"] {
        let mut event = frame("a", method, "@@ -1 +1 @@\n-a\n+bb\n");
        let changes = event["params"]["item"]["changes"].as_array_mut().unwrap();
        let mut second = changes[0].clone();
        second["path"] = json!("/repo/z.txt");
        second["diff"] = json!("@@ -1 +1 @@\n-bb\n+a\n");
        changes.push(second);
        let result = stream.receive(event.to_string().as_bytes(), |_, path| {
            Ok(if path == PATH { "bb\n" } else { "a\n" }.to_owned())
        });
        assert_eq!(result, Ok(if method == "item/started" { 0 } else { 2 }));
    }
}

#[test]
fn thao_tác_không_chiếm_hạn_mức_lượt() {
    let mut stream = LiveImpact::default();
    stream
        .bind(1, "a", 7, Path::new("/repo"), &[(PATH, BASE)])
        .unwrap();
    send(&mut stream, frame("a", "turn/started", ""), BASE).unwrap();
    send(&mut stream, frame("a", "item/started", ONE), BASE).unwrap();
    send(&mut stream, frame("a", "item/completed", ONE), FIRST).unwrap();
    send(&mut stream, frame("a", "turn/completed", ""), FIRST).unwrap();
    for i in 2..=2048 {
        for method in ["turn/started", "turn/completed"] {
            let event =
                json!({"method":method,"params":{"threadId":"a","turn":{"id":i.to_string()}}});
            assert_eq!(send(&mut stream, event, FIRST), Ok(0));
        }
    }
    let extra = json!({"method":"turn/started","params":{"threadId":"a","turn":{"id":"extra"}}});
    assert_eq!(send(&mut stream, extra, FIRST), Err(Failure::Limit));
}
