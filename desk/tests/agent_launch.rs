use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flow_desk::agent_launch::{AgentChange, EnvironmentChange, Permission, Review};
use flow_desk::agent_runtime::{AgentPlace, AgentRequest, AgentRuntime};
use flow_desk::agents::AgentRegistry;
use flow_desk::language::Language;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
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

fn child_pid(marker: &Path, deadline: Instant) -> Result<String, Box<dyn Error>> {
    loop {
        match fs::read_to_string(marker) {
            Ok(value) if value.ends_with('\n') => {
                let pid = value.trim_end_matches('\n').parse::<i32>()?;
                if pid <= 0 || value != format!("{pid}\n") {
                    return Err("invalid login shell child PID".into());
                }
                return Ok(pid.to_string());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        if Instant::now() >= deadline {
            return Err(
                "login shell did not publish a complete child PID before cleanup deadline".into(),
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn không_coi_pid_thiếu_hoặc_ghi_dở_là_đã_dọn_xong() -> TestResult {
    let home = TempDir::new()?;
    let marker = home.path().join("pid");
    assert!(child_pid(&marker, Instant::now()).is_err());
    for invalid in ["", "12", "0\n", "-1\n", "bad\n", "12\n13\n"] {
        fs::write(&marker, invalid)?;
        assert!(child_pid(&marker, Instant::now()).is_err(), "{invalid:?}");
    }
    fs::write(&marker, "123\n")?;
    assert_eq!(child_pid(&marker, Instant::now())?, "123");
    Ok(())
}

#[test]
fn chờ_shell_ghi_xong_pid_trước_khi_kiểm_tra_tiến_trình() -> TestResult {
    let home = TempDir::new()?;
    let marker = home.path().join("pid");
    fs::write(&marker, "12")?;
    std::thread::scope(|scope| -> TestResult {
        let writer = scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(30));
            fs::write(&marker, "123\n")
        });
        let pid = child_pid(&marker, Instant::now() + PATIENT)?;
        writer.join().unwrap()?;
        assert_eq!(pid, "123");
        Ok(())
    })
}

fn is_alive(pid: &str) -> Result<bool, Box<dyn Error>> {
    Ok(Command::new("/bin/kill")
        .args(["-0", pid])
        .output()?
        .status
        .success())
}

#[test]
fn agent_được_tìm_và_chạy_bằng_path_của_shell_đăng_nhập() -> TestResult {
    let home = TempDir::new()?;
    let bin = home.path().join("only here/bin");
    program(&bin.join("claude"), "printf '%s' \"$PATH\" > seen")?;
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
    registry.save_launch(
        &AgentChange::Agent {
            name: "claude".to_owned(),
            program: "claude".to_owned(),
            model: None,
            speed: None,
            effort: None,
            permission: None,
            arguments: Vec::new(),
            environment: vec![state_in(home.path(), "CLAUDE_CONFIG_DIR")],
        },
        |_| true,
    )?;
    registry.set_agent_enabled("claude", true)?;
    run(registry, "claude", &repo)?;
    assert_eq!(fs::read_to_string(repo.join("seen"))?, expected);
    Ok(())
}

fn state_in(home: &Path, name: &str) -> EnvironmentChange {
    EnvironmentChange {
        name: name.to_owned(),
        value: Some(home.join("state").to_string_lossy().into_owned()),
    }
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
    let codex = program(
        &home.path().join("tools/codex"),
        "printf '%s|' \"$@\" \"$EXTRA\" \"$FLOW_TERMINAL_SESSION\" > seen",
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
            speed: None,
            effort: Some("low".to_owned()),
            permission: Some(Permission::Auto),
            arguments: vec!["a b".to_owned(), "$HOME;x".to_owned()],
            environment: vec![
                change("EXTRA"),
                change("FLOW_TERMINAL_SESSION"),
                state_in(home.path(), "CODEX_HOME"),
            ],
        },
        |_| true,
    )?;
    registry.set_agent_enabled("codex", true)?;
    let repo = repository(home.path())?;
    run(registry, "codex", &repo)?;
    let seen = fs::read_to_string(repo.join("seen"))?;
    let session = seen
        .strip_prefix(
            "--sandbox|danger-full-access|-c|approval_policy=on-request|-c|approvals_reviewer=auto_review|-m|gpt-6-sol|-c|model_reasoning_effort=low|a b|$HOME;x|mine|",
        )
        .ok_or_else(|| seen.clone())?;
    assert_ne!(session, "mine|");
    Ok(())
}

#[test]
fn shell_đăng_nhập_quá_hạn_thì_dùng_path_hiện_có_báo_lý_do_và_không_để_tiến_trình_sót() -> TestResult
{
    for limit in [700, 1400, 2800, 5600].map(Duration::from_millis) {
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
        let path = SearchPath::of_login_shell(shell, limit);
        let problem = path.problem().ok_or("the problem is missing")?;
        let spent = started.elapsed();
        assert!(spent < limit + Duration::from_millis(1300), "{spent:?}");
        let shown = format!("{limit:?}");
        assert!(problem.message.contains(&shown), "{}", problem.message);
        assert!(path.login().is_none());
        assert!(path.find("sh").is_some());
        if fs::read_to_string(&marker).unwrap_or_default().is_empty() {
            continue;
        }
        let child = child_pid(&marker, started + PATIENT)?;
        while is_alive(&child)? {
            assert!(started.elapsed() < PATIENT, "the login shell was left over");
            std::thread::sleep(Duration::from_millis(50));
        }
        return Ok(());
    }
    Err("the login shell never started within any limit".into())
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
            ("codex".to_owned(), true, false),
            ("opencode".to_owned(), false, false),
            ("agy".to_owned(), false, false)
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

#[test]
fn codex_giả_ở_mức_hỏi_chỉ_được_đọc_và_ở_mức_khác_dùng_sandbox_của_desk() -> TestResult {
    for (permission, expected) in [
        (
            Permission::Ask,
            "--sandbox|read-only|-c|approval_policy=on-request|-c|approvals_reviewer=user|",
        ),
        (
            Permission::Auto,
            "--sandbox|danger-full-access|-c|approval_policy=on-request|-c|approvals_reviewer=auto_review|",
        ),
        (
            Permission::FullAccess,
            "--sandbox|danger-full-access|--dangerously-bypass-approvals-and-sandbox|",
        ),
    ] {
        let home = TempDir::new()?;
        let codex = program(
            &home.path().join("tools/codex"),
            "printf '%s|' \"$@\" > seen",
        )?;
        let registry = registry(home.path(), SearchPath::inherited());
        registry.save_launch(
            &AgentChange::Agent {
                name: "codex".to_owned(),
                program: codex.to_string_lossy().into_owned(),
                model: None,
                speed: None,
                effort: None,
                permission: Some(permission),
                arguments: vec!["-s".to_owned(), "workspace-write".to_owned()],
                environment: vec![state_in(home.path(), "CODEX_HOME")],
            },
            |review| {
                review.text(Language::Vietnamese).contains("Toàn quyền")
                    == (permission == Permission::FullAccess)
            },
        )?;
        registry.set_agent_enabled("codex", true)?;
        let repo = repository(home.path())?;
        run(registry, "codex", &repo)?;
        assert_eq!(fs::read_to_string(repo.join("seen"))?, expected);
    }
    Ok(())
}
