use flow_local::agent_usage::AgentUsage;
use flow_local::transcripts::Source;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use tempfile::TempDir;
const NOW: u64 = 1798156800000;
fn write(home: &Path, name: &str, lines: &[serde_json::Value]) -> PathBuf {
    let file = home.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(
        &file,
        lines.iter().map(|v| format!("{v}\n")).collect::<String>(),
    )
    .unwrap();
    file
}
#[test]
fn gộp_phản_hồi_con_bản_chép_và_ẩn_thư_mục_ngoài_vùng() {
    let tmp = TempDir::new().unwrap();
    let h = tmp.path().canonicalize().unwrap();
    let root = h.join("repo");
    fs::create_dir_all(root.join(".git")).unwrap();
    let event = |id: &str, n: u64| json!({"type":"assistant","timestamp":"2026-12-25T00:00:00Z","cwd":root,"sessionId":"abc","gitBranch":"main","uuid":n.to_string(),"requestId":"r","message":{"id":id,"content":"PRIVATE CONTENT","model":"m","usage":{"input_tokens":10,"cache_creation_input_tokens":4,"cache_read_input_tokens":20,"output_tokens":n}}});
    let mut a = event("one", 1);
    a["message"]["usage"]["input_tokens"] = 15.into();
    let file = write(&h, ".claude/projects/a/main.jsonl", &[a, event("one", 3)]);
    fs::hard_link(&file, file.with_file_name("link.jsonl")).unwrap();
    fs::copy(&file, file.with_file_name("copy.jsonl")).unwrap();
    write(
        &h,
        ".claude/projects/a/abc/subagents/sub.jsonl",
        &[event("two", 2)],
    );
    let mut usage = AgentUsage::new(h);
    let report = usage.read_at(&[Source::Claude], std::slice::from_ref(&root), NOW);
    assert_eq!(report.sources[0].duplicates, 1);
    assert_eq!(report.sources[0].files, 3);
    assert_eq!(report.rows.len(), 1);
    let row = &report.rows[0];
    assert_eq!(
        (
            row.fresh,
            row.output,
            row.cache_read,
            row.cache_write,
            row.thinking
        ),
        (25, 5, 40, Some(8), None)
    );
    assert_eq!(row.folder, None);
    assert_eq!(row.repo.as_deref(), Some("repo"));
    assert_eq!(row.branch.as_deref(), Some("main"));
    let hidden = usage.read_at(&[Source::Claude], &[], NOW);
    assert!(hidden.rows[0].repo.is_none() && hidden.rows[0].branch.is_none());
    let text = serde_json::to_string(&hidden).unwrap();
    assert_eq!(hidden.rows[0].folder.as_deref(), Some("repo"));
    for secret in ["PRIVATE CONTENT", "main", "/repo"] {
        assert!(!text.contains(secret))
    }
    assert!(usage.read_at(&[], &[], NOW).rows.is_empty());
}
#[test]
fn codex_bỏ_lặp_và_fork_tính_tiếp_khi_tổng_lùi_giữ_ảnh_cũ() {
    let tmp = TempDir::new().unwrap();
    let h = tmp.path();
    let meta = |id: &str| json!({"type":"session_meta","payload":{"id":id,"cwd":"/out","git":{"branch":"private"}}});
    let turn = json!({"type":"turn_context","payload":{"model":"codex-test","turn_id":"t"}});
    let event = |time: &str, total: u64| json!({"type":"event_msg","timestamp":time,"payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":10,"cached_input_tokens":8,"output_tokens":4,"reasoning_output_tokens":3},"total_token_usage":{"total_tokens":total}}}});
    let first = event("2026-12-24T23:30:00Z", 200);
    let next = event("2026-12-24T23:31:00Z", 14);
    let quota = |pct: u64| json!({"timestamp":"2026-12-24T22:00:00Z","type":"event_msg","payload":{"type":"token_count","info":null,"rate_limits":{"primary":{"used_percent":pct,"window_minutes":300,"resets_at":1798153200}}}});
    write(
        h,
        ".codex/sessions/a.jsonl",
        &[
            meta("a"),
            turn.clone(),
            first.clone(),
            first.clone(),
            next,
            quota(12),
            quota(101),
            event("2025-01-01T00:00:00Z", 4),
        ],
    );
    write(h, ".codex/sessions/b.jsonl", &[meta("b"), turn, first]);
    write(
        h,
        ".codex/archived_sessions/c.jsonl",
        &[meta("c"), event("2026-12-24T23:50:00Z", 8)],
    );
    let mut usage = AgentUsage::new(h.to_owned());
    let r = usage.read_at(&[Source::Codex], &[], NOW);
    assert_eq!(r.rows.len(), 1);
    let row = &r.rows[0];
    assert_eq!(
        (
            row.fresh,
            row.cache_read,
            row.cache_write,
            row.output,
            row.thinking
        ),
        (4, 16, None, 8, Some(6))
    );
    assert_eq!(row.at, NOW - 29 * 60000);
    assert_eq!(row.model, "codex-test");
    assert_eq!(r.sources[1].files, 2);
    assert_eq!(r.sources[1].unread_lines, 1);
    assert_eq!(r.quotas.len(), 1);
    assert_eq!(r.quotas[0].resets_at, NOW - 3600000);
    assert_eq!(r.quotas[0].seen_at, NOW - 7200000);
}
#[test]
fn đếm_tệp_cũ_liên_kết_dòng_hỏng_và_đọc_lại_tệp_đổi() {
    let tmp = TempDir::new().unwrap();
    let h = tmp.path();
    let old = write(h, ".claude/projects/old.jsonl", &[]);
    fs::File::open(&old)
        .unwrap()
        .set_modified(UNIX_EPOCH)
        .unwrap();
    std::os::unix::fs::symlink(&old, old.with_file_name("sym.jsonl")).unwrap();
    let file = old.with_file_name("broken.jsonl");
    fs::write(&file, "bad\n{\"type\":\"assistant\"}\n{").unwrap();
    let mut u = AgentUsage::new(h.to_owned());
    let r = u.read_at(&Source::ALL, &[], NOW);
    assert_eq!(r.sources[0].older_files, 1);
    assert_eq!(r.sources[0].skipped.len(), 1);
    assert_eq!(r.sources[0].unread_lines, 3);
    fs::write(file, "bad\n").unwrap();
    assert_eq!(u.read_at(&Source::ALL, &[], NOW).sources[0].unread_lines, 1);
}

#[test]
fn cùng_lượt_codex_bỏ_ảnh_lặp_khác_giờ_nhưng_nhận_lượt_mới_và_hạn_mức_mới() {
    let tmp = TempDir::new().unwrap();
    let h = tmp.path();
    let turn = |id: &str| json!({"type":"turn_context","payload":{"turn_id":id}});
    let count = |minute: &str, used: u32| json!({"type":"event_msg","timestamp":format!("2026-12-24T23:{minute}:00Z"),"payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":15,"output_tokens":1,"cached_input_tokens":5},"total_token_usage":{"total_tokens":32}},"rate_limits":{"secondary":{"window_minutes":10080,"used_percent":used,"resets_at":1800000000}}}});
    write(
        h,
        ".codex/sessions/a.jsonl",
        &[
            json!({"type":"session_meta","payload":{"id":"x"}}),
            turn("one"),
            count("30", 1),
            count("31", 2),
            turn("two"),
            count("49", 3),
        ],
    );
    let mut u = AgentUsage::new(h.to_owned());
    let r = u.read_at(&Source::ALL, &[], NOW);
    assert_eq!(r.rows.len(), 2);
    assert_eq!(r.rows[0].fresh, 10);
    assert_eq!(r.rows[1].output, 1);
    assert_eq!(r.rows[0].model, "unknown");
    assert_eq!(r.quotas[0].used_percent, 3.0);
}

#[test]
fn không_đi_qua_liên_kết_ở_gốc_nguồn_và_bỏ_tệp_vượt_trần() {
    let tmp = TempDir::new().unwrap();
    let h = tmp.path();
    fs::create_dir_all(h.join("outer/projects")).unwrap();
    std::os::unix::fs::symlink(h.join("outer"), h.join(".claude")).unwrap();
    let file = write(h, ".codex/sessions/large.jsonl", &[]);
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_len(512 * 1024 * 1024 + 1)
        .unwrap();
    let mut u = AgentUsage::new(h.to_owned());
    let off = u.read_at(&[], &[], NOW);
    assert!(off.sources.iter().all(|s| s.skipped.is_empty()));
    let on = u.read_at(&Source::ALL, &[], NOW);
    assert!(
        on.sources
            .iter()
            .all(|s| s.skipped.len() == 1 && s.files == 0)
    );
}

#[test]
fn phản_hồi_không_có_token_không_thành_model_hay_phiên() {
    let tmp = TempDir::new().unwrap();
    let h = tmp.path();
    write(
        h,
        ".claude/projects/a/one.jsonl",
        &[
            json!({"type":"assistant","timestamp":"2026-12-25T00:00:00Z","sessionId":"abc","uuid":"u","message":{"id":"i","model":"<synthetic>","usage":{"input_tokens":0,"output_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}),
        ],
    );
    let r = AgentUsage::new(h.to_owned()).read_at(&[Source::Claude], &[], NOW);
    assert!(r.rows.is_empty());
    assert_eq!((r.sources[0].files, r.sources[0].unread_lines), (1, 0));
}

#[test]
fn phiên_ngoài_vùng_chỉ_nêu_tên_thư_mục_và_giấu_tên_home() {
    let tmp = TempDir::new().unwrap();
    let h = tmp.path();
    let event = |id: &str, cwd: Option<PathBuf>| json!({"type":"assistant","timestamp":"2026-12-25T00:00:00Z","sessionId":"abc","cwd":cwd,"gitBranch":"private","message":{"id":id,"model":"m","usage":{"input_tokens":1,"output_tokens":1}}});
    write(
        h,
        ".claude/projects/a/one.jsonl",
        &[
            event("a", Some(h.join("work/shop"))),
            event("b", Some(h.join("work/site"))),
            event("c", Some(h.to_owned())),
            event("d", None),
            event("e", Some("C:\\Users\\Someone\\shop\\".into())),
        ],
    );
    let r = AgentUsage::new(h.to_owned()).read_at(&[Source::Claude], &[], NOW);
    let mut folders: Vec<_> = r.rows.iter().map(|row| row.folder.as_deref()).collect();
    folders.sort();
    assert_eq!(folders, [None, Some("shop"), Some("site"), Some("~")]);
    assert_eq!(r.rows.iter().map(|row| row.fresh).sum::<u64>(), 5);
    let text = serde_json::to_string(&r).unwrap();
    for hidden in [
        "private",
        "Someone",
        "work",
        &*h.file_name().unwrap().to_string_lossy(),
    ] {
        assert!(!text.contains(hidden))
    }
}

#[test]
fn nguồn_token_cần_cả_khai_báo_và_sự_cho_phép() {
    let home = TempDir::new().unwrap();
    write(home.path(), ".claude/projects/a/main.jsonl", &[json!({})]);
    let mut reader = AgentUsage::with_sources(home.path().into(), [Source::Claude, Source::Claude]);
    let off = reader.read_at(&[Source::Codex], &[], NOW);
    assert_eq!(off.sources.len(), 1);
    assert!(!off.sources[0].enabled);
    assert_eq!(off.sources[0].files, 0);
    let on = reader.read_at(&Source::ALL, &[], NOW);
    assert_eq!(on.sources.len(), 1);
    assert_eq!(on.sources[0].files, 1);
    assert_eq!(on.sources[0].agent, "claude");
    let none = AgentUsage::with_sources(home.path().into(), []).read_at(&Source::ALL, &[], NOW);
    assert!(none.sources.is_empty());
}

#[test]
fn cùng_cửa_sổ_khác_gói_và_phạm_vi_không_ghi_đè_nhau() {
    let dir = TempDir::new().unwrap();
    let sample = |id: &str, plan: &str, used: u64| json!({"type":"event_msg","timestamp":"2026-12-25T00:00:00Z","payload":{"type":"token_count","info":null,"rate_limits":{"limit_id":id,"plan_type":plan,"email":"private@example.org","primary":{"used_percent":used,"window_minutes":300,"resets_at":1798157800}}}});
    write(
        dir.path(),
        ".codex/sessions/rollout-a.jsonl",
        &[
            sample("codex", "pro", 90),
            sample("codex", "team", 100),
            sample("codex_spark", "pro", 5),
            sample("codex", "private@example.org", 25),
        ],
    );
    let mut usage = AgentUsage::new(dir.path().into());
    let report = usage.read_at(&[Source::Codex], &[], NOW);
    assert_eq!(report.quotas.len(), 4);
    let data = serde_json::to_value(&report).unwrap();
    assert!(!data.to_string().contains("private"));
    let quotas = data["quotas"].as_array().unwrap();
    assert!(
        quotas
            .iter()
            .any(|v| v["scope"] == "codex_spark" && v["plan"] == "pro" && v["used_percent"] == 5.0)
    );
    assert!(
        quotas
            .iter()
            .any(|v| v["scope"] == "codex" && v["plan"] == "team" && v["used_percent"] == 100.0)
    );
    assert!(
        quotas
            .iter()
            .any(|v| v["plan"].is_null() && v["used_percent"] == 25.0)
    );
    assert!(usage.read_at(&[], &[], NOW).quotas.is_empty());
}

#[test]
fn ảnh_tương_lai_và_phạm_vi_không_biết_không_thay_ảnh_hợp_lệ() {
    let dir = TempDir::new().unwrap();
    let entry = |id: &str, time: &str, used: u64| json!({"type":"event_msg","timestamp":time,"payload":{"type":"token_count","info":null,"rate_limits":{"limit_id":id,"primary":{"used_percent":used,"window_minutes":300,"resets_at":1798157800}}}});
    write(
        dir.path(),
        ".codex/sessions/x.jsonl",
        &[
            entry("codex", "2026-12-24T23:59:00Z", 40),
            entry("codex", "2027-12-25T00:00:00Z", 90),
            entry("unknown@example.org", "2026-12-25T00:00:00Z", 100),
        ],
    );
    let mut usage = AgentUsage::new(dir.path().into());
    let r = usage.read_at(&[Source::Codex], &[], NOW);
    assert_eq!(r.quotas.len(), 1);
    assert_eq!(r.quotas[0].used_percent, 40.0);
    assert_eq!(
        r.sources
            .iter()
            .find(|s| s.agent == "codex")
            .unwrap()
            .unread_lines,
        2
    );
}

#[test]
fn đọc_lại_ảnh_khi_đồng_hồ_bắt_kịp_dù_tệp_không_đổi() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        ".codex/sessions/x.jsonl",
        &[
            json!({"type":"event_msg","timestamp":"2026-12-25T00:00:01Z","payload":{"type":"token_count","info":null,"rate_limits":{"limit_id":"codex","primary":{"used_percent":55,"window_minutes":300,"resets_at":1798157800}}}}),
        ],
    );
    let mut usage = AgentUsage::new(dir.path().into());
    assert!(usage.read_at(&[Source::Codex], &[], NOW).quotas.is_empty());
    let report = usage.read_at(&[Source::Codex], &[], NOW + 1000);
    assert_eq!(report.quotas.len(), 1);
    assert_eq!(report.quotas[0].used_percent, 55.0);
}
