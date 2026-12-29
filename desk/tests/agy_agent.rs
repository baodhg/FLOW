#![cfg(target_os = "macos")]

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flow_desk::agent_launch::AgentDefinition;
use flow_desk::agent_launch::{Launch, Permission, choices_of};
use flow_desk::agents::AgentSupervisor;
use flow_desk::model_catalog::{parse_agy_models, run_agy};
use flow_terminal::Supervisor;
use serde_json::{Value, json};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

fn agent(arguments: &[&str]) -> AgentDefinition {
    AgentDefinition {
        arguments: arguments.iter().map(|word| (*word).to_owned()).collect(),
        ..AgentDefinition::new("work", Path::new("/opt/bin/agy"), "Google")
    }
}

fn program(folder: &Path, body: &str) -> Result<PathBuf, Box<dyn Error>> {
    let path = folder.join("agy");
    fs::write(&path, format!("#!/bin/sh\n{body}\n"))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
    Ok(path)
}

#[test]
fn mỗi_mức_quyền_tắt_sandbox_riêng_và_không_dùng_tiến_trình_chung() -> TestResult {
    for (permission, mode, added) in [
        (Permission::Ask, "", vec![]),
        (Permission::Auto, "accept-edits", vec![]),
        (
            Permission::FullAccess,
            "",
            vec!["--dangerously-skip-permissions"],
        ),
    ] {
        let launch = Launch::of(&agent(&[]), permission);
        assert_eq!(launch.arguments[..2], ["--no-server", "--settings"]);
        assert_eq!(
            serde_json::from_str::<Value>(&launch.arguments[2])?,
            json!({ "agentMode": mode, "toolPermission": "request-review", "enableTerminalSandbox": false })
        );
        assert_eq!(launch.arguments[3..], added);
        assert_eq!(launch.is_unrestricted, permission == Permission::FullAccess);
    }
    Ok(())
}

#[test]
fn cờ_mở_tiến_trình_chung_hoặc_sandbox_lồng_bị_bỏ_và_nêu_tên() {
    for (typed, dropped) in [
        (&["--server"][..], &["--server"][..]),
        (&["-server"], &["--server"]),
        (&["--no-server=false"], &["--no-server=false"]),
        (&["--sandbox"], &["--sandbox"]),
        (&["-sandbox=true"], &["--sandbox=true"]),
        (&["--mode", "auto"], &["--mode auto"]),
        (&["-mode=auto"], &["--mode=auto"]),
    ] {
        let launch = Launch::of(&agent(typed), Permission::Ask);
        assert_eq!(launch.dropped_arguments, dropped, "{typed:?}");
        assert_eq!(launch.arguments.len(), 3, "{typed:?}");
        assert!(launch.set_by_arguments.is_empty(), "{typed:?}");
    }
    let kept = ["--mode", "plan", "-i", "--", "--server"];
    let launch = Launch::of(&agent(&kept), Permission::Ask);
    assert_eq!(launch.arguments[3..], kept);
    assert!(launch.dropped_arguments.is_empty());
}

#[test]
fn toàn_quyền_do_người_dùng_gõ_vẫn_bị_cảnh_báo_kể_cả_một_gạch() {
    for typed in [
        &["--dangerously-skip-permissions"][..],
        &["-dangerously-skip-permissions"],
        &["--settings", r#"{"toolPermission":"always-proceed"}"#],
        &[r#"-settings={"toolPermission":"always-proceed"}"#],
    ] {
        let launch = Launch::of(&agent(typed), Permission::Ask);
        assert!(launch.is_unrestricted, "{typed:?}");
    }
    assert!(!Launch::of(&agent(&["--mode=plan"]), Permission::Ask).is_unrestricted);
}

#[test]
fn model_nằm_sau_cờ_của_desk_và_tiếp_tục_phiên_bằng_mã() -> TestResult {
    let mut chosen = agent(&[]);
    chosen.model = Some("gemini-helium-low".to_owned());
    let launch = Launch::resuming(&chosen, Permission::Ask, "c-1")?;
    assert_eq!(
        launch.arguments[..3],
        ["--conversation", "c-1", "--no-server"]
    );
    assert_eq!(launch.arguments[5..], ["--model", "gemini-helium-low"]);
    chosen.arguments = vec!["-model=gemini-helium-high".to_owned()];
    let launch = Launch::of(&chosen, Permission::Ask);
    assert_eq!(
        launch.selection.model.as_deref(),
        Some("gemini-helium-high")
    );
    assert_eq!(launch.arguments[3..], ["--model=gemini-helium-high"]);
    let choices = choices_of(&chosen).ok_or("no choices")?;
    assert!(!choices.models.is_empty() && choices.efforts.is_empty());
    Ok(())
}

#[test]
fn danh_sách_model_chỉ_nhận_dòng_có_mã_hợp_lệ() -> TestResult {
    let listed = "Fetching available models...\ngemini-a-high\tGemini A (High)\n--bad\tBad\nx y\tBad\ngemini-b\tGemini B\n";
    assert_eq!(parse_agy_models(listed), ["gemini-a-high", "gemini-b"]);
    let home = TempDir::new()?;
    let works = program(
        home.path(),
        "[ \"$*\" = '--no-server models' ] || exit 9\necho Fetching >&2\nprintf 'gemini-a\\tGemini A\\n'",
    )?;
    assert_eq!(run_agy(&works)?, ["gemini-a"]);
    let refuses = program(home.path(), "echo 'You are not signed in' >&2\nexit 1")?;
    let error = run_agy(&refuses).unwrap_err();
    assert!(error.contains("agy models"), "{error}");
    Ok(())
}

#[test]
fn chỉ_ghi_được_trạng_thái_còn_cài_đặt_và_phần_chạy_được_thì_không() -> TestResult {
    let root = TempDir::new()?;
    let home = root.path().canonicalize()?;
    let state = home.join(".gemini/antigravity-cli");
    let worktree = home.join("tree");
    let locked = [
        "settings.json",
        "updater/run",
        "builtin/run",
        "bin/run",
        "plugin_cli_shims/run",
    ];
    for file in locked {
        let file = state.join(file);
        fs::create_dir_all(file.parent().ok_or("no parent")?)?;
        fs::write(file, "mine")?;
    }
    for folder in [
        &worktree,
        &home.join("desk"),
        &home.join("tools"),
        &home.join(".gemini/config"),
    ] {
        fs::create_dir_all(folder)?;
    }
    let mut script = String::from(
        "echo ok > \"$HOME/.gemini/antigravity-cli/session\"\necho x > \"$HOME/.gemini/GEMINI.md\"\necho x > \"$HOME/.gemini/config/mcp_config.json\"\n",
    );
    for file in locked {
        script.push_str(&format!(
            "echo x > \"$HOME/.gemini/antigravity-cli/{file}\"\n"
        ));
    }
    let mut agent = AgentDefinition::new("work", &program(&home.join("tools"), &script)?, "Google");
    agent.enabled = true;
    agent
        .environment
        .insert("HOME".to_owned(), home.to_string_lossy().into_owned());
    let supervisor = AgentSupervisor::with_hook_state(
        Arc::new(Supervisor::new(16 * 1024)),
        home.join("desk/agent-hooks.jsonl"),
    );
    supervisor.start(&agent, "main".to_owned(), &worktree)?;
    let session = state.join("session");
    let started = Instant::now();
    while supervisor.has_running() {
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(fs::read_to_string(session)?, "ok\n");
    for file in locked {
        assert_eq!(fs::read_to_string(state.join(file))?, "mine", "{file}");
    }
    for file in ["GEMINI.md", "config/mcp_config.json"] {
        assert!(!home.join(".gemini").join(file).exists(), "{file}");
    }
    Ok(())
}
