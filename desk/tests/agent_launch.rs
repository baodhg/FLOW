use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flow_desk::agent_launch::{AgentChange, EnvironmentChange, Permission};
use flow_desk::agents::{AgentPlace, AgentRegistry, AgentRequest, AgentRuntime};
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use flow_desk::worktree_setup::{WorktreeSetup, save_personal};
use flow_terminal::Supervisor;
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

const PATIENT: Duration = Duration::from_secs(10);

fn program(path: &Path, script: &str) -> Result<PathBuf, Box<dyn Error>> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, format!("#!/bin/sh\n{script}\n"))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(path.to_path_buf())
}

fn login_shell(home: &Path, profile: &str) -> Result<PathBuf, Box<dyn Error>> {
    program(
        &home.join("login-shell"),
        &format!(
            "[ \"$1 $FLOW_SHELL_PATH_PROBE\" = '-ilc 1' ] || exit 9\nshift\n{profile}\nexec /bin/sh -c \"$1\""
        ),
    )
}

fn registry(home: &Path, path: SearchPath) -> AgentRegistry {
    AgentRegistry::over(SettingsFile::new(home.join("settings.json")), path)
}

fn is_alive(pid: &str) -> Result<bool, Box<dyn Error>> {
    Ok(Command::new("/bin/kill")
        .args(["-0", pid.trim()])
        .output()?
        .status
        .success())
}

#[test]
fn agent_được_tìm_và_chạy_bằng_path_của_shell_đăng_nhập() -> TestResult {
    let home = TempDir::new()?;
    let bin = home.path().join("only here/bin");
    let seen = home.path().join("seen");
    program(
        &bin.join("claude"),
        &format!("printf '%s' \"$PATH\" > '{}'", seen.display()),
    )?;
    let expected = format!("{}:/usr/bin:/bin", bin.display());
    let shell = login_shell(
        home.path(),
        &format!("echo 'Last login: today'\nexport PATH='{expected}'"),
    )?;
    let path = SearchPath::of_login_shell(shell, PATIENT);
    assert!(path.problem().is_none(), "{:?}", path.problem());
    assert_eq!(path.find("claude"), Some(bin.join("claude")));

    let repo = repository(home.path())?;
    let registry = registry(home.path(), path);
    registry.set_agent_enabled("claude", true)?;
    run(registry, "claude", &repo)?;
    assert_eq!(fs::read_to_string(&seen)?, expected);
    Ok(())
}

fn repository(home: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let repo = home.join("repo");
    fs::create_dir(&repo)?;
    for arguments in [
        vec!["init", "-q", "-b", "main"],
        vec![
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
    ] {
        let status = Command::new("git")
            .args(arguments)
            .current_dir(&repo)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .status()?;
        assert!(status.success());
    }
    Ok(repo)
}

fn run(registry: AgentRegistry, agent: &str, repo: &Path) -> TestResult {
    let runtime = AgentRuntime::with_pty(registry, Arc::new(Supervisor::new(1024)));
    let id = runtime
        .create_and_start(&AgentRequest {
            agent,
            from: repo,
            place: &AgentPlace::Here,
            run_setup: false,
        })?
        .id;
    let started = Instant::now();
    while started.elapsed() < PATIENT
        && runtime
            .supervisor
            .session(id)
            .is_some_and(|session| session.exit_code.is_none())
    {
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[test]
fn agent_chạy_đúng_tham_số_và_biến_môi_trường_đã_xác_nhận() -> TestResult {
    let home = TempDir::new()?;
    let seen = home.path().join("seen");
    let codex = program(
        &home.path().join("tools/codex"),
        &format!(
            "printf '%s|' \"$@\" \"$EXTRA\" \"$FLOW_TERMINAL_SESSION\" > '{}'",
            seen.display()
        ),
    )?;
    let registry = registry(home.path(), SearchPath::inherited());
    let change = |name: &str| EnvironmentChange {
        name: name.to_owned(),
        value: Some("mine".to_owned()),
    };
    registry.save_launch(
        &AgentChange::Agent {
            name: "codex".to_owned(),
            program: codex.to_string_lossy().into_owned(),
            model: Some("gpt-6-sol".to_owned()),
            effort: Some("low".to_owned()),
            permission: Some(Permission::Auto),
            arguments: vec!["a b".to_owned(), "$HOME;x".to_owned()],
            environment: vec![change("EXTRA"), change("FLOW_TERMINAL_SESSION")],
        },
        |_| true,
    )?;
    registry.set_agent_enabled("codex", true)?;
    run(registry, "codex", &repository(home.path())?)?;
    let seen = fs::read_to_string(&seen)?;
    let session = seen
        .strip_prefix(
            "--approve-for-me|-m|gpt-6-sol|-c|model_reasoning_effort=low|a b|$HOME;x|mine|",
        )
        .ok_or_else(|| seen.clone())?;
    assert_ne!(session, "mine|");
    Ok(())
}

#[test]
fn setup_lỗi_không_khởi_chạy_agent_trong_worktree_mới() -> TestResult {
    let home = TempDir::new()?;
    let repo = repository(home.path())?;
    let worktrees = home.path().join("worktrees");
    fs::create_dir(&worktrees)?;
    let settings = SettingsFile::new(home.path().join("settings.json"));
    let agent_path = program(
        &home.path().join("tools/agent"),
        &format!(
            "printf started > '{}'",
            home.path().join("agent-started").display()
        ),
    )?;
    let registry = AgentRegistry::over(settings.clone(), SearchPath::inherited());
    registry.set_worktree_directory(&worktrees)?;
    registry.save_launch(
        &AgentChange::Agent {
            name: "codex".to_owned(),
            program: agent_path.to_string_lossy().into_owned(),
            model: None,
            effort: None,
            permission: None,
            arguments: Vec::new(),
            environment: Vec::new(),
        },
        |_| true,
    )?;
    registry.set_agent_enabled("codex", true)?;
    save_personal(
        &repo,
        WorktreeSetup::new(
            Some("printf setup-failed; exit 7".to_owned()),
            None,
            Vec::new(),
            Vec::new(),
            "wait".to_owned(),
        ),
        &settings,
    )?;
    let runtime = AgentRuntime::with_pty(registry, Arc::new(Supervisor::new(1024)));
    let error = runtime
        .create_and_start(&AgentRequest {
            agent: "codex",
            from: &repo,
            place: &AgentPlace::NewWorktree {
                name: "setup-fails".to_owned(),
                base: "main".to_owned(),
            },
            run_setup: true,
        })
        .expect_err("failed setup must block agent startup");
    assert!(error.to_string().contains("exit code 7"), "{error}");
    assert!(!home.path().join("agent-started").exists());
    Ok(())
}

#[test]
fn shell_đăng_nhập_quá_hạn_thì_dùng_path_hiện_có_báo_lý_do_và_không_để_tiến_trình_sót() -> TestResult
{
    let home = TempDir::new()?;
    let marker = home.path().join("pid");
    let shell = login_shell(
        home.path(),
        &format!(
            "sleep 60 &\necho $! > '{}'\nwait\nexport PATH=/late",
            marker.display()
        ),
    )?;
    let started = Instant::now();
    let path = SearchPath::of_login_shell(shell, Duration::from_millis(700));
    let problem = path.problem().ok_or("the problem is missing")?;
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert!(problem.message.contains("700ms"), "{}", problem.message);
    assert!(path.login().is_none());
    assert!(path.find("sh").is_some());
    let child = fs::read_to_string(&marker)?;
    while is_alive(&child)? {
        assert!(started.elapsed() < PATIENT, "the login shell was left over");
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

#[test]
fn shell_đăng_nhập_hỏng_hoặc_không_có_path_thì_báo_lý_do() -> TestResult {
    let home = TempDir::new()?;
    let silent = program(&home.path().join("silent"), "exit 3")?;
    let empty = login_shell(home.path(), "export PATH=")?;
    for shell in [
        silent,
        empty,
        home.path().join("missing"),
        PathBuf::from("zsh"),
    ] {
        let started = Instant::now();
        let path = SearchPath::of_login_shell(shell.clone(), PATIENT);
        assert!(path.problem().is_some(), "{}", shell.display());
        assert!(path.login().is_none(), "{}", shell.display());
        assert!(path.find("sh").is_some(), "{}", shell.display());
        assert!(started.elapsed() < PATIENT, "{}", shell.display());
    }
    Ok(())
}

#[test]
fn zsh_thật_đọc_cả_zshrc_và_bỏ_qua_chữ_tệp_rc_in_ra() -> TestResult {
    let zsh = PathBuf::from("/bin/zsh");
    if !zsh.is_file() {
        return Ok(());
    }
    let home = TempDir::new()?;
    fs::write(
        home.path().join(".zshrc"),
        "echo 'Welcome back'\n[ -n \"$FLOW_SHELL_PATH_PROBE\" ] || exit 7\nexport PATH=/from/zshrc:/usr/bin\n",
    )?;
    let shell = program(
        &home.path().join("zsh-with-home"),
        &format!(
            "export ZDOTDIR='{}'\nexec /bin/zsh \"$@\"",
            home.path().display()
        ),
    )?;
    let path = SearchPath::of_login_shell(shell, PATIENT);
    assert_eq!(path.login(), Some("/from/zshrc:/usr/bin"));
    Ok(())
}

#[test]
fn agent_mặc_định_không_tìm_thấy_vẫn_được_nêu_tên() -> TestResult {
    let home = TempDir::new()?;
    let bin = home.path().join("bin");
    program(&bin.join("codex"), "exit 0")?;
    let shell = login_shell(home.path(), &format!("export PATH='{}'", bin.display()))?;
    let registry = registry(home.path(), SearchPath::of_login_shell(shell, PATIENT));
    let listed: Vec<_> = registry
        .list()?
        .agents
        .into_iter()
        .map(|agent| (agent.name, agent.program_found, agent.enabled))
        .collect();
    assert_eq!(
        listed,
        [
            ("claude".to_owned(), false, false),
            ("codex".to_owned(), true, false)
        ]
    );
    let refusal = registry.set_agent_enabled("claude", true).err();
    assert!(refusal.is_some_and(|error| error.to_string().contains("not found in PATH")));
    assert!(!home.path().join("settings.json").exists());
    Ok(())
}

#[test]
fn mở_desk_không_chờ_shell_đăng_nhập_và_shell_chỉ_chạy_một_lần() -> TestResult {
    let home = TempDir::new()?;
    let runs = home.path().join("runs");
    let shell = login_shell(
        home.path(),
        &format!(
            "echo run >> '{}'\nsleep 1\nexport PATH=/usr/bin:/bin",
            runs.display()
        ),
    )?;
    let started = Instant::now();
    let path = SearchPath::of_login_shell(shell, PATIENT);
    assert!(started.elapsed() < Duration::from_millis(500));
    for _ in 0..3 {
        assert_eq!(path.clone().login(), Some("/usr/bin:/bin"));
    }
    assert_eq!(fs::read_to_string(runs)?, "run\n");
    Ok(())
}

#[test]
fn mục_tương_đối_trong_path_không_chọn_được_agent_từ_thư_mục_đang_đứng() -> TestResult {
    let home = TempDir::new()?;
    let shell = login_shell(home.path(), "export PATH=.:src:/usr/bin")?;
    let path = SearchPath::of_login_shell(shell, PATIENT);
    assert_eq!(path.login(), Some(".:src:/usr/bin"));
    assert_eq!(path.find("lib.rs"), None);
    Ok(())
}

#[test]
fn path_hiện_có_được_giữ_khi_không_hỏi_shell() {
    let path = SearchPath::inherited();
    assert!(path.login().is_none());
    assert!(path.problem().is_none());
    assert_eq!(
        path.find("sh").map(PathBuf::into_os_string),
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|folder| folder.join("sh"))
            .find(|file| file.is_file())
            .map(OsString::from)
    );
}
