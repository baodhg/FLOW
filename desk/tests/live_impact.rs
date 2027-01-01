use flow_desk::impact::{Failure, Scope, Target};
use flow_desk::live_impact::{EditEvent, FilePatch, LiveImpact, Phase};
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
fn mốc_lặp_sai_lượt_hoặc_lô_không_hợp_lệ_thì_nêu_đúng_lỗi_và_không_đọc_tệp() {
    const SAME: &str = "/repo/settings.txt";
    const OTHER: &str = "/second/settings.txt";
    let turn = |turn, phase| EditEvent::Turn {
        thread: "a",
        turn,
        phase,
    };
    let edit = |item, paths: &[&'static str]| EditEvent::Files {
        thread: "a",
        turn: "t",
        item,
        phase: Phase::Start,
        files: paths
            .iter()
            .map(|&path| FilePatch { path, diff: ONE })
            .collect(),
    };
    let cases: [(Vec<EditEvent>, Failure); 9] = [
        (vec![turn("t", Phase::Start)], Failure::Duplicate),
        (vec![turn("next", Phase::Start)], Failure::Duplicate),
        (
            vec![turn("t", Phase::Finish), turn("t", Phase::Start)],
            Failure::Duplicate,
        ),
        (vec![turn("next", Phase::Finish)], Failure::Identity),
        (
            vec![edit("op", &[SAME]), edit("op", &[SAME])],
            Failure::Incomplete,
        ),
        (
            vec![edit("op", &[SAME]), edit("op2", &[SAME])],
            Failure::Unverified,
        ),
        (vec![edit("op", &[SAME, SAME])], Failure::Duplicate),
        (vec![edit("op", &[])], Failure::Incomplete),
        (vec![edit("op", &[SAME, OTHER])], Failure::Identity),
    ];
    for (at, (mut events, error)) in cases.into_iter().enumerate() {
        let mut stream = setup();
        stream
            .bind(1, "a", 8, Path::new("/second"), &[(PATH, BASE)])
            .unwrap();
        let last = events.pop().unwrap();
        for event in events {
            assert_eq!(stream.receive_event(event, |_, _| panic!()), Ok(0), "{at}");
        }
        assert_eq!(
            stream.receive_event(last, |_, _| panic!()),
            Err(error),
            "{at}"
        );
        assert_eq!(
            stream.receive_event(turn("later", Phase::Start), |_, _| panic!()),
            Err(Failure::Unverified),
            "{at}"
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

#[test]
fn hai_nguồn_cùng_tệp_giữ_đúng_dòng_của_từng_phiên() {
    use flow_desk::live_impact::{EditEvent, FilePatch, Phase};
    let mut stream = setup();
    for phase in [Phase::Start, Phase::Finish] {
        let event = EditEvent::Files {
            thread: "a",
            turn: "t",
            item: "op",
            phase,
            files: vec![FilePatch {
                path: "/repo/settings.txt",
                diff: ONE,
            }],
        };
        let count = stream.receive_event(event, |tree, path| {
            assert_eq!(phase, Phase::Finish);
            assert_eq!((tree, path), (7, PATH));
            Ok(FIRST.into())
        });
        assert_eq!(count, Ok(usize::from(phase == Phase::Finish)));
    }
    for method in ["item/started", "item/completed"] {
        send(&mut stream, frame("b", method, TWO), BOTH).unwrap();
    }
    for id in [1, 2] {
        let current = stream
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
        assert_eq!(current.added.len(), 1);
        assert_eq!(current.added[0].0, id as usize);
    }
}

#[test]
fn nguồn_nội_bộ_không_được_bỏ_qua_giới_hạn_và_định_danh() {
    use flow_desk::live_impact::{EditEvent, FilePatch, Phase};
    let huge = "x".repeat(256 * 1024);
    for (item, path, diff, error) in [
        ("", "/repo/settings.txt", ONE, Failure::Identity),
        ("op", "/other/settings.txt", ONE, Failure::Path),
        ("op", "/repo/settings.txt", huge.as_str(), Failure::Limit),
    ] {
        let mut stream = setup();
        let event = EditEvent::Files {
            thread: "a",
            turn: "t",
            item,
            phase: Phase::Start,
            files: vec![FilePatch { path, diff }],
        };
        assert_eq!(stream.receive_event(event, |_, _| panic!()), Err(error));
        assert_eq!(
            send(&mut stream, frame("b", "item/started", TWO), BASE),
            Err(Failure::Unverified)
        );
    }
}

#[test]
#[ignore = "measures interleaved edits from eight sessions in memory"]
fn đo_tám_phiên_xen_kẽ_trên_cùng_một_tệp() {
    use flow_desk::live_impact::{EditEvent, FilePatch, Phase};
    use std::time::Instant;

    for typed in [false, true] {
        let mut stream = LiveImpact::default();
        let mut times = Vec::new();
        for session in 1..=8 {
            stream
                .bind(
                    session,
                    &session.to_string(),
                    7,
                    Path::new("/repo"),
                    &[(PATH, BASE)],
                )
                .unwrap();
        }
        let mut before = BASE;
        for round in 0..64 {
            let turn = round.to_string();
            for session in 1..=8 {
                let thread = session.to_string();
                let (patch, after) = if before == BASE {
                    (ONE, FIRST)
                } else {
                    (
                        "@@ -1,2 +1,2 @@\n-timeout = 60\n+timeout = 30\n permission = ask\n",
                        BASE,
                    )
                };
                let mut frames = [
                    frame(&thread, "turn/started", ""),
                    frame(&thread, "item/started", patch),
                    frame(&thread, "item/completed", patch),
                    frame(&thread, "turn/completed", ""),
                ];
                for value in &mut frames {
                    if value["method"].as_str().unwrap().starts_with("turn/") {
                        value["params"] = json!({"threadId":thread,"turn":{"id":turn}});
                    } else {
                        value["params"].as_object_mut().unwrap().remove("turn");
                        value["params"]["turnId"] = json!(turn);
                    }
                }
                let frames = frames.map(|v| serde_json::to_vec(&v).unwrap());
                let read = |_: u64, _: &str| Ok(after.to_owned());
                let now = Instant::now();
                if typed {
                    let turn_event = |phase| EditEvent::Turn {
                        thread: &thread,
                        turn: &turn,
                        phase,
                    };
                    let edit = |phase| EditEvent::Files {
                        thread: &thread,
                        turn: &turn,
                        item: "op",
                        phase,
                        files: vec![FilePatch {
                            path: "/repo/settings.txt",
                            diff: patch,
                        }],
                    };
                    for event in [
                        turn_event(Phase::Start),
                        edit(Phase::Start),
                        edit(Phase::Finish),
                        turn_event(Phase::Finish),
                    ] {
                        stream.receive_event(event, read).unwrap();
                    }
                } else {
                    for frame in &frames {
                        stream.receive(frame, read).unwrap();
                    }
                }
                times.push(now.elapsed());
                before = after;
            }
        }
        for session in 1..=8 {
            assert_eq!(
                stream.journal().history(Scope::Session(session)).count(),
                64
            );
        }
        assert_eq!(before, BASE);
        times.sort_unstable();
        println!(
            "typed={typed} n={} p50={:?} p95={:?}",
            times.len(),
            times[255],
            times[486]
        );
    }
}

#[test]
fn không_coi_tạo_xóa_hay_đổi_tên_là_sửa_nội_dung() {
    for kind in [
        json!({"type":"add"}),
        json!({"type":"delete"}),
        json!({"type":"update","move_path":"/repo/other.txt"}),
    ] {
        let mut stream = setup();
        let mut start = frame("a", "item/started", ONE);
        start["params"]["item"]["changes"][0]["kind"] = kind;
        assert_eq!(
            stream.receive(&serde_json::to_vec(&start).unwrap(), |_, _| panic!()),
            Err(Failure::Unsupported)
        );
        assert_eq!(stream.journal().history(Scope::Session(1)).count(), 0);
    }
}

fn hook(phase: &str, tool: &str, input: Value) -> Value {
    json!({"session_id":"a","cwd":"/repo","hook_event_name":phase,"tool_use_id":"tool-1","tool_name":tool,"tool_input":input})
}

fn replace_input() -> Value {
    json!({"file_path":"/repo/settings.txt","old_string":"30","new_string":"60"})
}

#[test]
fn claude_sửa_chuỗi_rồi_codex_sửa_dòng_khác_giữ_đúng_tác_giả() {
    let mut stream = setup();
    let start = hook("PreToolUse", "Edit", replace_input());
    let end = hook("PostToolUse", "Edit", replace_input());
    assert_eq!(
        stream.receive_claude_edit("a", "t", start.to_string().as_bytes(), |_, _| panic!()),
        Ok(0)
    );
    assert_eq!(
        stream.receive_claude_edit("a", "t", end.to_string().as_bytes(), |tree, path| {
            assert_eq!((tree, path), (7, PATH));
            Ok(Some(FIRST.into()))
        }),
        Ok(1)
    );
    for method in ["item/started", "item/completed"] {
        send(&mut stream, frame("b", method, TWO), BOTH).unwrap();
    }
    for id in [1, 2] {
        let current = stream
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
        assert_eq!(current.added.len(), 1);
        assert_eq!(current.added[0].0, id as usize);
    }
}

fn tool_pair(
    stream: &mut LiveImpact,
    tool: &str,
    input: Value,
    after: &str,
) -> Result<usize, Failure> {
    for phase in ["PreToolUse", "PostToolUse"] {
        let payload = hook(phase, tool, input.clone());
        let count = stream.receive_claude_edit(
            "a",
            "t",
            payload.to_string().as_bytes(),
            |tree, path| {
                assert_eq!((tree, path), (7, PATH));
                assert_eq!(phase, "PostToolUse");
                Ok(Some(after.to_owned()))
            },
        )?;
        if count > 0 {
            return Ok(count);
        }
    }
    Err(Failure::Incomplete)
}

#[test]
fn claude_ghi_tệp_mới_và_ghi_đè_chỉ_nhận_dòng_thực_sự_đổi() {
    use flow_desk::live_impact::{EditEvent, Phase};
    for before in [None, Some(BASE)] {
        let mut stream = LiveImpact::default();
        stream
            .bind_snapshot(1, "a", 7, Path::new("/repo"), PATH, before)
            .unwrap();
        stream
            .receive_event(
                EditEvent::Turn {
                    thread: "a",
                    turn: "t",
                    phase: Phase::Start,
                },
                |_, _| panic!(),
            )
            .unwrap();
        let input = json!({"file_path":"/repo/settings.txt","content":FIRST});
        assert_eq!(tool_pair(&mut stream, "Write", input, FIRST), Ok(1));
        let result = stream
            .journal()
            .current(
                Scope::Session(1),
                Target {
                    tree: 7,
                    path: PATH,
                },
                FIRST,
            )
            .unwrap();
        assert_eq!(result.added.len(), if before.is_some() { 1 } else { 2 });
        assert_eq!(result.removed.len(), usize::from(before.is_some()));
    }
}

#[test]
fn claude_thay_tất_cả_giữ_dòng_giữa_và_chặn_khuếch_đại() {
    let before = "red\nkeep\nred\n";
    let after = "blue\nkeep\nblue\n";
    for all in [false, true] {
        let mut stream = LiveImpact::default();
        stream
            .bind(1, "a", 7, Path::new("/repo"), &[(PATH, before)])
            .unwrap();
        send(&mut stream, frame("a", "turn/started", ""), before).unwrap();
        let input = json!({"file_path":"/repo/settings.txt","old_string":"red","new_string":"blue","replace_all":all});
        let result = tool_pair(&mut stream, "Edit", input, after);
        if all {
            assert_eq!(result, Ok(1));
            let changes = stream
                .journal()
                .current(
                    Scope::Session(1),
                    Target {
                        tree: 7,
                        path: PATH,
                    },
                    after,
                )
                .unwrap();
            assert_eq!(
                changes.added.iter().map(|e| e.0).collect::<Vec<_>>(),
                [1, 3]
            );
        } else {
            assert_eq!(result, Err(Failure::Patch));
        }
    }
    let input = json!({"file_path":"/repo/settings.txt","old_string":" ","new_string":"x".repeat(100_000),"replace_all":true});
    assert_eq!(
        tool_pair(&mut setup(), "Edit", input, BASE),
        Err(Failure::Limit)
    );
}

#[test]
fn claude_sai_nguồn_sai_đích_hoặc_thất_bại_thì_không_đọc() {
    for (key, value) in [
        ("session_id", "b"),
        ("cwd", "/other"),
        ("tool_name", "Bash"),
        ("hook_event_name", "PostToolUseFailure"),
        ("tool_use_id", ""),
    ] {
        let mut stream = setup();
        let mut input = hook("PreToolUse", "Edit", replace_input());
        input[key] = json!(value);
        assert!(
            stream
                .receive_claude_edit("a", "t", input.to_string().as_bytes(), |_, _| panic!())
                .is_err()
        );
    }
    for path in [
        "/other/settings.txt",
        "/repo/../settings.txt",
        "settings.txt",
        "/repo/.env",
    ] {
        let mut input = replace_input();
        input["file_path"] = json!(path);
        let raw = hook("PreToolUse", "Edit", input).to_string();
        assert_eq!(
            setup().receive_claude_edit("a", "t", raw.as_bytes(), |_, _| panic!()),
            Err(Failure::Path)
        );
    }
    assert!(tool_pair(&mut setup(), "Edit", replace_input(), BOTH).is_err());
}

#[test]
fn claude_không_đổi_công_cụ_giữa_chừng_dù_nội_dung_cuối_giống_hệt() {
    let mut stream = setup();
    let start = hook("PreToolUse", "Edit", replace_input());
    stream
        .receive_claude_edit("a", "t", start.to_string().as_bytes(), |_, _| panic!())
        .unwrap();
    let end = hook(
        "PostToolUse",
        "Write",
        json!({"file_path":"/repo/settings.txt","content":FIRST}),
    );
    assert_eq!(
        stream.receive_claude_edit("a", "t", end.to_string().as_bytes(), |_, _| panic!()),
        Err(Failure::Incomplete)
    );
    assert_eq!(stream.journal().history(Scope::Session(1)).count(), 0);
}

#[test]
fn không_tự_chọn_vị_trí_khi_chèn_thêm_dòng_trùng() {
    let input = json!({"file_path":"/repo/settings.txt","content":format!("timeout = 30\n{BASE}")});
    let mut stream = setup();
    let start = hook("PreToolUse", "Write", input);
    assert_eq!(
        stream.receive_claude_edit("a", "t", start.to_string().as_bytes(), |_, _| panic!()),
        Err(Failure::Patch)
    );
}

#[test]
fn nguồn_công_cụ_không_được_ghi_dữ_liệu_bị_che_hoặc_chồng_lên_codex() {
    use flow_desk::live_impact::{Phase, TextChange, ToolEdit};
    let edit = |content: &str| ToolEdit {
        thread: "a",
        turn: "t",
        item: "tool",
        phase: Phase::Start,
        root: Path::new("/repo"),
        path: "/repo/settings.txt",
        change: TextChange::Write(content.into()),
    };
    let hidden = format!("API_KEY={}\n", "x".repeat(20));
    assert_eq!(
        setup().receive_tool_edit(edit(&hidden), |_, _| panic!()),
        Err(Failure::Sensitive)
    );
    let mut stream = setup();
    send(&mut stream, frame("b", "item/started", ONE), BASE).unwrap();
    assert_eq!(
        stream.receive_tool_edit(edit(FIRST), |_, _| panic!()),
        Err(Failure::Unverified)
    );
    assert_eq!(stream.journal().history(Scope::Worktree(7)).count(), 0);
}

#[test]
#[ignore = "measures tool edit validation in memory with synthetic input"]
fn đo_ghép_hai_mốc_thay_chuỗi_trong_bộ_nhớ() {
    use flow_desk::live_impact::{Phase, TextChange, ToolEdit};
    for typed in [false, true] {
        let mut times = Vec::new();
        let start = hook("PreToolUse", "Edit", replace_input()).to_string();
        let finish = hook("PostToolUse", "Edit", replace_input()).to_string();
        for _ in 0..512 {
            let mut stream = setup();
            let now = std::time::Instant::now();
            for (phase, raw) in [(Phase::Start, &start), (Phase::Finish, &finish)] {
                let read = |_: u64, _: &str| Ok(Some(FIRST.to_owned()));
                if typed {
                    stream
                        .receive_tool_edit(
                            ToolEdit {
                                thread: "a",
                                turn: "t",
                                item: "tool-1",
                                phase,
                                root: Path::new("/repo"),
                                path: "/repo/settings.txt",
                                change: TextChange::Replace {
                                    old: "30".into(),
                                    new: "60".into(),
                                    all: false,
                                },
                            },
                            read,
                        )
                        .unwrap();
                } else {
                    stream
                        .receive_claude_edit("a", "t", raw.as_bytes(), read)
                        .unwrap();
                }
            }
            times.push(now.elapsed());
            assert_eq!(
                stream
                    .journal()
                    .owner(
                        Target {
                            tree: 7,
                            path: PATH
                        },
                        1,
                        FIRST
                    )
                    .unwrap()
                    .unwrap()
                    .session,
                1
            );
        }
        times.sort_unstable();
        eprintln!(
            "typed={typed} n={} p50={:?} p95={:?}",
            times.len(),
            times[255],
            times[486]
        );
    }
}
