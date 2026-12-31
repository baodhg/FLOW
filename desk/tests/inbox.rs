use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flow_desk::agent_launch::Family;
use flow_desk::agents::{AgentSessionInfo, AgentSupervisor};
use flow_desk::inbox::{Inbox, InboxKind, InboxSettings, InboxState};
use flow_desk::settings::SettingsFile;
use serde_json::{Value, json};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

struct Home(TempDir);

#[cfg(test)]
impl Home {
    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self(TempDir::new()?))
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn inbox(&self) -> Inbox {
        Inbox::over(
            SettingsFile::new(self.at("settings.json")),
            Arc::new(AgentSupervisor::default()),
        )
    }

    fn kept(&self) -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_str(&fs::read_to_string(
            self.at("inbox.json"),
        )?)?)
    }

    fn set_aside(&self) -> Result<Vec<PathBuf>, Box<dyn Error>> {
        let mut found = Vec::new();
        for entry in fs::read_dir(self.0.path())? {
            let path = entry?.path();
            if path.to_string_lossy().contains("inbox.broken-") {
                found.push(path);
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
fn session(id: u64, worktree: &str, state: &str) -> AgentSessionInfo {
    AgentSessionInfo {
        codex_stdio: false,
        session_diff: false,
        selection: Default::default(),
        selection_error: None,
        id,
        name: "claude".to_owned(),
        provider: "Anthropic".to_owned(),
        family: Some(Family::Claude),
        branch: "main".to_owned(),
        worktree: worktree.to_owned(),
        owns_worktree: false,
        state: state.to_owned(),
        exit_code: None,
        running_seconds: 1,
        error: None,
        source: "guess".to_owned(),
        source_reason: None,
        health: None,
        recovery: None,
        source_error: None,
        question: None,
        turn_error: None,
        invalid_hook_lines: 0,
        has_started: true,
        refuses_replaced_desk: true,
        setup: None,
        archive: None,
        agent_session_id: None,
        resumed_from: None,
        resumed_title: None,
    }
}

#[cfg(test)]
fn kinds(state: &InboxState) -> Vec<InboxKind> {
    state.items.iter().map(|item| item.kind).collect()
}

#[cfg(test)]
fn mode(path: &Path) -> Result<u32, Box<dyn Error>> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o777)
}

#[test]
fn chuỗi_trạng_thái_sinh_đúng_một_mục_cho_mỗi_lần_chuyển() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    for state in [
        "running", "waiting", "waiting", "running", "waiting", "exited", "exited",
    ] {
        inbox.observe(&[session(1, "/repo", state)]);
    }
    let state = inbox.state();
    assert_eq!(
        kinds(&state),
        [InboxKind::Waiting, InboxKind::Waiting, InboxKind::Done]
    );
    assert!(state.items.iter().all(|item| {
        !item.read && item.session == Some(1) && item.agent == "claude" && item.worktree == "/repo"
    }));
    assert!(state.items.windows(2).all(|pair| pair[0].id < pair[1].id));
    assert!(state.problems.is_empty());
    Ok(())
}

#[test]
fn hook_báo_xong_rồi_tiến_trình_thoát_chỉ_sinh_một_mục_xong() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    for state in ["running", "done", "running", "done", "exited"] {
        inbox.observe(&[session(1, "/repo", state)]);
    }
    assert_eq!(kinds(&inbox.state()), [InboxKind::Done, InboxKind::Done]);
    Ok(())
}

#[test]
fn lượt_bị_ngắt_không_báo_đã_xong_và_lượt_sau_vẫn_báo() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    for state in ["running", "interrupted", "running", "done"] {
        inbox.observe(&[session(1, "/repo", state)]);
    }
    let kinds: Vec<_> = inbox.state().items.iter().map(|item| item.kind).collect();
    assert_eq!(kinds, [InboxKind::Done]);
    Ok(())
}

#[test]
fn phiên_lỗi_có_mục_còn_phiên_người_dùng_dừng_thì_không() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    inbox.observe(&[session(1, "/a", "running"), session(2, "/b", "running")]);
    inbox.observe(&[session(1, "/a", "failed"), session(2, "/b", "stopped")]);
    let state = inbox.state();
    assert_eq!(kinds(&state), [InboxKind::Failed]);
    assert_eq!(state.items[0].worktree, "/a");
    Ok(())
}

#[test]
fn phiên_kết_thúc_trước_lần_đọc_đầu_vẫn_có_mục() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    inbox.observe(&[session(1, "/repo", "exited")]);
    assert_eq!(kinds(&inbox.state()), [InboxKind::Done]);
    Ok(())
}

#[test]
fn giữ_200_mục_mới_nhất_và_đếm_phần_đã_bỏ() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    for id in 1..=203 {
        inbox.observe(&[session(id, "/repo", "exited")]);
    }
    let state = inbox.state();
    assert_eq!(state.items.len(), 200);
    assert_eq!(state.items[0].session, Some(4));
    assert_eq!(state.dropped, 3);
    let kept = home.kept()?;
    assert_eq!(kept["items"].as_array().map(Vec::len), Some(200));
    assert_eq!(kept["dropped"], 3);
    Ok(())
}

#[test]
fn mở_lại_desk_còn_mục_trạng_thái_đã_đọc_và_phiên_của_mục() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    inbox.observe(&[session(1, "/a", "exited"), session(2, "/b", "waiting")]);
    let first = inbox.state().items[0].id;
    inbox.mark_read(&[first, 999]);
    assert_eq!(mode(&home.at("inbox.json"))?, 0o600);

    let reopened = home.inbox();
    let state = reopened.state();
    let read: Vec<bool> = state.items.iter().map(|item| item.read).collect();
    assert_eq!(read, [true, false]);
    let sessions: Vec<_> = state.items.iter().map(|item| item.session).collect();
    assert_eq!(sessions, [Some(1), Some(2)]);
    reopened.observe(&[session(1, "/c", "exited")]);
    let ids: Vec<u64> = reopened.state().items.iter().map(|item| item.id).collect();
    assert_eq!(ids, [first, first + 1, first + 2]);
    Ok(())
}

#[test]
fn tắt_theo_worktree_và_theo_loại_thì_không_sinh_mục() -> TestResult {
    let home = Home::new()?;
    fs::write(home.at("settings.json"), r#"{"interface":{"x":1}}"#)?;
    let inbox = home.inbox();
    let wanted = InboxSettings {
        done: false,
        muted_worktrees: vec!["/quiet".to_owned()],
        ..InboxSettings::default()
    };
    inbox.save_settings(&wanted)?;
    assert_eq!(inbox.settings()?, wanted);
    let saved: Value = serde_json::from_str(&fs::read_to_string(home.at("settings.json"))?)?;
    assert_eq!(
        saved,
        json!({ "interface": { "x": 1 }, "inbox": { "done": false, "muted_worktrees": ["/quiet"] } })
    );

    inbox.observe(&[
        session(1, "/quiet", "waiting"),
        session(2, "/loud", "waiting"),
    ]);
    inbox.observe(&[
        session(1, "/quiet", "failed"),
        session(2, "/loud", "exited"),
    ]);
    let state = inbox.state();
    assert_eq!(kinds(&state), [InboxKind::Waiting]);
    assert_eq!(state.items[0].worktree, "/loud");

    inbox.save_settings(&InboxSettings::default())?;
    inbox.observe(&[
        session(1, "/quiet", "failed"),
        session(2, "/loud", "exited"),
    ]);
    assert_eq!(inbox.state().items.len(), 1);
    let saved: Value = serde_json::from_str(&fs::read_to_string(home.at("settings.json"))?)?;
    assert_eq!(saved, json!({ "interface": { "x": 1 } }));
    Ok(())
}

#[test]
fn từ_chối_worktree_tắt_tiếng_không_phải_đường_dẫn_đầy_đủ() -> TestResult {
    let home = Home::new()?;
    let settings = InboxSettings {
        muted_worktrees: vec!["repo".to_owned()],
        ..InboxSettings::default()
    };
    let refusal = home.inbox().save_settings(&settings).unwrap_err();
    assert!(refusal.to_string().contains("absolute"), "{refusal}");
    assert!(!home.at("settings.json").exists());
    Ok(())
}

#[test]
fn tệp_hộp_tin_hỏng_thì_giữ_bản_cũ_nêu_lý_do_và_bắt_đầu_danh_sách_mới() -> TestResult {
    let home = Home::new()?;
    fs::write(home.at("inbox.json"), "{ \"items\": [")?;
    let inbox = home.inbox();
    let state = inbox.state();
    assert!(state.items.is_empty());
    let problem = &state.problems[0].message;
    assert!(problem.contains("broken at line 1"), "{problem}");
    assert!(problem.contains("new list"), "{problem}");
    let aside = home.set_aside()?;
    assert_eq!(aside.len(), 1);
    assert_eq!(fs::read_to_string(&aside[0])?, "{ \"items\": [");
    assert!(problem.contains(&*aside[0].to_string_lossy()), "{problem}");

    inbox.observe(&[session(1, "/repo", "exited")]);
    assert_eq!(home.kept()?["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(inbox.state().problems.len(), 1);
    assert!(home.inbox().state().problems.is_empty());
    Ok(())
}

#[test]
fn tệp_hộp_tin_không_đọc_được_thì_không_bị_ghi_đè() -> TestResult {
    let home = Home::new()?;
    fs::write(home.at("inbox.json"), [0xff, 0xfe])?;
    fs::set_permissions(home.at("inbox.json"), fs::Permissions::from_mode(0o000))?;
    let inbox = home.inbox();
    inbox.observe(&[session(1, "/repo", "exited")]);
    let state = inbox.state();
    assert_eq!(state.items.len(), 1);
    assert!(state.problems[0].message.contains("cannot read"));
    fs::set_permissions(home.at("inbox.json"), fs::Permissions::from_mode(0o600))?;
    assert_eq!(fs::read(home.at("inbox.json"))?, [0xff, 0xfe]);
    Ok(())
}

#[test]
fn không_ghi_được_thì_mục_vẫn_hiện_kèm_lý_do_và_hết_lỗi_khi_ghi_lại_được() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    fs::create_dir(home.at("inbox.json"))?;
    inbox.observe(&[session(1, "/repo", "exited")]);
    let state = inbox.state();
    assert_eq!(state.items.len(), 1);
    assert!(state.problems[0].message.contains("inbox"));
    fs::remove_dir(home.at("inbox.json"))?;
    inbox.observe(&[session(2, "/repo", "exited")]);
    assert!(inbox.state().problems.is_empty());
    assert_eq!(home.kept()?["items"].as_array().map(Vec::len), Some(2));
    Ok(())
}

#[test]
fn cài_đặt_hỏng_thì_vẫn_báo_mọi_mục_và_nêu_lý_do() -> TestResult {
    let home = Home::new()?;
    fs::write(home.at("settings.json"), r#"{"inbox":{"done":"no"}}"#)?;
    let inbox = home.inbox();
    assert!(inbox.settings().is_err());
    inbox.observe(&[session(1, "/repo", "exited")]);
    let state = inbox.state();
    assert_eq!(kinds(&state), [InboxKind::Done]);
    assert!(state.problems[0].message.contains("inbox settings"));
    Ok(())
}

#[test]
fn mục_tin_mang_hãng_agent_và_tệp_cũ_chưa_có_hãng_vẫn_đọc_được() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    let mut codex = session(2, "/b", "exited");
    codex.name = "codex".to_owned();
    codex.family = Some(Family::Codex);
    inbox.observe(&[session(1, "/a", "exited"), codex]);
    let families: Vec<Option<Family>> =
        inbox.state().items.iter().map(|item| item.family).collect();
    assert_eq!(families, [Some(Family::Claude), Some(Family::Codex)]);
    assert_eq!(home.kept()?["items"][1]["family"], "codex");

    fs::write(
        home.at("inbox.json"),
        r#"{"items":[{"id":7,"agent":"claude","worktree":"/a","branch":"main","kind":"done","at":1,"read":false}],"dropped":0}"#,
    )?;
    let reopened = home.inbox();
    let state = reopened.state();
    assert_eq!(state.items.len(), 1);
    assert_eq!(state.items[0].family, None);
    assert!(state.problems.is_empty());
    Ok(())
}

#[test]
fn hai_desk_cùng_ghi_thì_không_mất_mục_và_không_trùng_mã() -> TestResult {
    let home = Home::new()?;
    let (one, two) = (home.inbox(), home.inbox());
    one.observe(&[session(1, "/a", "waiting")]);
    two.observe(&[session(1, "/b", "exited")]);
    one.observe(&[session(1, "/a", "exited")]);

    let state = one.state();
    let places: Vec<&str> = state.items.iter().map(|item| &*item.worktree).collect();
    assert_eq!(places, ["/a", "/b", "/a"]);
    let ids: Vec<u64> = state.items.iter().map(|item| item.id).collect();
    assert_eq!(ids, [1, 2, 3]);
    let sessions: Vec<_> = state.items.iter().map(|item| item.session).collect();
    assert_eq!(sessions, [Some(1), None, Some(1)]);
    let kept = home.kept()?;
    assert_eq!(kept["items"].as_array().map(Vec::len), Some(3));
    assert_eq!(kept["items"][1]["session"], 1);
    Ok(())
}

#[test]
fn mục_đã_đọc_ở_desk_này_không_bị_desk_kia_đổi_lại_thành_chưa_đọc() -> TestResult {
    let home = Home::new()?;
    home.inbox()
        .observe(&[session(1, "/a", "exited"), session(2, "/b", "exited")]);
    let (one, two) = (home.inbox(), home.inbox());
    one.mark_read(&[1]);
    two.mark_read(&[2]);
    let read = |state: InboxState| state.items.iter().map(|item| item.read).collect::<Vec<_>>();
    assert_eq!(read(two.state()), [true, true]);
    assert_eq!(read(home.inbox().state()), [true, true]);
    Ok(())
}

#[test]
fn nhiều_desk_ghi_dồn_dập_thì_giữ_đủ_mọi_mục() -> TestResult {
    let home = Home::new()?;
    let desks: Vec<Inbox> = (0..4).map(|_| home.inbox()).collect();
    std::thread::scope(|scope| {
        for (at, desk) in desks.iter().enumerate() {
            scope.spawn(move || {
                for id in 1..=20 {
                    desk.observe(&[session(id, &format!("/{at}"), "exited")]);
                }
            });
        }
    });
    let kept = home.kept()?;
    let items = kept["items"].as_array().ok_or("no items")?;
    let ids: std::collections::BTreeSet<_> = items.iter().map(|item| item["id"].as_u64()).collect();
    assert_eq!((items.len(), ids.len()), (80, 80));
    assert_eq!(kept["dropped"], 0);
    Ok(())
}

#[test]
fn tệp_hộp_tin_hỏng_khi_desk_đang_mở_thì_không_bị_ghi_đè() -> TestResult {
    let home = Home::new()?;
    let inbox = home.inbox();
    inbox.observe(&[session(1, "/a", "exited")]);
    fs::write(home.at("inbox.json"), "{ \"items\": [")?;
    inbox.observe(&[session(2, "/b", "exited")]);
    let state = inbox.state();
    assert_eq!(state.items.len(), 2);
    assert!(state.problems[0].message.contains("broken"));
    assert_eq!(fs::read_to_string(home.at("inbox.json"))?, "{ \"items\": [");
    Ok(())
}

#[test]
fn mở_lại_desk_thì_chỉ_mục_của_phiên_còn_chạy_mở_được_tab() -> TestResult {
    let home = Home::new()?;
    home.inbox()
        .observe(&[session(1, "/a", "waiting"), session(2, "/b", "exited")]);
    let sessions = |inbox: &Inbox| {
        let items = inbox.state().items;
        items.iter().map(|item| item.session).collect::<Vec<_>>()
    };
    let beside = home.inbox();
    beside.restore(&[], false);
    beside.mark_read(&[1]);
    assert_eq!(sessions(&beside), [None, None]);
    assert_eq!(home.kept()?["items"][0]["session"], 1);

    let alone = home.inbox();
    alone.restore(&[session(1, "/a", "waiting")], true);
    assert_eq!(sessions(&alone), [Some(1), None]);
    alone.mark_read(&[2]);
    let kept = home.kept()?;
    assert_eq!(kept["items"][0]["session"], 1);
    assert_eq!(kept["items"][1]["session"], Value::Null);
    alone.observe(&[session(1, "/a", "waiting")]);
    assert_eq!(alone.state().items.len(), 2);
    Ok(())
}
