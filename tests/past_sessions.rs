use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use flow_local::past_sessions::{Limits, PastSessionList, PastSessions};
use flow_local::transcripts::{MAX_TRANSCRIPT_BYTES, PAGE_TURNS, Problem, Speaker};
use serde_json::{Value, json};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

const CLAUDE_ID: &str = "5b1c7e02-0000-4000-8000-000000000001";
const CODEX_ID: &str = "01998f3a-0000-7000-8000-000000000002";

struct Home {
    _parent: TempDir,
    home: PathBuf,
    repo: PathBuf,
}

impl Home {
    fn new() -> Result<Self, Box<dyn Error>> {
        let parent = TempDir::new()?;
        let base = parent.path().canonicalize()?;
        let (home, repo) = (base.join("home"), base.join("repo"));
        fs::create_dir_all(&home)?;
        fs::create_dir_all(repo.join(".git"))?;
        Ok(Self {
            _parent: parent,
            home,
            repo,
        })
    }

    fn claude(&self, id: &str, lines: &[Value]) -> Result<PathBuf, Box<dyn Error>> {
        self.write(&format!(".claude/projects/-repo/{id}.jsonl"), lines)
    }

    fn codex(&self, id: &str, lines: &[Value]) -> Result<PathBuf, Box<dyn Error>> {
        self.write(
            &format!(".codex/sessions/2026/12/24/rollout-2026-12-24T10-00-00-{id}.jsonl"),
            lines,
        )
    }

    fn write(&self, path: &str, lines: &[Value]) -> Result<PathBuf, Box<dyn Error>> {
        let path = self.home.join(path);
        fs::create_dir_all(path.parent().ok_or("no parent")?)?;
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        fs::write(&path, text)?;
        Ok(path)
    }

    fn areas(&self) -> Vec<PathBuf> {
        vec![self.repo.clone()]
    }

    fn list(&self, query: &str) -> Result<PastSessionList, Box<dyn Error>> {
        Ok(PastSessions::new(self.home.clone()).list(&self.areas(), query, true)?)
    }
}

fn said(kind: &str, folder: &Path, minute: u32, content: Value) -> Value {
    json!({
        "type": kind,
        "cwd": folder,
        "gitBranch": "feat/a",
        "timestamp": format!("2026-12-24T10:{minute:02}:00.500Z"),
        "message": { "role": kind, "content": content },
    })
}

fn asked(folder: &Path, minute: u32, text: &str) -> Value {
    said("user", folder, minute, json!(text))
}

fn answered(folder: &Path, minute: u32, text: &str) -> Value {
    said(
        "assistant",
        folder,
        minute,
        json!([{ "type": "text", "text": text }]),
    )
}

fn codex_meta(id: &str, folder: &Path, source: Value) -> Value {
    json!({
        "type": "session_meta",
        "timestamp": "2026-12-24T09:00:00.000Z",
        "payload": { "id": id, "cwd": folder, "source": source, "git": { "branch": "main" } },
    })
}

fn codex_said(role: &str, minute: u32, texts: &[&str]) -> Value {
    let content: Vec<Value> = texts
        .iter()
        .map(|text| json!({ "type": "input_text", "text": text }))
        .collect();
    json!({
        "type": "response_item",
        "timestamp": format!("2026-12-24T09:{minute:02}:00.000Z"),
        "payload": { "type": "message", "role": role, "content": content },
    })
}

#[test]
fn đọc_phiên_claude_và_codex_mới_nhất_trước() -> TestResult {
    let home = Home::new()?;
    let repo = &home.repo;
    home.claude(
        CLAUDE_ID,
        &[
            json!({ "type": "mode", "mode": "default" }),
            asked(repo, 1, "Sửa lỗi đọc tệp\nchi tiết"),
            said(
                "assistant",
                repo,
                2,
                json!([{ "type": "tool_use", "id": "t", "name": "Read", "input": {} }]),
            ),
            answered(repo, 3, "Đang xem."),
            answered(repo, 4, "Xong."),
            json!({ "type": "ai-title", "aiTitle": "Đọc tệp hỏng" }),
        ],
    )?;
    home.codex(
        CODEX_ID,
        &[
            codex_meta(CODEX_ID, repo, json!("cli")),
            codex_said("developer", 1, &["luật"]),
            codex_said(
                "user",
                1,
                &[
                    "# AGENTS.md instructions for /repo",
                    "<environment_context>\n</environment_context>",
                ],
            ),
            codex_said("user", 2, &["Danh sách model lấy từ đâu?"]),
            codex_said("assistant", 3, &["Từ CLI."]),
        ],
    )?;
    let list = home.list("")?;
    let shown: Vec<_> = list
        .sessions
        .iter()
        .map(|session| {
            (
                session.id.as_str(),
                session.agent.as_str(),
                session.title.as_str(),
                session.branch.as_deref(),
                session.turns,
                session.last_active_at,
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                CLAUDE_ID,
                "claude",
                "Đọc tệp hỏng",
                Some("feat/a"),
                2,
                1_798_106_640_500
            ),
            (
                CODEX_ID,
                "codex",
                "Danh sách model lấy từ đâu?",
                Some("main"),
                2,
                1_798_102_980_000
            ),
        ]
    );
    assert_eq!(list.total, 2);
    assert!(list.skipped.is_empty(), "{:?}", list.skipped);
    let sources: Vec<_> = list
        .sources
        .iter()
        .map(|source| (source.path.as_str(), source.files))
        .collect();
    assert_eq!(
        sources,
        [("~/.claude/projects", 1), ("~/.codex/sessions", 1)]
    );
    Ok(())
}

#[test]
fn tệp_hỏng_quá_lớn_định_dạng_lạ_và_liên_kết_được_đếm_kèm_lý_do_và_tên() -> TestResult {
    let home = Home::new()?;
    let repo = &home.repo;
    let id = |last: u8| format!("5b1c7e02-0000-4000-8000-0000000000{last:02}");
    let broken = home.claude(&id(1), &[asked(repo, 1, "một")])?;
    OpenOptions::new()
        .append(true)
        .open(&broken)?
        .write_all(b"{\"type\": oops}\n{}\n")?;
    let huge = home.claude(&id(2), &[asked(repo, 1, "hai")])?;
    OpenOptions::new()
        .write(true)
        .open(&huge)?
        .set_len(MAX_TRANSCRIPT_BYTES + 1)?;
    home.codex(CODEX_ID, &[json!({ "id": CODEX_ID, "instructions": null })])?;
    home.claude("ghi-chú", &[asked(repo, 1, "ba")])?;
    let outside = home.home.join("outside.jsonl");
    fs::write(&outside, format!("{}\n", asked(repo, 1, "bí mật ngoài")))?;
    symlink(
        &outside,
        home.home
            .join(format!(".claude/projects/-repo/{}.jsonl", id(5))),
    )?;
    home.claude(&id(6), &[asked(repo, 1, "tệp đúng")])?;

    let list = home.list("")?;
    assert_eq!(list.sessions.len(), 1);
    let mut skipped: Vec<_> = list
        .skipped
        .iter()
        .map(|item| {
            (
                item.path.rsplit('/').next().unwrap_or(""),
                item.reason,
                item.detail.as_str(),
            )
        })
        .collect();
    skipped.sort_by_key(|(name, ..)| (*name).to_owned());
    let reasons: Vec<_> = skipped.iter().map(|(_, reason, _)| *reason).collect();
    assert_eq!(
        reasons,
        [
            Problem::Damaged,
            Problem::TooLarge,
            Problem::Unreadable,
            Problem::UnknownFormat,
            Problem::UnknownFormat
        ],
        "{skipped:?}"
    );
    assert!(skipped[0].2.contains("line 2"), "{skipped:?}");
    assert!(skipped[1].2.contains("limit"), "{skipped:?}");
    assert!(skipped[2].2.contains("symbolic link"), "{skipped:?}");
    assert!(list.skipped.iter().all(|item| item.path.starts_with("~/")));
    Ok(())
}

#[test]
fn dòng_cuối_đang_ghi_dở_không_làm_mất_phiên_và_được_đếm() -> TestResult {
    let home = Home::new()?;
    let path = home.claude(CLAUDE_ID, &[asked(&home.repo, 1, "một")])?;
    OpenOptions::new()
        .append(true)
        .open(path)?
        .write_all(b"{\"type\":\"assis")?;
    let past = PastSessions::new(home.home.clone());
    assert_eq!(past.list(&home.areas(), "", true)?.sessions.len(), 1);
    assert_eq!(past.read(&home.areas(), CLAUDE_ID, None)?.unread_lines, 1);
    Ok(())
}

#[test]
fn phiên_ở_thư_mục_đã_xoá_vẫn_hiện_phiên_ở_nơi_khác_chỉ_được_đếm() -> TestResult {
    let home = Home::new()?;
    let removed = home.repo.join("old/ui");
    let elsewhere = home.home.join("other");
    fs::create_dir_all(&elsewhere)?;
    symlink(&elsewhere, home.repo.join("linked"))?;
    let id = |last: u8| format!("5b1c7e02-0000-4000-8000-0000000000{last:02}");
    home.claude(&id(1), &[asked(&removed, 1, "đã xoá")])?;
    home.claude(&id(2), &[asked(&elsewhere, 1, "nơi khác")])?;
    home.claude(
        &id(3),
        &[asked(&home.repo.join("linked"), 1, "qua liên kết")],
    )?;
    home.claude(
        &id(4),
        &[asked(&home.repo.join("gone/../../home"), 1, "đi ngược")],
    )?;
    fs::create_dir_all(home.repo.join("ui"))?;
    home.claude(&id(5), &[asked(&home.repo.join("ui"), 2, "thư mục con")])?;
    home.claude(&id(6), &[json!({ "type": "system", "cwd": home.repo })])?;
    home.write(
        &format!(".claude/projects/-repo/{}/subagents/agent-1.jsonl", id(1)),
        &[],
    )?;
    home.codex(
        CODEX_ID,
        &[codex_meta(
            CODEX_ID,
            &home.repo,
            json!({ "subagent": "review" }),
        )],
    )?;

    let list = home.list("")?;
    let shown: Vec<_> = list
        .sessions
        .iter()
        .map(|session| {
            (
                session.title.as_str(),
                session.folder_exists,
                session.worktree.as_deref(),
            )
        })
        .collect();
    let repo = home.repo.to_str().ok_or("path")?;
    assert_eq!(
        shown,
        [("thư mục con", true, Some(repo)), ("đã xoá", false, None)]
    );
    assert_eq!((list.elsewhere, list.subagents, list.empty), (3, 2, 1));
    Ok(())
}

#[test]
fn tìm_không_dấu_trong_tiêu_đề_và_nội_dung_kèm_trích_đoạn() -> TestResult {
    let home = Home::new()?;
    let other = "5b1c7e02-0000-4000-8000-000000000009";
    let long = format!("{} Cổng   đo\nđã đạt {}", "x ".repeat(80), "y ".repeat(80));
    home.claude(
        CLAUDE_ID,
        &[
            asked(&home.repo, 1, "Đường dẫn"),
            answered(&home.repo, 2, &long),
        ],
    )?;
    home.claude(other, &[asked(&home.repo, 3, "Việc khác")])?;
    let past = PastSessions::new(home.home.clone());
    let find = |query: &str| past.list(&home.areas(), query, false);
    let named = find("duong DAN")?;
    assert_eq!(named.sessions.len(), 1);
    assert_eq!(named.total, 2);
    let inside = find("cong do da")?;
    assert_eq!(inside.sessions[0].id, CLAUDE_ID);
    let excerpt = inside.sessions[0].excerpt.as_deref().ok_or("no excerpt")?;
    assert!(
        excerpt.contains("Cổng đo đã đạt") && excerpt.starts_with('…') && excerpt.ends_with('…'),
        "{excerpt}"
    );
    assert!(excerpt.chars().count() < 120);
    assert!(find("không có đâu")?.sessions.is_empty());
    assert!(find(&"a".repeat(1000)).is_err());
    Ok(())
}

#[test]
fn tìm_khi_gõ_dùng_bộ_nhớ_và_đọc_lại_mới_thấy_tệp_mới() -> TestResult {
    let home = Home::new()?;
    home.claude(CLAUDE_ID, &[asked(&home.repo, 1, "một")])?;
    let past = PastSessions::new(home.home.clone());
    assert_eq!(past.list(&home.areas(), "", true)?.total, 1);
    home.claude(
        CLAUDE_ID,
        &[asked(&home.repo, 1, "một"), answered(&home.repo, 2, "hai")],
    )?;
    assert!(past.list(&home.areas(), "hai", false)?.sessions.is_empty());
    assert_eq!(past.list(&home.areas(), "hai", true)?.sessions.len(), 1);
    assert_eq!(
        past.list(std::slice::from_ref(&home.home), "", false)?
            .elsewhere,
        1
    );
    Ok(())
}

#[test]
fn danh_sách_và_nội_dung_tìm_bị_cắt_thì_báo_số() -> TestResult {
    let home = Home::new()?;
    for last in 1..=3 {
        let id = format!("5b1c7e02-0000-4000-8000-00000000000{last}");
        home.claude(
            &id,
            &[
                asked(&home.repo, last, "đầu phiên"),
                answered(&home.repo, last, &format!("cuối {last}")),
            ],
        )?;
    }
    let limits = Limits {
        listed: 2,
        session_search_bytes: 12,
        ..Limits::default()
    };
    let past = PastSessions::with_limits(home.home.clone(), limits);
    let list = past.list(&home.areas(), "", true)?;
    assert_eq!((list.sessions.len(), list.capped, list.total), (2, 1, 3));
    assert_eq!(list.partly_searched, 3);
    assert_eq!(past.list(&home.areas(), "cuoi 2", false)?.sessions.len(), 1);

    let limits = Limits {
        total_search_bytes: 30,
        ..Limits::default()
    };
    let past = PastSessions::with_limits(home.home.clone(), limits);
    assert_eq!(past.list(&home.areas(), "", true)?.partly_searched, 2);
    assert_eq!(past.list(&home.areas(), "cuoi 3", false)?.sessions.len(), 1);
    assert!(
        past.list(&home.areas(), "cuoi 1", false)?
            .sessions
            .is_empty()
    );
    Ok(())
}

#[test]
fn mở_phiên_trả_các_lượt_cuối_theo_trang() -> TestResult {
    let home = Home::new()?;
    let turns = PAGE_TURNS + 5;
    let lines: Vec<Value> = (0..turns)
        .map(|turn| asked(&home.repo, 1, &format!("lượt {turn}")))
        .collect();
    home.claude(CLAUDE_ID, &lines)?;
    let past = PastSessions::new(home.home.clone());
    let last = past.read(&home.areas(), CLAUDE_ID, None)?;
    assert_eq!((last.turns.len(), last.earlier_turns), (PAGE_TURNS, 5));
    assert_eq!(last.turns[0].text, "lượt 5");
    let first = past.read(&home.areas(), CLAUDE_ID, Some(last.earlier_turns))?;
    assert_eq!((first.turns.len(), first.earlier_turns), (5, 0));
    assert_eq!(first.turns[4].text, "lượt 4");
    assert!(first.path.starts_with("~/.claude/projects/"));
    let missing = past.read(&home.areas(), "không-có", None);
    assert!(missing.is_err_and(|error| error.to_string().contains("no past session")));
    Ok(())
}

#[test]
fn bí_mật_bị_che_ở_tiêu_đề_nội_dung_và_không_tìm_ra_được() -> TestResult {
    let home = Home::new()?;
    let token = "ghp_abcdefghijklmnopqrstuv";
    let key = "-----BEGIN PRIVATE KEY-----\nabcdefgh\n-----END PRIVATE KEY-----";
    home.claude(
        CLAUDE_ID,
        &[
            asked(&home.repo, 1, &format!("dùng {token}")),
            answered(
                &home.repo,
                2,
                &format!("<b>an toàn</b>\nDB_PASSWORD=hunter2hunter2\n{key}\nhết"),
            ),
        ],
    )?;
    let past = PastSessions::new(home.home.clone());
    let list = past.list(&home.areas(), "", true)?;
    assert_eq!(list.sessions[0].title, "[redacted]");
    let opened = past.read(&home.areas(), CLAUDE_ID, None)?;
    assert_eq!(opened.redacted_lines, 5);
    assert_eq!(
        opened.turns[1].text,
        "<b>an toàn</b>\n[redacted]\n[redacted]\n[redacted]\n[redacted]\nhết"
    );
    for secret in [token, "hunter2", "abcdefgh"] {
        assert!(
            past.list(&home.areas(), secret, false)?.sessions.is_empty(),
            "{secret}"
        );
    }
    Ok(())
}

#[test]
fn chỉ_lời_người_dùng_và_agent_thành_lượt_phần_còn_lại_được_đếm() -> TestResult {
    let home = Home::new()?;
    let repo = &home.repo;
    let mut meta = asked(repo, 2, "nhắc hệ thống");
    meta["isMeta"] = json!(true);
    let mut result = said(
        "user",
        repo,
        3,
        json!([{ "type": "tool_result", "content": "đầu ra" }]),
    );
    result["toolUseResult"] = json!({ "stdout": "đầu ra" });
    home.claude(
        CLAUDE_ID,
        &[
            asked(repo, 1, "<div> lệch lề"),
            meta,
            result,
            asked(repo, 4, "<task-notification>\nxong</task-notification>"),
            said(
                "assistant",
                repo,
                5,
                json!([{ "type": "thinking", "thinking": "nghĩ" }]),
            ),
            answered(repo, 6, "phần một"),
            answered(repo, 7, "phần hai"),
            said(
                "user",
                repo,
                8,
                json!([{ "type": "image" }, { "type": "text", "text": "xem ảnh" }]),
            ),
        ],
    )?;
    let ide = |heading: &str, request: &str| {
        format!("# Context from my IDE setup:\n\n## Open tabs:\n- a.ts\n\n{heading}\n{request}\n")
    };
    home.codex(
        CODEX_ID,
        &[
            codex_meta(CODEX_ID, repo, json!("vscode")),
            codex_said("user", 1, &[&ide("## My request for Codex:", "đổi tên hàm")]),
            codex_said("user", 2, &[&ide("## My request:", "thêm test")]),
            json!({ "type": "response_item", "payload": { "type": "function_call", "name": "shell" } }),
        ],
    )?;
    let past = PastSessions::new(home.home.clone());
    let opened = past.read(&home.areas(), CLAUDE_ID, None)?;
    let turns: Vec<_> = opened
        .turns
        .iter()
        .map(|turn| (turn.speaker, turn.text.as_str()))
        .collect();
    assert_eq!(
        turns,
        [
            (Speaker::User, "<div> lệch lề"),
            (Speaker::Agent, "phần một\n\nphần hai"),
            (Speaker::User, "xem ảnh")
        ]
    );
    assert_eq!(opened.hidden_items, 5);
    let codex = past.read(&home.areas(), CODEX_ID, None)?;
    assert_eq!(codex.turns[0].text, "đổi tên hàm");
    assert_eq!(codex.turns[1].text, "thêm test");
    assert_eq!(codex.session.title, "đổi tên hàm");
    assert_eq!(codex.hidden_items, 1);
    Ok(())
}

#[test]
fn lượt_quá_dài_giữ_phần_cuối_và_nêu_số_ký_tự_bị_cắt() -> TestResult {
    let home = Home::new()?;
    home.claude(
        CLAUDE_ID,
        &[asked(&home.repo, 1, &format!("{}hết", "ă".repeat(100_000)))],
    )?;
    let opened = PastSessions::new(home.home.clone()).read(&home.areas(), CLAUDE_ID, None)?;
    let turn = &opened.turns[0];
    assert!(turn.text.ends_with("ăhết"));
    assert_eq!(turn.text.chars().count() + turn.omitted_characters, 100_003);
    assert!(turn.omitted_characters > 0);
    Ok(())
}

#[test]
fn chưa_có_thư_mục_bản_ghi_thì_danh_sách_rỗng_không_ghi_gì() -> TestResult {
    let home = Home::new()?;
    let list = home.list("")?;
    assert!(list.sessions.is_empty() && list.skipped.is_empty());
    assert_eq!(fs::read_dir(&home.home)?.count(), 0);
    Ok(())
}

#[test]
fn khối_công_cụ_và_suy_luận_có_text_không_trở_thành_lời_thoại_hoặc_kết_quả_tìm() -> TestResult {
    let home = Home::new()?;
    let repo = &home.repo;
    let hidden = "private_marker";
    let parts = |text_type: &str, call: &str, result: &str| {
        json!([
            {"type":call,"text":hidden},
            {"type":result,"text":hidden},
            {"type":"reasoning","text":hidden},
            {"type":"unexpected","text":hidden},
            {"type":text_type,"text":"visible"}
        ])
    };
    home.claude(
        CLAUDE_ID,
        &[
            asked(repo, 1, "hello"),
            said(
                "assistant",
                repo,
                2,
                parts("text", "tool_use", "tool_result"),
            ),
        ],
    )?;
    let mut answer = codex_said("assistant", 2, &[]);
    answer["payload"]["content"] = parts("output_text", "function_call", "function_call_output");
    home.codex(
        CODEX_ID,
        &[
            codex_meta(CODEX_ID, repo, json!("vscode")),
            codex_said("user", 1, &["hello"]),
            answer,
        ],
    )?;
    let past = PastSessions::new(home.home.clone());
    for id in [CLAUDE_ID, CODEX_ID] {
        let page = past.read(&home.areas(), id, None)?;
        assert_eq!(page.turns.len(), 2);
        assert_eq!(page.turns[1].text, "visible");
        assert_eq!(page.hidden_items, 4);
    }
    assert!(past.list(&home.areas(), hidden, true)?.sessions.is_empty());
    Ok(())
}

#[test]
fn tên_nhánh_và_tiêu_đề_đã_che_không_lọt_vào_tìm_kiếm_ở_cả_hai_nguồn() -> TestResult {
    let home = Home::new()?;
    let secret = format!("ghp_{}", "x".repeat(20));
    let branch = format!("feature/{secret}");
    let mut question = asked(&home.repo, 1, "hello");
    question["gitBranch"] = json!(branch);
    home.claude(
        CLAUDE_ID,
        &[
            question,
            json!({"type":"custom-title","customTitle":secret}),
        ],
    )?;
    let mut meta = codex_meta(CODEX_ID, &home.repo, json!("vscode"));
    meta["payload"]["git"] = json!({"branch":branch});
    home.codex(CODEX_ID, &[meta, codex_said("user", 1, &[&secret])])?;
    let past = PastSessions::new(home.home.clone());
    assert!(past.list(&home.areas(), &secret, true)?.sessions.is_empty());
    for id in [CLAUDE_ID, CODEX_ID] {
        let page = past.read(&home.areas(), id, None)?;
        assert_eq!(page.session.branch.as_deref(), Some("[redacted]"));
        assert_eq!(page.session.title, "[redacted]");
        assert_eq!(page.redacted_lines, 2);
    }
    Ok(())
}

#[test]
fn mã_đủ_độ_dài_nhưng_sai_vị_trí_gạch_nối_bị_báo_định_dạng_lạ() -> TestResult {
    let home = Home::new()?;
    home.claude(
        "5b1c7e0-20000-4000-8000-000000000001",
        &[asked(&home.repo, 1, "một")],
    )?;
    let list = home.list("")?;
    assert!(list.sessions.is_empty());
    assert_eq!(list.skipped.len(), 1);
    assert_eq!(list.skipped[0].reason, Problem::UnknownFormat);
    Ok(())
}

#[test]
fn chỉ_đọc_lịch_sử_nguồn_đã_khai_báo_kể_cả_khi_tải_lại() -> TestResult {
    use flow_local::transcripts::Source;
    let home = Home::new()?;
    home.claude(CLAUDE_ID, &[asked(&home.repo, 1, "hello")])?;
    home.codex(
        CODEX_ID,
        &[
            codex_meta(CODEX_ID, &home.repo, json!("cli")),
            codex_said("user", 2, &["hi"]),
        ],
    )?;
    assert_eq!(home.list("")?.total, 2);
    let reader = PastSessions::with_sources(home.home.clone(), [Source::Claude, Source::Claude]);
    for reload in [false, true] {
        let list = reader.list(&home.areas(), "", reload)?;
        assert_eq!(list.sources.len(), 1);
        assert_eq!(list.sources[0].agent, "claude");
        assert_eq!(list.total, 1);
        assert!(reader.find(&home.areas(), CODEX_ID).is_err());
    }
    let empty = PastSessions::with_sources(home.home.clone(), []);
    assert!(empty.list(&home.areas(), "", true)?.sources.is_empty());
    Ok(())
}
