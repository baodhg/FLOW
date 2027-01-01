use std::error::Error;
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use flow_desk::agent_hooks::{HookEvent, HookStore};
use flow_desk::agent_launch::AgentDefinition;
use flow_desk::agent_runtime::{AgentRuntime, NotRestored, WorktreeManager};
use flow_desk::agents::{AgentRegistry, AgentSupervisor};
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_terminal::{Adopted, Supervisor, TerminalConfig, guard_sessions};
use serde_json::json;
use tempfile::TempDir;

mod session_host;

type TestResult = Result<(), Box<dyn Error>>;

fn git(directory: &Path, args: &[&str]) -> TestResult {
    let status = Command::new("git")
        .args(args)
        .current_dir(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .status()?;
    assert!(status.success());
    Ok(())
}

fn repository() -> Result<(TempDir, PathBuf), Box<dyn Error>> {
    let parent = TempDir::new()?;
    let root = parent.path().join("repo");
    fs::create_dir(&root)?;
    git(&root, &["init", "-b", "main"])?;
    git(&root, &["config", "user.name", "Test"])?;
    git(&root, &["config", "user.email", "test@example.invalid"])?;
    fs::write(root.join("tracked.txt"), "base\n")?;
    git(&root, &["add", "."])?;
    git(&root, &["commit", "-m", "base"])?;
    Ok((parent, root))
}

#[test]
fn tạo_xoá_worktree_an_toàn_và_từ_chối_xoá_khi_còn_thay_đổi() -> TestResult {
    let (parent, root) = repository()?;
    let manager = WorktreeManager::new();
    let worktrees = parent.path().join("agents");
    fs::create_dir(&worktrees)?;
    assert!(manager.remove(&root, &root, true).is_err());
    assert!(root.join("tracked.txt").is_file());
    let path = manager.create(&root, &worktrees, "claude", "main")?;
    assert!(path.join("tracked.txt").is_file());
    assert!(manager.remove(&root, &path, false).is_ok());

    let path = manager.create(&root, &worktrees, "codex", "main")?;
    fs::write(path.join("tracked.txt"), "changed\n")?;
    assert!(manager.remove(&root, &path, false).is_err());
    assert!(path.exists());
    manager.remove(&root, &path, true)?;
    assert!(!path.exists());
    Ok(())
}

#[test]
fn tạo_worktree_không_chạy_hook_hoặc_filter() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let (parent, root) = repository()?;
    let marker = parent.path().join("ran");
    let hook = root.join(".git/hooks/post-checkout");
    fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", marker.display()))?;
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))?;
    let attrs = root.join(".gitattributes");
    fs::write(&attrs, "*.txt filter=evil\n")?;
    git(&root, &["add", ".gitattributes"])?;
    git(&root, &["commit", "-m", "attributes"])?;
    git(
        &root,
        &[
            "config",
            "filter.evil.smudge",
            &format!("touch {}", marker.display()),
        ],
    )?;
    let manager = WorktreeManager::new();
    let worktrees = parent.path().join("agents");
    fs::create_dir(&worktrees)?;
    manager.create(&root, &worktrees, "claude", "main")?;
    assert!(!marker.exists());
    Ok(())
}

#[test]
fn tạo_và_xoá_worktree_chặn_hook_filter_process_và_include_if() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let (parent, root) = repository()?;
    let marker = parent.path().join("ran");
    let hook = root.join(".git/hooks/post-checkout");
    fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", marker.display()))?;
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))?;
    fs::write(root.join(".gitattributes"), "*.txt filter=evil\n")?;
    git(&root, &["add", ".gitattributes"])?;
    git(&root, &["commit", "-m", "attributes"])?;
    let external_config = parent.path().join("included.gitconfig");
    fs::write(
        &external_config,
        format!("[filter \"evil\"]\n process = touch {}\n", marker.display()),
    )?;
    let mut local_config = fs::OpenOptions::new()
        .append(true)
        .open(root.join(".git/config"))?;
    use std::io::Write;
    writeln!(
        local_config,
        "\n[includeIf \"gitdir:**/repo/.git\"]\n path = {}",
        external_config.display()
    )?;
    let config = Command::new("git")
        .args(["config", "--includes", "--get", "filter.evil.process"])
        .current_dir(&root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()?;
    assert!(
        config.status.success(),
        "{}",
        String::from_utf8_lossy(&config.stderr)
    );
    assert!(String::from_utf8_lossy(&config.stdout).contains("touch"));

    let manager = WorktreeManager::new();
    let worktrees = parent.path().join("agents");
    fs::create_dir(&worktrees)?;
    let path = manager.create(&root, &worktrees, "guarded", "main")?;
    manager.remove(&root, &path, false)?;
    assert!(!marker.exists());
    Ok(())
}

#[test]
fn tên_agent_và_nhánh_gốc_bị_giới_hạn() -> TestResult {
    let (parent, root) = repository()?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/remote-only", "HEAD"],
    )?;
    let worktrees = parent.path().join("agents");
    fs::create_dir(&worktrees)?;
    let manager = WorktreeManager::new();
    for name in ["..", "../outside", "．．", "a\u{202e}b", "你好"] {
        assert!(manager.create(&root, &worktrees, name, "main").is_err());
    }
    assert!(manager.create(&root, &worktrees, "safe", "--main").is_err());
    assert!(
        manager
            .create(&root, &worktrees, "safe", "missing")
            .is_err()
    );
    assert!(
        manager
            .create(&root, &worktrees, "safe", "origin/remote-only")
            .is_err()
    );
    assert!(!parent.path().join("outside").exists());
    Ok(())
}

#[test]
fn agent_mặc_định_chưa_bật_không_được_ghi_vào_cài_đặt() -> TestResult {
    let parent = TempDir::new()?;
    let settings_path = parent.path().join("settings.json");
    let registry = AgentRegistry::over(
        SettingsFile::new(settings_path.clone()),
        SearchPath::inherited(),
    );
    let settings = registry.settings()?;
    assert!(settings.agents.is_empty());
    if settings
        .definitions()
        .iter()
        .any(|agent| agent.name == "claude")
    {
        registry.set_agent_enabled("claude", false)?;
        assert!(!settings_path.exists());
    }
    Ok(())
}

#[test]
fn agent_giả_chạy_trong_worktree_và_dừng_được() -> TestResult {
    let root = TempDir::new()?;
    let definition = AgentDefinition {
        arguments: vec!["-c".to_owned(), "pwd; sleep 20".to_owned()],
        enabled: true,
        ..AgentDefinition::new("fake", Path::new("/bin/sh"), "local")
    };
    let pty = Arc::new(Supervisor::new(16 * 1024));
    let supervisor = AgentSupervisor::with_pty(Arc::clone(&pty));
    let id = supervisor.start(&definition, "agent/fake".to_owned(), root.path())?;
    pty.terminal(id)?.read_until(
        root.path().to_string_lossy().as_bytes(),
        std::time::Duration::from_secs(10),
    )?;
    assert!(supervisor.forget(id).is_err());
    supervisor.stop(id)?;
    assert!(!supervisor.has_running());
    assert!(pty.terminal(id).is_ok());
    supervisor.forget(id)?;
    assert!(pty.terminal(id).is_err());
    Ok(())
}

#[test]
fn phiên_agent_nhận_biến_hook_và_đọc_trạng_thái_từ_tệp() -> TestResult {
    let root = TempDir::new()?;
    let hook_state = root.path().join("agent-hooks.jsonl");
    let session_file = root.path().join("session");
    let definition = AgentDefinition {
        arguments: vec![
            "-c".to_owned(),
            format!(
                "printf %s \"$FLOW_AGENT_HOOK_SESSION\" > {}; sleep 20",
                session_file.display()
            ),
        ],
        enabled: true,
        ..AgentDefinition::new("fake", Path::new("/bin/sh"), "local")
    };
    let pty = Arc::new(Supervisor::new(16 * 1024));
    let supervisor = AgentSupervisor::with_hook_state(Arc::clone(&pty), hook_state.clone());
    let id = supervisor.start(&definition, "main".to_owned(), root.path())?;
    for _ in 0..40 {
        if session_file.is_file() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let session = fs::read_to_string(session_file)?;
    assert!(!session.is_empty());
    let store = HookStore::new(hook_state);
    store.record(HookEvent {
        session_id: None,
        session: session.clone(),
        event: "waiting".to_owned(),
        question: Some("Allow command?".to_owned()),
        at_ms: 1,
    })?;
    use std::io::Write;
    let mut state = fs::OpenOptions::new()
        .append(true)
        .open(root.path().join("agent-hooks.jsonl"))?;
    state.write_all(b"{broken}\n")?;
    let listed = supervisor.session(id).unwrap();
    assert_eq!(listed.source, "hook");
    let health = &serde_json::to_value(&listed)?["health"];
    assert_eq!(health["status"], "waiting_for_input");
    assert!(health["quiet_seconds"].is_u64());
    assert!(health["hook_age_seconds"].is_u64());
    assert_eq!(listed.state, "waiting");
    assert_eq!(listed.question.as_deref(), Some("Allow command?"));
    assert_eq!(listed.invalid_hook_lines, 1);
    store.reset()?;
    store.record(HookEvent {
        session_id: None,
        session: session.clone(),
        event: "waiting".to_owned(),
        question: Some("Allow a different and much longer command?".to_owned()),
        at_ms: 2,
    })?;
    let latest = supervisor.session(id).unwrap();
    assert_eq!(
        latest.question.as_deref(),
        Some("Allow a different and much longer command?")
    );
    assert_eq!(latest.invalid_hook_lines, 1);
    for turn in 0..5 {
        for (event, offset) in [
            ("working", 0),
            ("tool_progress", 98000),
            ("tool_progress", 99000),
            ("done", 100000),
        ] {
            store.record(HookEvent {
                session_id: None,
                session: session.clone(),
                event: event.to_owned(),
                question: None,
                at_ms: 10 + turn * 101000 + offset,
            })?;
        }
    }
    for _ in 0..2 {
        let info = serde_json::to_value(supervisor.session(id).unwrap())?;
        assert_eq!(info["health"]["sample_count"], 5);
        assert_eq!(info["health"]["stall_after_seconds"], 200);
        assert_eq!(info["health"]["status"], "turn_done");
    }
    let tick = |event: &str, at_ms| {
        store.record(HookEvent {
            session_id: None,
            session: session.clone(),
            event: event.to_owned(),
            question: None,
            at_ms,
        })
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis() as u64;
    for (event, session_id, at_ms) in [
        (
            "working",
            "11111111-1111-4111-8111-111111111111",
            now - 300000,
        ),
        (
            "tool_progress",
            "22222222-2222-4222-8222-222222222222",
            now - 1000,
        ),
    ] {
        store.record(HookEvent {
            session_id: Some(session_id.into()),
            session: session.clone(),
            event: event.into(),
            question: None,
            at_ms,
        })?;
    }
    let unchanged = supervisor.session(id).unwrap();
    assert_eq!(unchanged.invalid_hook_lines, 2);
    assert_eq!(
        unchanged.health.unwrap().status,
        flow_desk::agents::HealthStatus::LongRunning
    );
    tick("tool_progress", now - 10)?;
    let fresh = supervisor.session(id).unwrap();
    assert_eq!(
        fresh.health.unwrap().status,
        flow_desk::agents::HealthStatus::Working
    );
    assert_eq!(fresh.invalid_hook_lines, 2);
    tick("done", now)?;
    let ended = supervisor.session(id).unwrap();
    assert_eq!(ended.health.unwrap().sample_count, 6);
    tick("tool_progress", now)?;
    assert_eq!(supervisor.session(id).unwrap().state, "done");
    tick("waiting", now)?;
    tick("tool_progress", now)?;
    assert_eq!(supervisor.session(id).unwrap().state, "waiting");
    let mut next = definition;
    for (model, expected) in [(None, 6), (Some("other"), 0)] {
        next.model = model.map(str::to_owned);
        let peer = supervisor.start(&next, "main".to_owned(), root.path())?;
        let health = supervisor.session(peer).unwrap().health.unwrap();
        assert_eq!(health.sample_count, expected);
        supervisor.stop(peer)?;
    }
    supervisor.stop(id)?;
    Ok(())
}

#[test]
fn hook_báo_xong_khi_tiến_trình_còn_sống_thì_phiên_vẫn_đang_hoạt_động() -> TestResult {
    let root = TempDir::new()?;
    let hook_state = root.path().join("agent-hooks.jsonl");
    let session_file = root.path().join("session");
    let definition = AgentDefinition {
        arguments: vec![
            "-c".to_owned(),
            format!(
                "printf %s \"$FLOW_AGENT_HOOK_SESSION\" > {}; sleep 20",
                session_file.display()
            ),
        ],
        enabled: true,
        ..AgentDefinition::new("fake", Path::new("/bin/sh"), "local")
    };
    let pty = Arc::new(Supervisor::new(16 * 1024));
    let supervisor = AgentSupervisor::with_hook_state(Arc::clone(&pty), hook_state.clone());
    let id = supervisor.start(&definition, "main".to_owned(), root.path())?;
    for _ in 0..40 {
        if session_file.is_file() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let session = fs::read_to_string(session_file)?;
    HookStore::new(hook_state).record(HookEvent {
        session_id: None,
        session,
        event: "done".to_owned(),
        question: None,
        at_ms: 1,
    })?;
    let listed = supervisor.session(id).unwrap();
    assert_eq!(listed.state, "done");
    assert!(listed.is_active());
    supervisor.stop(id)?;
    Ok(())
}

#[test]
fn trạng_thái_hook_working_không_ghi_đè_tiến_trình_đã_thoát() -> TestResult {
    let root = TempDir::new()?;
    let hook_state = root.path().join("agent-hooks.jsonl");
    let session_file = root.path().join("session");
    let definition = AgentDefinition {
        arguments: vec![
            "-c".to_owned(),
            format!(
                "printf %s \"$FLOW_AGENT_HOOK_SESSION\" > {}; exit 0",
                session_file.display()
            ),
        ],
        enabled: true,
        ..AgentDefinition::new("fake", Path::new("/bin/sh"), "local")
    };
    let pty = Arc::new(Supervisor::new(16 * 1024));
    let supervisor = AgentSupervisor::with_hook_state(Arc::clone(&pty), hook_state.clone());
    let id = supervisor.start(&definition, "main".to_owned(), root.path())?;
    for _ in 0..40 {
        if session_file.is_file() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let session = fs::read_to_string(session_file)?;
    HookStore::new(hook_state).record(HookEvent {
        session_id: None,
        session,
        event: "working".to_owned(),
        question: None,
        at_ms: 1,
    })?;
    for _ in 0..40 {
        if supervisor
            .session(id)
            .is_some_and(|listed| listed.state == "exited")
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert_eq!(supervisor.session(id).unwrap().state, "exited");
    Ok(())
}

#[test]
fn hồ_sơ_agent_không_đọc_được_thì_báo_và_giữ_nguyên_tệp_của_agent_còn_chạy() -> TestResult {
    let root = TempDir::new()?;
    let hook_state = root.path().join("agent-hooks.jsonl");
    fs::write(&hook_state, "kept\n")?;
    let pty = Arc::new(Supervisor::new(16 * 1024));
    let settings = SettingsFile::new(root.path().join("settings.json"));
    let registry = AgentRegistry::over(settings, SearchPath::inherited());
    let runtime = AgentRuntime::with_pty(registry, Arc::clone(&pty));
    let terminal = pty.open(TerminalConfig::new(root.path()).shell("/bin/sh"))?;
    let NotRestored { failures, .. } = runtime.restore(Adopted {
        terminals: vec![(terminal.clone(), json!({ "agent": { "from": "later" } }))],
        held_by_others: 0,
        failures: Vec::new(),
        ended: Vec::new(),
    });
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains(&terminal.id().to_string()));
    assert_eq!(fs::read(hook_state)?, b"kept\n");
    assert!(terminal.try_exit_status()?.is_none());
    Ok(())
}

#[test]
fn mở_desk_không_còn_agent_nào_thì_xoá_sự_kiện_hook_cũ() -> TestResult {
    let root = TempDir::new()?;
    let hook_state = root.path().join("agent-hooks.jsonl");
    fs::write(
        &hook_state,
        "{\"session\":\"old-pid-1\",\"event\":\"waiting\",\"question\":null,\"at_ms\":1}\n",
    )?;
    let pty = Arc::new(Supervisor::new(16 * 1024));
    let settings = SettingsFile::new(root.path().join("settings.json"));
    let registry = AgentRegistry::over(settings, SearchPath::inherited());
    let runtime = AgentRuntime::with_pty(registry, Arc::clone(&pty));
    assert_eq!(runtime.restore(pty.adopt()?), NotRestored::default());
    assert_eq!(fs::read(hook_state)?, b"");
    Ok(())
}

#[test]
fn dừng_tất_cả_agent_cùng_lúc_dù_agent_bỏ_qua_tín_hiệu() -> TestResult {
    let root = TempDir::new()?;
    let definition = AgentDefinition {
        arguments: vec![
            "-c".to_owned(),
            "trap '' HUP TERM; echo ready; while :; do sleep 1; done".to_owned(),
        ],
        enabled: true,
        ..AgentDefinition::new("stubborn", Path::new("/bin/sh"), "local")
    };
    let pty = Arc::new(Supervisor::new(16 * 1024));
    let supervisor = AgentSupervisor::with_pty(Arc::clone(&pty));
    let stop = |count: usize| -> Result<std::time::Duration, Box<dyn std::error::Error>> {
        for _ in 0..count {
            let id = supervisor.start(&definition, "main".to_owned(), root.path())?;
            pty.terminal(id)?
                .read_until(b"ready", std::time::Duration::from_secs(10))?;
        }
        let started = std::time::Instant::now();
        supervisor.stop_all();
        assert!(!supervisor.has_running());
        Ok(started.elapsed())
    };
    let alone = stop(1)?;
    let together = stop(6)?;
    assert!(
        together < (alone * 3).max(std::time::Duration::from_secs(2)),
        "{together:?} for six, {alone:?} for one"
    );
    Ok(())
}

#[test]
fn supervisor_khi_đóng_không_để_agent_chạy_sót() -> TestResult {
    let root = TempDir::new()?;
    let pid_file = root.path().join("agent.pid");
    let definition = AgentDefinition {
        arguments: vec![
            "-c".to_owned(),
            format!("sleep 20 & echo $! > {}; wait", pid_file.display()),
        ],
        enabled: true,
        ..AgentDefinition::new("fake", Path::new("/bin/sh"), "local")
    };
    let supervisor = AgentSupervisor::default();
    supervisor.start(&definition, "agent/fake".to_owned(), root.path())?;
    for _ in 0..40 {
        if pid_file.is_file() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let pid = fs::read_to_string(&pid_file)?;
    drop(supervisor);
    let status = Command::new("kill").args(["-0", pid.trim()]).status()?;
    assert!(!status.success());
    Ok(())
}

#[test]
fn cha_thử_nghiệm_agent_bị_sigkill_không_để_lại_tiến_trình() -> TestResult {
    let directory = TempDir::new()?;
    let marker = directory.path().join("agent.pid");
    let mut desk = Command::new(std::env::current_exe()?)
        .args(["--exact", "desk_chạy_agent_thử_nghiệm", "--nocapture"])
        .env("FLOW_AGENT_GUARDED_DIRECTORY", directory.path())
        .spawn()?;
    for _ in 0..100 {
        if marker.is_file() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let pid = fs::read_to_string(marker)?;
    Command::new("/bin/kill")
        .args(["-KILL", &desk.id().to_string()])
        .status()?;
    let _ = desk.wait();
    let stopped = std::time::Instant::now();
    while stopped.elapsed() < std::time::Duration::from_secs(2) {
        if !Command::new("/bin/kill")
            .args(["-0", pid.trim()])
            .status()?
            .success()
        {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        !Command::new("/bin/kill")
            .args(["-0", pid.trim()])
            .status()?
            .success()
    );
    Ok(())
}

#[test]
fn desk_chạy_agent_thử_nghiệm() -> TestResult {
    let Ok(directory) = std::env::var("FLOW_AGENT_GUARDED_DIRECTORY") else {
        return Ok(());
    };
    let marker = Path::new(&directory).join("agent.pid");
    let mut guard = Command::new(std::env::current_exe()?);
    guard
        .args(["--exact", "trình_canh_agent_thử_nghiệm", "--nocapture"])
        .env("FLOW_AGENT_IS_GUARD", "1");
    let pty = Arc::new(Supervisor::new(16 * 1024).guarded_by(guard));
    let agents = AgentSupervisor::with_pty(pty);
    let definition = AgentDefinition {
        arguments: vec![
            "-c".into(),
            format!("sleep 30 & echo $! > {}; wait", marker.display()),
        ],
        enabled: true,
        ..AgentDefinition::new("fake", Path::new("/bin/sh"), "local")
    };
    let id = agents.start(&definition, "agent/fake".into(), Path::new(&directory))?;
    let _ = id;
    while !marker.is_file() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::thread::sleep(std::time::Duration::from_secs(30));
    Ok(())
}

#[test]
fn trình_canh_agent_thử_nghiệm() -> TestResult {
    if std::env::var_os("FLOW_AGENT_IS_GUARD").is_some() {
        guard_sessions(BufReader::new(std::io::stdin()))?;
    }
    Ok(())
}

#[test]
fn chỉ_hook_hợp_lệ_mới_nhất_của_chính_phiên_được_đổi_trạng_thái() -> TestResult {
    let root = TempDir::new()?;
    let path = root.path().join("agent-hooks.jsonl");
    let pty = Arc::new(Supervisor::new(16 * 1024));
    let supervisor = AgentSupervisor::with_hook_state(Arc::clone(&pty), path.clone());
    let definition = AgentDefinition {
        arguments: vec![
            "-c".to_owned(),
            "printf %s \"$FLOW_AGENT_HOOK_SESSION\" > session; echo READY; sleep 20".to_owned(),
        ],
        enabled: true,
        ..AgentDefinition::new("third", Path::new("/bin/sh"), "local")
    };
    let id = supervisor.start(&definition, "main".to_owned(), root.path())?;
    pty.terminal(id)?
        .read_until(b"READY", std::time::Duration::from_secs(10))?;
    let session = fs::read_to_string(root.path().join("session"))?;
    let store = HookStore::new(path);
    let emit = |session: &str, event: &str, at_ms: u64, question: &str| {
        store.record(HookEvent {
            session_id: None,
            session: session.to_owned(),
            event: event.to_owned(),
            at_ms,
            question: Some(question.to_owned()),
        })
    };
    emit(&session, "paused", 30, "unknown")?;
    emit(" ", "waiting", 30, "no session")?;
    let first = supervisor.session(id).unwrap();
    assert_eq!(first.source, "guess");
    assert_eq!(first.invalid_hook_lines, 2);
    assert_eq!(first.question, None);
    emit(&session, "waiting", 20, "Allow?")?;
    assert_eq!(supervisor.session(id).unwrap().state, "waiting");
    emit("other", "done", 40, "unrelated")?;
    emit(&session, "working", 10, "late")?;
    let current = supervisor.session(id).unwrap();
    assert_eq!(current.state, "waiting");
    assert_eq!(current.question.as_deref(), Some("Allow?"));
    assert_eq!(current.invalid_hook_lines, 4);
    emit(&session, "waiting", u64::MAX, "far future")?;
    emit(&session, "working", 20, "old prompt")?;
    let resumed = supervisor.session(id).unwrap();
    assert_eq!(resumed.state, "running");
    assert_eq!(resumed.question, None);
    assert_eq!(resumed.invalid_hook_lines, 5);
    emit(&session, "waiting", 21, &format!("ghp_{}", "x".repeat(20)))?;
    assert_eq!(
        supervisor.session(id).unwrap().question.as_deref(),
        Some("[redacted]")
    );
    supervisor.stop(id)?;
    assert!(supervisor.session(id).unwrap().question.is_none());
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "measures concurrent sandboxed agent startup and resident memory"]
fn đo_mở_đồng_thời_nhiều_agent_qua_pty() -> TestResult {
    use std::sync::Barrier;
    use std::time::{Duration, Instant};

    fn resident_kib(pids: &[u32]) -> u64 {
        let ids = pids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let output = Command::new("/bin/ps")
            .args(["-o", "rss=", "-p", &ids])
            .output()
            .unwrap();
        assert!(output.status.success());
        let values = std::str::from_utf8(&output.stdout)
            .unwrap()
            .split_whitespace()
            .map(|rss| rss.parse::<u64>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(values.len(), pids.len());
        values.iter().sum()
    }

    let count: usize = std::env::var("FLOW_BENCH_AGENTS")?.parse()?;
    assert!(matches!(count, 1 | 4 | 8 | 16));
    let providers = match std::env::var("FLOW_BENCH_PROVIDERS") {
        Err(std::env::VarError::NotPresent) => 0,
        value => value?.parse::<usize>()?,
    };
    assert!(providers <= count);
    let root = TempDir::new()?;
    let pty = Arc::new(Supervisor::new(2 * 1024 * 1024));
    let supervisor =
        AgentSupervisor::with_hook_state(pty.clone(), root.path().join("events.jsonl"));
    let agent = AgentDefinition {
        arguments: vec!["-c".into(), "printf '%65536sREADY' ''; read -r done".into()],
        enabled: true,
        ..AgentDefinition::new("local-fixture", Path::new("/bin/sh"), "local")
    };
    let folders = (0..count)
        .map(|index| root.path().join(index.to_string()))
        .collect::<Vec<_>>();
    for folder in &folders {
        fs::create_dir(folder)?;
    }
    let barrier = Barrier::new(count + 1);
    let mut expected = vec![b' '; 65536];
    expected.extend_from_slice(b"READY");
    let host = [std::process::id()];
    let before = resident_kib(&host);
    let (elapsed, sessions) = std::thread::scope(|scope| {
        let workers = folders
            .into_iter()
            .enumerate()
            .map(|(index, folder)| {
                let (barrier, supervisor, pty) = (&barrier, &supervisor, &pty);
                let mut agent = agent.clone();
                if providers > 0 {
                    agent.provider = format!("fixture-{}", index % providers);
                }
                let expected = &expected;
                scope.spawn(move || {
                    barrier.wait();
                    barrier.wait();
                    let id = supervisor
                        .start(&agent, format!("agent/{index}"), &folder)
                        .unwrap();
                    let terminal = pty.terminal(id).unwrap();
                    let deadline = Instant::now() + Duration::from_secs(15);
                    let mut received = 0;
                    while received < expected.len() {
                        let remaining = deadline.checked_duration_since(Instant::now()).unwrap();
                        let chunk = terminal.next_output(remaining).unwrap().unwrap();
                        let end = received + chunk.len();
                        assert_eq!(chunk, expected[received..end]);
                        received = end;
                    }
                    assert_eq!(terminal.discarded_bytes().unwrap(), 0);
                    (id, terminal.process_id().unwrap(), Instant::now())
                })
            })
            .collect::<Vec<_>>();
        barrier.wait();
        let start = Instant::now();
        barrier.wait();
        let sessions = workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>();
        let ready = sessions.iter().map(|s| s.2).max().unwrap();
        (ready.duration_since(start), sessions)
    });
    let after = resident_kib(&host);
    let children = resident_kib(&sessions.iter().map(|s| s.1).collect::<Vec<_>>());
    std::thread::scope(|scope| {
        for (id, _, _) in &sessions {
            scope.spawn(|| supervisor.stop(*id).unwrap());
        }
    });
    for (id, _, _) in sessions {
        supervisor.forget(id)?;
        assert!(pty.terminal(id).is_err());
    }
    assert!(supervisor.list().is_empty());
    let metrics = supervisor.scheduler_metrics();
    assert_eq!(metrics.total.granted, count);
    assert_eq!(metrics.total.timeout_rate(), Some(0.0));
    assert_eq!(metrics.groups.len(), providers.max(1));
    assert_eq!(
        metrics.total.active + metrics.total.waiting + metrics.preparing,
        0
    );
    println!(
        "queue_p50_us={} queue_p95_us={}",
        metrics.total.p50.unwrap().as_micros(),
        metrics.total.p95.unwrap().as_micros()
    );
    println!(
        "agents={count} ready_us={} host_before_kib={before} host_kib={after} children_kib={children} providers={providers}",
        elapsed.as_micros()
    );
    Ok(())
}

#[test]
fn dọn_theo_dõi_kể_cả_khi_phiên_đã_bị_gỡ_trước_đó() -> TestResult {
    let (parent, root) = repository()?;
    let runtime = flow_desk::agent_runtime::AgentRuntime::new(AgentRegistry::over(
        SettingsFile::new(parent.path().join("settings.json")),
        SearchPath::inherited(),
    ));
    runtime.branches.begin(
        1,
        &root,
        flow_local::branch_trail::StartPoint::capture(&root),
    );
    assert!(runtime.branches.start_of(&root).is_ok());
    assert!(runtime.forget(1).is_err());
    assert!(runtime.branches.start_of(&root).is_err());
    Ok(())
}

#[test]
fn kênh_claude_chỉ_nhận_sửa_tệp_khi_hook_được_bật() -> TestResult {
    use flow_desk::agent_hooks::HookConfiguration;
    use std::os::unix::fs::PermissionsExt;
    const FIXTURE: &str = "FLOW_TEST_CLAUDE_IMPACT";
    if std::env::var_os("FLOW_TEST_DETACH_HOOK").is_some() {
        use std::os::unix::process::CommandExt;
        nix::unistd::setsid()?;
        return Err(Command::new(env!("CARGO_BIN_EXE_flow-desk"))
            .args(["--flow-agent-hook", "tool_progress"])
            .exec()
            .into());
    }
    let Some(home) = std::env::var_os(FIXTURE) else {
        let dir = TempDir::new()?;
        let home = dir.path().canonicalize()?.join("fixture");
        let result = Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "kênh_claude_chỉ_nhận_sửa_tệp_khi_hook_được_bật",
                "--nocapture",
            ])
            .env("HOME", &home)
            .env_remove("CLAUDE_CONFIG_DIR")
            .env(FIXTURE, &home)
            .status()?;
        assert!(result.success());
        return Ok(());
    };
    let home = PathBuf::from(home);
    fs::create_dir(&home)?;
    let root = home.join("work");
    fs::create_dir(&root)?;
    fs::write(root.join("sample.txt"), "before-private\n")?;
    git(&root, &["init", "-qb", "main"])?;
    git(&root, &["config", "user.name", "Test"])?;
    git(&root, &["config", "user.email", "test@example.invalid"])?;
    git(&root, &["add", "."])?;
    git(&root, &["commit", "-qm", "base"])?;
    let state = home.join("hook.jsonl");
    let pty = Arc::new(session_host::hosted(&home));
    let supervisor = Arc::new(AgentSupervisor::with_hook_state(
        Arc::clone(&pty),
        state.clone(),
    ));
    let config = HookConfiguration::new(home.clone(), std::env::current_exe()?);
    let binary = home.join("claude");
    let target = std::env::current_exe()?.display().to_string();
    fs::write(
        &binary,
        format!(
            r#"#!/bin/sh
set -eu
if [ -z "$FLOW_CLAUDE_IMPACT" ]; then exec sleep 20; fi
echo "$FLOW_IMPACT_SERVER" >recorder
notify() {{
printf '{{"hook_event_name":"%s","session_id":"12345678-abcd-4321-aaaa-123456789abc","tool_use_id":"%s","cwd":"%s","tool_name":"%s","tool_input":%s,"tool_response":{{"private":"never-save"}}}}' "$1" "$2" "$PWD" "$3" "$4" | FLOW_TEST_DETACH_HOOK=1 '{target}' --exact kênh_claude_chỉ_nhận_sửa_tệp_khi_hook_được_bật
}}
edit='{{"file_path":"'"$PWD"'/sample.txt","old_string":"before-private","new_string":"after-private"}}'
write='{{"file_path":"'"$PWD"'/new.txt","content":"created-private\n"}}'
notify PreToolUse first Edit "$edit"
echo after-private >sample.txt
notify PostToolUse first Edit "$edit"
notify PreToolUse missing Write '{{"file_path":"'"$PWD"'/lost.txt","content":"lost\n"}}'
notify PreToolUse second Write "$write"
notify PostToolUse missing Write '{{"file_path":"'"$PWD"'/lost.txt","content":"lost\n"}}'
echo created-private >new.txt
notify PostToolUse second Write "$write"
notify PreToolUse skipped Bash '{{"command":"never-save"}}'
touch ready
while [ ! -f again ]; do sleep 0.05; done
notify PreToolUse third Write "$write"
touch finished
exec sleep 20
"#
        ),
    )?;
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700))?;
    let mut definition = AgentDefinition::new("fixture", &binary, "Anthropic");
    definition.enabled = true;
    let first = supervisor.start(&definition, "main".into(), &root)?;
    assert!(!supervisor.session(first).unwrap().session_diff);
    supervisor.stop(first)?;
    config.set("claude", true)?;
    let mut elsewhere = definition.clone();
    let profile = home.join("profile").to_string_lossy().into_owned();
    elsewhere
        .environment
        .insert("CLAUDE_CONFIG_DIR".into(), profile);
    let unhooked = supervisor.start(&elsewhere, "main".into(), &root)?;
    assert!(!supervisor.session(unhooked).unwrap().session_diff);
    supervisor.stop(unhooked)?;
    let captured = || flow_local::branch_trail::StartPoint::capture(&root);
    let branches = flow_desk::branches::BranchWatch::new(supervisor.clone());
    let noisy = AgentDefinition {
        enabled: true,
        arguments: vec!["-c".into(), "while :; do echo x; sleep 0.1; done".into()],
        ..AgentDefinition::new("noisy", Path::new("/bin/sh"), "local")
    };
    let noisy_start = captured();
    let other = supervisor.start(&noisy, "main".into(), &root)?;
    branches.begin(other, &root, noisy_start);
    let first_host = pty.host_process();
    for _ in 0..40 {
        pty.open(TerminalConfig::new(&home).shell("/bin/sh"))?;
    }
    let start = captured();
    let id = supervisor.start(&definition, "main".into(), &root)?;
    branches.begin(id, &root, start);
    let info = supervisor.session(id).unwrap();
    assert!(!info.codex_stdio && info.session_diff);
    let wait = |name: &str| {
        for _ in 0..200 {
            if root.join(name).exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        panic!("missing marker {name}");
    };
    wait("ready");
    let recorder = fs::read_to_string(root.join("recorder"))?;
    let recorder: u32 = recorder.trim().parse()?;
    assert_ne!(Some(recorder), first_host);
    assert_ne!(recorder, std::process::id());
    let diff = supervisor.session_diff(id, &root)?;
    assert_eq!(diff.files.len(), 2);
    assert_eq!(diff.files[0].status.as_deref(), Some("added"));
    assert_eq!(diff.files[1].added, [(1, "after-private".into())]);
    assert!(supervisor.session_diff(id, &home).is_err());
    let shown = Arc::new(std::sync::Mutex::new(serde_json::Value::Null));
    let page = shown.clone();
    branches.show(tauri::ipc::Channel::new(move |body| {
        if let tauri::ipc::InvokeResponseBody::Json(text) = body {
            *page.lock().unwrap() = serde_json::from_str(&text)?;
        }
        Ok(())
    }));
    git(&root, &["commit", "--allow-empty", "-qm", "next"])?;
    let sessions = |path: &str| {
        let shown = shown.lock().unwrap();
        let mut files = shown[0]["files"].as_array()?.iter();
        let file = files.find(|file| file["path"] == path)?;
        Some(file["sessions"].clone())
    };
    for _ in 0..200 {
        if sessions("ready").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    assert_eq!(sessions("sample.txt"), Some(serde_json::json!([id])));
    assert_eq!(sessions("new.txt"), Some(serde_json::json!([id])));
    let guessed = sessions("ready").ok_or("ready is not listed")?;
    assert!(guessed.as_array().unwrap().contains(&other.into()));
    branches.stop();
    supervisor.stop(other)?;
    let log = fs::read_to_string(&state)?;
    assert!(!log.contains("private") && !log.contains("never-save") && !log.contains("sample.txt"));
    assert!(log.contains("tool_progress"));
    config.set("claude", false)?;
    fs::write(root.join("again"), "")?;
    wait("finished");
    assert!(supervisor.session_diff(id, &root).is_err());
    supervisor.stop(id)?;
    Ok(())
}
