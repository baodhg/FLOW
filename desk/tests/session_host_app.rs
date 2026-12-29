#![cfg(target_os = "macos")]

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use flow_desk::session_host::{remove_old_apps_of, started_by};
use flow_terminal::{Supervisor, TerminalConfig};
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn Error>>;

struct Installed {
    home: TempDir,
}

impl Installed {
    fn new(program: &[u8]) -> Result<Self, Box<dyn Error>> {
        use std::os::unix::fs::PermissionsExt;
        let installed = Self { home: tempdir()? };
        let desk = installed.desk();
        fs::create_dir_all(desk.parent().ok_or("no folder")?)?;
        fs::write(&desk, program)?;
        fs::set_permissions(&desk, fs::Permissions::from_mode(0o755))?;
        Ok(installed)
    }

    fn desk(&self) -> PathBuf {
        self.home
            .path()
            .join("FLOW & co.app/Contents/MacOS/flow-desk")
    }

    fn data(&self) -> PathBuf {
        self.home.path().join("data")
    }

    fn supervisor(&self) -> Supervisor {
        started_by(&self.desk(), &self.data())
    }

    fn left_in_hosts(&self) -> usize {
        fs::read_dir(self.data().join("hosts")).map_or(0, Iterator::count)
    }
}

fn process(pid: u32, column: &str) -> Result<String, Box<dyn Error>> {
    let found = Command::new("/bin/ps")
        .args(["-o", &format!("{column}="), "-p", &pid.to_string()])
        .output()?;
    Ok(String::from_utf8(found.stdout)?.trim().to_owned())
}

fn jobs() -> Result<String, Box<dyn Error>> {
    let found = Command::new("/bin/launchctl").arg("list").output()?;
    Ok(String::from_utf8(found.stdout)?)
}

#[track_caller]
fn wait_until(what: &str, is_done: impl Fn() -> bool) {
    let started = Instant::now();
    while !is_done() {
        assert!(started.elapsed() < Duration::from_secs(10), "{what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn is_running(pid: u32) -> bool {
    process(pid, "stat").is_ok_and(|state| !state.is_empty() && !state.starts_with('Z'))
}

fn shell(supervisor: &Supervisor, folder: &Path) -> Result<u32, Box<dyn Error>> {
    let config = TerminalConfig::new(folder).shell("/bin/sh");
    Ok(supervisor.open(config)?.process_id()?)
}

fn host_name(app: &Installed) -> Result<String, Box<dyn Error>> {
    let names = fs::read_dir(app.data().join("hosts"))?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<Vec<_>, std::io::Error>>()?;
    let socket = names.iter().find(|path| path.extension().is_none());
    let name = socket
        .and_then(|path| path.file_name())
        .ok_or("no socket")?;
    Ok(name.to_string_lossy().into_owned())
}

#[test]
fn bản_cài_mở_tiến_trình_giữ_phiên_từ_app_riêng_qua_launchd_rồi_dọn_sạch() -> TestResult {
    let app = Installed::new(&fs::read(env!("CARGO_BIN_EXE_flow-desk"))?)?;
    let supervisor = app.supervisor();
    let shell = shell(&supervisor, app.home.path())?;
    let host = supervisor.host_process().ok_or("no host")?;
    assert_eq!(process(host, "ppid")?, "1");
    assert_eq!(process(shell, "ppid")?, host.to_string());
    let command = process(host, "command")?;
    assert!(
        command.contains("/FLOW Agents.app/Contents/MacOS/"),
        "{command}"
    );
    assert!(!command.contains("FLOW & co.app"), "{command}");
    let name = host_name(&app)?;
    assert!(jobs()?.contains(&name));
    let hosts = app.data().join("hosts");
    assert!(!hosts.join(&name).with_extension("plist").exists());

    let second = app.supervisor();
    self::shell(&second, app.home.path())?;
    assert_ne!(second.host_process(), Some(host));
    let copies = fs::read_dir(app.data().join("agents"))?.count();
    assert_eq!(copies, 1);
    drop(second);

    drop(supervisor);
    wait_until("the host is still running", || !is_running(host));
    assert!(!is_running(shell));
    wait_until("the job is still loaded", || {
        jobs().is_ok_and(|jobs| !jobs.contains(&name))
    });
    wait_until("the hosts folder is not empty", || app.left_in_hosts() == 0);
    Ok(())
}

#[test]
fn mở_desk_thì_bỏ_bản_sao_app_cũ_nhưng_giữ_bản_đang_chạy_và_thư_mục_lạ() -> TestResult {
    let program = fs::read(env!("CARGO_BIN_EXE_flow-desk"))?;
    let app = Installed::new(&program)?;
    let supervisor = app.supervisor();
    shell(&supervisor, app.home.path())?;
    let copies = app.data().join("agents");
    let running = fs::read_dir(&copies)?.next().ok_or("no copy")??.path();
    let (old, unknown, draft) = (
        copies.join("0123456789abcdef"),
        copies.join("notes"),
        copies.join(".0123456789abcdef-1"),
    );
    for folder in [&old, &unknown, &draft] {
        fs::create_dir(folder)?;
    }
    fs::write(app.desk(), [program.as_slice(), b"newer"].concat())?;
    remove_old_apps_of(&app.desk(), &app.data())?;
    assert!(!old.exists());
    assert!(running.exists() && unknown.exists() && draft.exists());
    Ok(())
}

#[test]
fn tiến_trình_giữ_phiên_của_launchd_bị_sigkill_thì_trình_canh_vẫn_dọn_terminal() -> TestResult {
    let app = Installed::new(&fs::read(env!("CARGO_BIN_EXE_flow-desk"))?)?;
    let supervisor = app.supervisor();
    let shell = shell(&supervisor, app.home.path())?;
    let host = supervisor.host_process().ok_or("no host")?;
    let name = host_name(&app)?;
    Command::new("/bin/kill")
        .args(["-9", &host.to_string()])
        .status()?;
    wait_until("the shell is still running", || !is_running(shell));
    let jobs = jobs()?;
    let label = jobs
        .lines()
        .find(|line| line.contains(&name))
        .ok_or("no job")?;
    let label = label.split_whitespace().last().ok_or("no label")?;
    let domain = format!("gui/{}/{label}", nix::unistd::getuid());
    Command::new("/bin/launchctl")
        .args(["bootout", &domain])
        .status()?;
    Ok(())
}

#[test]
fn app_giữ_phiên_hỏng_thì_nêu_điều_nó_in_ra_và_không_để_lại_việc() -> TestResult {
    let app = Installed::new(b"#!/bin/sh\necho the reason >&2\nexit 3\n")?;
    let before = jobs()?;
    let supervisor = app.supervisor();
    let error = shell(&supervisor, app.home.path()).unwrap_err().to_string();
    assert!(
        error.contains("the reason") && error.contains('3'),
        "{error}"
    );
    let known = |job: &&str| job.contains("io.github.baodhg.flow.agents") && !before.contains(*job);
    assert_eq!(app.left_in_hosts(), 0);
    let after = jobs()?;
    let left: Vec<_> = after.lines().filter(known).collect();
    assert!(!left.iter().any(|job| job.contains("\t3\t")), "{left:?}");
    Ok(())
}
