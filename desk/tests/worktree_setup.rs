use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use flow_desk::agent_launch::{AgentChange, EnvironmentChange};
use flow_desk::agent_runtime::{AgentPlace, AgentRequest, AgentRuntime};
use flow_desk::agents::{AgentRegistry, AgentSessionInfo};
use flow_desk::git_turns::Scope;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_desk::terminals::Terminals;
use flow_desk::worktree_command::CommandState;
use flow_desk::worktree_setup::{SetupCommands, WorktreeSetup, approve, save_personal};
use flow_terminal::Supervisor;
use tauri::ipc::{Channel, InvokeResponseBody};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

const PATIENT: Duration = Duration::from_secs(20);

#[test]
fn giữ_cây_khi_lỗi_sau_khi_chép_tệp_kể_cả_tệp_git_bỏ_qua() -> TestResult {
    for ignored in [false, true] {
        let desk = Desk::with(
            WorktreeSetup::new(
                None,
                None,
                vec!["local.data".to_owned()],
                vec!["missing".to_owned()],
                "wait".to_owned(),
            ),
            |_| Ok(SearchPath::inherited()),
        )?;
        if ignored {
            fs::write(desk.repo.join(".git/info/exclude"), "local.data")?;
        }
        fs::write(desk.repo.join("local.data"), "keep")?;
        let error = desk.start("partial").err().ok_or("expected setup error")?;
        let tree = desk.worktree("partial");
        assert!(tree.exists(), "{error}");
        assert_eq!(fs::read_to_string(tree.join("local.data"))?, "keep");
        assert!(error.to_string().contains("missing"), "{error}");
        assert!(
            error
                .to_string()
                .contains(&tree.canonicalize()?.display().to_string()),
            "{error}"
        );
        assert!(!desk.agent_has_started());
    }
    Ok(())
}

#[test]
fn giữ_cây_mới_và_báo_đường_dẫn_khi_giao_mcp_lỗi() -> TestResult {
    let mut desk = Desk::new("true", None, "now")?;
    let home = desk.home.path();
    let file = home.join("broken.json");
    fs::write(&file, "{")?;
    desk.runtime = desk
        .runtime
        .sharing(flow_desk::mcp_servers::McpServers::new(
            SettingsFile::new(file),
            SearchPath::inherited(),
            home.to_owned(),
        ));
    let error = desk.start("failed").err().ok_or("expected launch error")?;
    let tree = desk.worktree("failed");
    assert!(tree.exists(), "{error}");
    assert!(
        error
            .to_string()
            .contains(&tree.canonicalize()?.display().to_string()),
        "{error}"
    );
    assert!(!desk.agent_has_started());
    Ok(())
}

#[test]
fn hạ_quyền_hoặc_tắt_agent_khi_chờ_setup_thì_không_chạy_với_cấu_hình_cũ() -> TestResult {
    use flow_desk::agent_launch::Permission;

    for disable in [false, true] {
        let desk = Desk::new("while [ ! -f go ]; do sleep 0.05; done", None, "wait")?;
        let registry = &desk.runtime.registry;
        let change =
            |permission| registry.save_launch(&AgentChange::AllAgents { permission }, |_| true);
        if !disable {
            change(Permission::Auto)?;
        }
        let started = desk.start("waiting")?;
        if disable {
            registry.set_agent_enabled("codex", false)?;
        } else {
            change(Permission::Ask)?;
        }
        fs::write(Path::new(&started.worktree).join("go"), "")?;
        let result = desk.wait_for(started.id, |s| s.has_started || s.state == "failed")?;
        assert!(!result.has_started);
        assert!(
            result
                .error
                .as_deref()
                .unwrap_or_default()
                .contains("agent settings changed")
        );
        assert!(!desk.agent_has_started());
    }
    Ok(())
}

#[test]
fn chờ_setup_xong_thì_agent_mới_chạy_và_lệnh_tạo_phiên_không_bị_chặn() -> TestResult {
    let desk = Desk::new(
        "while [ ! -f go ]; do sleep 0.05; done; pwd -P > where",
        None,
        "wait",
    )?;
    let started = desk.start("one")?;
    assert_eq!(started.state, "setup");
    assert!(!started.has_started);
    assert!(
        started
            .setup
            .as_ref()
            .is_some_and(|setup| setup.is_running())
    );
    assert_ne!(
        started.setup.as_ref().map(|setup| setup.terminal),
        Some(started.id)
    );
    assert!(desk.runtime.supervisor.has_running());
    assert!(!desk.agent_has_started());

    let folder = PathBuf::from(&started.worktree);
    fs::write(folder.join("go"), "")?;
    let running = desk.wait_for(started.id, |session| session.has_started)?;
    assert_eq!(running.id, started.id);
    assert_eq!(running.setup.and_then(|setup| setup.exit_code), Some(0));
    until(|| desk.agent_has_started())?;
    let place = fs::read_to_string(folder.join("where"))?;
    assert_eq!(Path::new(place.trim()), folder.canonicalize()?);
    Ok(())
}

#[test]
fn setup_lỗi_thì_agent_không_chạy_phiên_nêu_mã_thoát_và_giữ_worktree() -> TestResult {
    let desk = Desk::new("printf setup-failed; exit 7", None, "wait")?;
    let id = desk.start("one")?.id;
    let failed = desk.wait_for(id, |session| session.state == "failed")?;
    assert_eq!(
        failed.error.as_deref(),
        Some("worktree setup ended with exit code 7")
    );
    let setup = failed.setup.clone().ok_or("missing setup")?;
    assert_eq!(
        (setup.state, setup.exit_code),
        (CommandState::Failed, Some(7))
    );
    assert!(!failed.has_started);
    assert!(!desk.agent_has_started());
    assert!(Path::new(&failed.worktree).is_dir());
    let listed = serde_json::to_string(&desk.runtime.supervisor.list())?;
    assert!(!listed.contains("setup-failed"), "{listed}");
    Ok(())
}

#[test]
fn chạy_ngay_thì_agent_song_song_với_setup_và_dừng_setup_không_dừng_agent() -> TestResult {
    let desk = Desk::new("sleep 60", None, "now")?;
    let started = desk.start("one")?;
    assert!(started.has_started);
    until(|| desk.agent_has_started())?;
    let setup = desk.session(started.id)?.setup.ok_or("missing setup")?;
    assert!(setup.is_running());
    desk.runtime.supervisor.stop_command(setup.terminal)?;
    let after = desk.session(started.id)?;
    assert_eq!(
        after.setup.map(|setup| setup.state),
        Some(CommandState::Stopped)
    );
    assert_eq!(after.state, "running");
    Ok(())
}

#[test]
fn dừng_khi_đang_chờ_setup_thì_agent_không_bao_giờ_chạy() -> TestResult {
    let desk = Desk::new("sleep 60", None, "wait")?;
    for (name, by_session) in [("one", true), ("two", false)] {
        let started = desk.start(name)?;
        let setup = started.setup.ok_or("missing setup")?.terminal;
        let supervisor = &desk.runtime.supervisor;
        if by_session {
            supervisor.stop(started.id)?;
        } else {
            supervisor.stop_command(setup)?;
        }
        let stopped = desk.wait_for(started.id, |session| session.state == "stopped")?;
        supervisor.stop(started.id)?;
        assert_eq!(desk.session(started.id)?.state, "stopped");
        assert_eq!(
            stopped.setup.map(|setup| setup.state),
            Some(CommandState::Stopped)
        );
        assert!(Path::new(&stopped.worktree).is_dir());
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(!desk.agent_has_started());
    assert!(!desk.runtime.supervisor.has_running());
    Ok(())
}

#[test]
fn lệnh_repo_chưa_duyệt_thì_từ_chối_trước_khi_tạo_worktree() -> TestResult {
    let desk = Desk::new("true", None, "wait")?;
    desk.settings.change(|values| {
        values.remove("worktree_setup");
        Ok(())
    })?;
    fs::write(desk.repo.join("flow.worktree.toml"), "setup = \"true\"\n")?;
    assert!(desk.start("one").is_err());
    assert!(!desk.worktree("one").exists());
    let shown = SetupCommands {
        setup: Some("true".to_owned()),
        archive: None,
    };
    approve(&desk.repo, &shown, &desk.settings)?;
    assert!(desk.start("one").is_ok());
    Ok(())
}

#[test]
fn setup_nhận_path_của_shell_đăng_nhập_và_nêu_tệp_chép_bị_thiếu() -> TestResult {
    let shell = |home: &Path| -> Result<SearchPath, Box<dyn Error>> {
        let shell = home.join("login-shell");
        script(
            &shell,
            "export PATH=/login/bin:/usr/bin:/bin\nshift\nexec /bin/sh -c \"$1\"",
        )?;
        Ok(SearchPath::of_login_shell(shell, PATIENT))
    };
    let desk = Desk::with(
        WorktreeSetup::new(
            Some("printf 'path=%s' \"$PATH\"".to_owned()),
            None,
            vec!["missing.env".to_owned()],
            vec![],
            "wait".to_owned(),
        ),
        shell,
    )?;
    let started = desk.start("one")?;
    let shown = desk.shown(started.setup.ok_or("missing setup")?.terminal)?;
    assert!(shown.contains("Missing copy files: missing.env"), "{shown}");
    assert!(shown.contains("path=/login/bin:/usr/bin:/bin"), "{shown}");
    Ok(())
}

#[test]
fn terminal_setup_hiện_đủ_đầu_ra_và_mở_lại_thì_dùng_bản_sao_có_đếm_phần_bỏ() -> TestResult {
    let desk = Desk::new(
        "head -c 100000 /dev/zero | tr '\\0' x; printf the-end; exit 3",
        None,
        "wait",
    )?;
    let started = desk.start("one")?;
    let terminal = started.setup.ok_or("missing setup")?.terminal;
    let first = desk.shown(terminal)?;
    assert!(first.matches('x').count() >= 100_000, "{}", first.len());
    assert!(first.contains("the-end"));
    assert!(first.contains(r#""kind":"exited","code":3"#));
    until(|| desk.pty.terminal(terminal).is_err())?;
    let again = desk.shown(terminal)?;
    assert!(again.contains("the-end"));
    assert!(
        again.contains(r#""kind":"discarded","bytes":34471"#),
        "{}",
        &again[..200]
    );
    assert!(again.contains(r#""kind":"exited","code":3"#));
    Ok(())
}

#[test]
fn archive_lỗi_hoặc_quá_hạn_thì_giữ_worktree_tới_khi_người_dùng_xác_nhận() -> TestResult {
    for (archive, reason) in [
        (
            "head -c 70000 /dev/zero | tr '\\0' x; exit 4",
            "exit code 4",
        ),
        ("sleep 60", "ran out of time"),
    ] {
        let mut desk = Desk::new("true", Some(archive), "wait")?;
        desk.runtime = desk.runtime.archiving_within(Duration::from_secs(1));
        let id = desk.ended_agent("one")?;
        let error = desk
            .runtime
            .remove_worktree(id, false, false)
            .unwrap_err()
            .to_string();
        assert!(error.starts_with("worktree archive failed"), "{error}");
        assert!(error.contains(reason), "{error}");
        if reason == "exit code 4" {
            assert!(
                error.contains("the first 4464 bytes were left out"),
                "{}",
                &error[..200]
            );
        }
        assert!(desk.worktree("one").is_dir());
        desk.runtime.remove_worktree(id, false, true)?;
        assert!(!desk.worktree("one").exists());
    }
    Ok(())
}

#[test]
fn xác_nhận_lỗi_khi_chưa_archive_không_được_bỏ_qua_lệnh() -> TestResult {
    let desk = Desk::new("true", Some("printf x >> ../attempts; exit 4"), "wait")?;
    let id = desk.ended_agent("one")?;
    let result = desk.runtime.remove_worktree(id, false, true);
    assert!(result.is_err());
    assert!(desk.worktree("one").is_dir());
    let marker = desk.home.path().join("worktrees/attempts");
    assert_eq!(fs::read_to_string(&marker)?, "x");
    desk.runtime.remove_worktree(id, false, true)?;
    assert_eq!(fs::read_to_string(marker)?, "x");
    assert!(!desk.worktree("one").exists());
    Ok(())
}

#[test]
fn archive_chạy_một_lần_trong_worktree_rồi_mới_xoá() -> TestResult {
    let desk = Desk::new("true", Some("printf x >> \"$PWD/../archived\""), "wait")?;
    let id = desk.ended_agent("one")?;
    fs::write(desk.worktree("one").join("draft"), "")?;
    let refused = desk.runtime.remove_worktree(id, false, false).unwrap_err();
    assert!(refused.to_string().contains("1 changed files"), "{refused}");
    let marker = desk.home.path().join("worktrees/archived");
    assert!(!marker.exists());
    desk.runtime.remove_worktree(id, true, false)?;
    assert_eq!(fs::read_to_string(marker)?, "x");
    assert!(!desk.worktree("one").exists());
    assert!(desk.runtime.supervisor.session(id).is_none());
    Ok(())
}

#[test]
fn dừng_archive_thì_hỏi_lại_và_không_xoá_khi_archive_đang_chạy() -> TestResult {
    let desk = Desk::new("true", Some("sleep 60"), "wait")?;
    let id = desk.ended_agent("one")?;
    std::thread::scope(|scope| -> TestResult {
        let removal = scope.spawn(|| {
            desk.runtime
                .remove_worktree(id, false, false)
                .map_err(|error| error.to_string())
        });
        let running = desk.wait_for(id, |session| session.archive.is_some())?;
        let second = desk.runtime.remove_worktree(id, false, true).unwrap_err();
        assert!(
            second.to_string().contains("archive is still running"),
            "{second}"
        );
        desk.runtime
            .supervisor
            .stop_command(running.archive.ok_or("missing archive")?.terminal)?;
        let error = removal
            .join()
            .map_err(|_| "the removal panicked")?
            .unwrap_err();
        assert!(error.contains("was stopped"), "{error}");
        Ok(())
    })?;
    assert!(desk.worktree("one").is_dir());
    Ok(())
}

struct Desk {
    home: TempDir,
    repo: PathBuf,
    settings: SettingsFile,
    runtime: AgentRuntime,
    terminals: Terminals,
    pty: Arc<Supervisor>,
}

impl Desk {
    fn new(setup: &str, archive: Option<&str>, startup: &str) -> Result<Self, Box<dyn Error>> {
        let config = WorktreeSetup::new(
            Some(setup.to_owned()),
            archive.map(str::to_owned),
            vec![],
            vec![],
            startup.to_owned(),
        );
        Self::with(config, |_| Ok(SearchPath::inherited()))
    }

    fn with(
        config: WorktreeSetup,
        path: impl FnOnce(&Path) -> Result<SearchPath, Box<dyn Error>>,
    ) -> Result<Self, Box<dyn Error>> {
        let home = TempDir::new()?;
        let repo = home.path().canonicalize()?.join("repo");
        fs::create_dir(&repo)?;
        git(&repo, &["init", "-q", "-b", "main"])?;
        git(
            &repo,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "base",
            ],
        )?;
        let worktrees = home.path().join("worktrees");
        fs::create_dir(&worktrees)?;
        let settings = SettingsFile::new(home.path().join("settings.json"));
        let agent = home.path().join("codex");
        script(
            &agent,
            &format!(
                "printf started > '{}'\nexec sleep 60",
                home.path().join("state/agent-started").display()
            ),
        )?;
        let registry = AgentRegistry::over(settings.clone(), path(home.path())?);
        registry.set_worktree_directory(&worktrees)?;
        registry.save_launch(
            &AgentChange::Agent {
                name: "codex".to_owned(),
                program: agent.to_string_lossy().into_owned(),
                model: None,
                speed: None,
                effort: None,
                permission: None,
                arguments: Vec::new(),
                environment: vec![EnvironmentChange {
                    name: "CODEX_HOME".to_owned(),
                    value: Some(home.path().join("state").to_string_lossy().into_owned()),
                }],
            },
            |_| true,
        )?;
        registry.set_agent_enabled("codex", true)?;
        save_personal(&repo, config, &settings)?;
        let terminals = Terminals::new(None, None);
        let pty = terminals.supervisor();
        let runtime = AgentRuntime::with_pty(registry, Arc::clone(&pty));
        Ok(Self {
            home,
            repo,
            settings,
            runtime,
            terminals,
            pty,
        })
    }

    fn start(&self, name: &str) -> Result<AgentSessionInfo, Box<dyn Error>> {
        let place = AgentPlace::NewWorktree {
            name: name.to_owned(),
            base: "main".to_owned(),
        };
        Ok(self.runtime.create_and_start(&AgentRequest {
            agent: "codex",
            from: &self.repo,
            place: &place,
            run_setup: true,
        })?)
    }

    fn ended_agent(&self, name: &str) -> Result<u64, Box<dyn Error>> {
        let id = self.start(name)?.id;
        self.wait_for(id, |session| session.has_started)?;
        self.runtime.supervisor.stop(id)?;
        Ok(id)
    }

    fn session(&self, id: u64) -> Result<AgentSessionInfo, Box<dyn Error>> {
        Ok(self
            .runtime
            .supervisor
            .session(id)
            .ok_or("missing session")?)
    }

    fn wait_for(
        &self,
        id: u64,
        is_ready: impl Fn(&AgentSessionInfo) -> bool,
    ) -> Result<AgentSessionInfo, Box<dyn Error>> {
        until(|| self.session(id).is_ok_and(|session| is_ready(&session)))?;
        self.session(id)
    }

    fn worktree(&self, name: &str) -> PathBuf {
        self.home.path().join("worktrees").join(name)
    }

    fn agent_has_started(&self) -> bool {
        self.home.path().join("state/agent-started").exists()
    }

    fn shown(&self, terminal: u64) -> Result<String, Box<dyn Error>> {
        let command = self
            .runtime
            .supervisor
            .command(terminal)
            .ok_or("missing command")?;
        let shown = Arc::new(Mutex::new(String::new()));
        let page = Arc::clone(&shown);
        let output = Channel::new(move |body| {
            let text = match body {
                InvokeResponseBody::Json(text) => text,
                InvokeResponseBody::Raw(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            };
            lock(&page).push_str(&text);
            Ok(())
        });
        self.terminals.attach(command.terminal(), output)?;
        until(|| lock(&shown).contains(r#""kind":"exited""#))?;
        let shown = lock(&shown).clone();
        Ok(shown)
    }
}

fn lock(shown: &Mutex<String>) -> MutexGuard<'_, String> {
    shown.lock().unwrap_or_else(PoisonError::into_inner)
}

fn until(mut is_done: impl FnMut() -> bool) -> TestResult {
    let started = Instant::now();
    while !is_done() {
        if started.elapsed() > PATIENT {
            return Err("timed out".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

fn script(path: &Path, body: &str) -> TestResult {
    fs::write(path, format!("#!/bin/sh\n{body}\n"))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

fn git(folder: &Path, arguments: &[&str]) -> TestResult {
    let status = Command::new("git")
        .args(arguments)
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .status()?;
    assert!(status.success());
    Ok(())
}

#[test]
fn đang_có_lệnh_ghi_trong_cây_thì_chưa_gỡ_cây() -> TestResult {
    let desk = Desk::new("true", None, "wait")?;
    let id = desk.ended_agent("one")?;
    let scope = Scope::worktree(&desk.worktree("one"));
    let commit = desk.runtime.turns.take("commit changes", vec![scope])?;
    let refused = desk.runtime.remove_worktree(id, true, false).unwrap_err();
    assert!(refused.to_string().contains("commit changes"), "{refused}");
    assert!(desk.worktree("one").is_dir());
    drop(commit);
    desk.runtime.remove_worktree(id, true, false)?;
    assert!(!desk.worktree("one").exists());
    Ok(())
}
