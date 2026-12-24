use flow_terminal::{Supervisor, TerminalConfig};
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::tempdir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn vỏ_lệnh_chạy_trong_thư_mục_yêu_cầu_và_trả_đúng_đầu_ra() -> TestResult {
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
fn đổi_kích_thước_terminal_cập_nhật_kết_quả_stty_size() -> TestResult {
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
fn đóng_terminal_dừng_nhóm_tiến_trình_bỏ_qua_hup_term_và_tiến_trình_cháu() -> TestResult {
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
    let child_pid = wait_for_pids(&child_pid_file, 1)?[0];
    let grandchild_pid = wait_for_pids(&grandchild_pid_file, 1)?[0];
    let leader = terminal.process_id()?;
    terminal.close()?;
    assert_process_stopped(leader)?;
    assert_process_stopped(child_pid)?;
    assert_process_stopped(grandchild_pid)?;
    Ok(())
}

#[test]
fn đóng_terminal_dừng_tiến_trình_đã_tách_phiên() -> TestResult {
    let directory = tempdir()?;
    let pid_file = directory.path().join("detached-pids");
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    let executable = std::env::current_exe()?;
    let command = format!(
        "FLOW_TERMINAL_DETACHED_MARKER={} {} --exact cha_thử_nghiệm_tách_phiên --nocapture & wait\n",
        shell_quote(&pid_file.to_string_lossy()),
        shell_quote(&executable.to_string_lossy()),
    );
    terminal.write_all(command.as_bytes())?;
    let pids = wait_for_pids(&pid_file, 2)?;
    terminal.close()?;
    for pid in pids {
        assert_process_stopped(pid)?;
    }
    Ok(())
}

#[test]
fn thả_supervisor_dừng_các_terminal() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    let pid = terminal.process_id()?;
    drop(supervisor);
    assert_process_stopped(pid)?;
    Ok(())
}

#[test]
fn cha_bị_sigkill_không_để_lại_nhóm_terminal() -> TestResult {
    let directory = tempdir()?;
    let marker = directory.path().join("terminal.pid");
    let mut parent = Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "cha_thử_nghiệm_bị_sigkill_không_để_lại_terminal",
            "--nocapture",
        ])
        .env("FLOW_TERMINAL_PARENT_MARKER", &marker)
        .spawn()?;
    let pid = wait_for_pids(&marker, 1)?[0];
    Command::new("/bin/kill")
        .args(["-KILL", &parent.id().to_string()])
        .status()?;
    let _ = parent.wait();
    assert_process_stopped(pid)?;
    Ok(())
}

#[test]
fn cha_thử_nghiệm_bị_sigkill_không_để_lại_terminal() -> TestResult {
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

#[test]
fn cha_thử_nghiệm_tách_phiên() -> TestResult {
    let Ok(marker) = std::env::var("FLOW_TERMINAL_DETACHED_MARKER") else {
        return Ok(());
    };
    let status = Command::new(std::env::current_exe()?)
        .args(["--exact", "cha_thử_nghiệm_con_tách_phiên", "--nocapture"])
        .env("FLOW_TERMINAL_DETACHED_MARKER", marker)
        .status()?;
    if !status.success() {
        return Err("detached process helper failed".into());
    }
    Ok(())
}

#[test]
fn cha_thử_nghiệm_con_tách_phiên() -> TestResult {
    let Ok(marker) = std::env::var("FLOW_TERMINAL_DETACHED_MARKER") else {
        return Ok(());
    };
    nix::unistd::setsid()?;
    let child = Command::new("/bin/sleep").arg("600").spawn()?;
    std::fs::write(marker, format!("{} {}", std::process::id(), child.id()))?;
    thread::sleep(Duration::from_secs(30));
    Ok(())
}

fn wait_for_pids(path: &Path, count: usize) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let pids = text
            .split_whitespace()
            .map(str::parse::<u32>)
            .collect::<Result<Vec<_>, _>>();
        if let Ok(pids) = pids
            && pids.len() == count
        {
            return Ok(pids);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "{} did not receive {count} process ids: {text:?}",
                path.display()
            )
            .into());
        }
        thread::sleep(Duration::from_millis(20));
    }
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

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[test]
fn scrollback_giới_hạn_báo_số_byte_bị_loại() -> TestResult {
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

#[test]
fn shell_kết_thúc_trả_trạng_thái_cho_giao_diện() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    terminal.write_all(b"exit 23\n")?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = terminal.try_exit_status()? {
            assert_eq!(status.exit_code(), 23);
            assert_eq!(status.signal(), None);
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("terminal shell did not exit".into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}
