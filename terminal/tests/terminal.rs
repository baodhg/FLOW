use flow_terminal::{Supervisor, TerminalConfig};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::tempdir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn shell_runs_in_requested_directory_and_returns_output() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    terminal.write_all(b"pwd; printf 'terminal-' ; printf 'ready\\n'\n")?;
    let output = terminal.read_until(b"terminal-ready", Duration::from_secs(5))?;
    let canonical_directory = directory.path().canonicalize()?;
    let canonical_path = canonical_directory
        .to_str()
        .ok_or("directory path is not UTF-8")?;
    assert!(
        String::from_utf8_lossy(&output).contains(canonical_path),
        "{}",
        String::from_utf8_lossy(&output)
    );
    assert!(String::from_utf8_lossy(&output).contains("terminal-ready"));
    Ok(())
}

#[test]
fn changing_terminal_size_updates_stty_size() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    terminal.resize(37, 91)?;
    terminal.write_all(b"stty size\n")?;
    let output = terminal.read_until(b"37 91", Duration::from_secs(5))?;
    assert!(String::from_utf8_lossy(&output).contains("37 91"));
    Ok(())
}

#[test]
fn closing_terminal_kills_signal_resistant_process_group_and_grandchild() -> TestResult {
    let directory = tempdir()?;
    let child_pid_file = directory.path().join("child.pid");
    let grandchild_pid_file = directory.path().join("grandchild.pid");
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    let command = format!(
        "sh -c 'trap \"\" HUP TERM; sleep 600 & echo $! > {}; wait' & echo $! > {}; wait\n",
        grandchild_pid_file.display(),
        child_pid_file.display(),
    );
    terminal.write_all(command.as_bytes())?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !child_pid_file.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    let child_pid: u32 = std::fs::read_to_string(child_pid_file)?.trim().parse()?;
    let grandchild_pid: u32 = std::fs::read_to_string(grandchild_pid_file)?
        .trim()
        .parse()?;
    let leader = terminal.process_id()?;
    terminal.close()?;
    assert_process_stopped(leader)?;
    assert_process_stopped(child_pid)?;
    assert_process_stopped(grandchild_pid)?;
    Ok(())
}

#[test]
fn dropping_supervisor_stops_its_terminals() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    let pid = terminal.process_id()?;
    drop(supervisor);
    assert_process_stopped(pid)?;
    Ok(())
}

#[test]
fn killed_parent_does_not_leave_terminal_group_running() -> TestResult {
    let directory = tempdir()?;
    let marker = directory.path().join("terminal.pid");
    let mut parent = Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "cha_thu_nghiem_bi_kill_khong_de_lai_terminal",
            "--nocapture",
        ])
        .env("FLOW_TERMINAL_PARENT_MARKER", &marker)
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marker.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    let pid: u32 = std::fs::read_to_string(&marker)?.parse()?;
    Command::new("/bin/kill")
        .args(["-KILL", &parent.id().to_string()])
        .status()?;
    let _ = parent.wait();
    assert_process_stopped(pid)?;
    Ok(())
}

#[test]
fn cha_thu_nghiem_bi_kill_khong_de_lai_terminal() -> TestResult {
    let Ok(marker) = std::env::var("FLOW_TERMINAL_PARENT_MARKER") else {
        return Ok(());
    };
    let directory = std::path::Path::new(&marker)
        .parent()
        .ok_or("parent marker has no directory")?;
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory).shell("/bin/sh"))?;
    std::fs::write(marker, terminal.process_id()?.to_string())?;
    thread::sleep(Duration::from_secs(30));
    Ok(())
}

fn assert_process_stopped(pid: u32) -> TestResult {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let result = Command::new("/bin/ps")
            .args(["-p", &pid.to_string(), "-o", "pid="])
            .output()?;
        if result.stdout.iter().all(u8::is_ascii_whitespace) || Instant::now() >= deadline {
            assert!(
                result.stdout.iter().all(u8::is_ascii_whitespace),
                "process {pid} survived"
            );
            return Ok(());
        }
        thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn bounded_output_reports_discarded_bytes() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(8);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    terminal.write_all(b"printf '0123456789abcdef\\n'\n")?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while terminal.discarded_bytes() == 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(terminal.discarded_bytes() > 0);
    Ok(())
}
