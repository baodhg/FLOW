use flow_terminal::{Supervisor, Terminal, TerminalConfig, guard_sessions};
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
    let other = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    for &pid in &pids {
        assert!(flow_terminal::belongs_to_terminal(
            terminal.process_id()?,
            pid
        ));
        assert!(!flow_terminal::belongs_to_terminal(
            other.process_id()?,
            pid
        ));
    }
    other.close()?;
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
    while terminal.discarded_bytes()? == 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(terminal.discarded_bytes()? > 0);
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

#[test]
fn chương_trình_thoát_ngay_vẫn_mở_được_khi_máy_bận() -> TestResult {
    let directory = tempdir()?;
    let config = || TerminalConfig::new(directory.path()).program("/usr/bin/true", &[]);
    let failures = thread::scope(|scope| {
        let openers = (0..12)
            .map(|_| {
                scope.spawn(|| {
                    let supervisor = Supervisor::new(1024);
                    (0..16)
                        .filter_map(|_| supervisor.open(config()).err())
                        .map(|error| error.to_string())
                        .collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        openers
            .into_iter()
            .flat_map(|opener| opener.join().unwrap_or_else(|_| vec!["panicked".into()]))
            .collect::<Vec<_>>()
    });
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}

#[test]
fn đóng_terminal_dừng_cả_tiến_trình_nền_đã_rời_khỏi_shell() -> TestResult {
    let directory = tempdir()?;
    let marker = directory.path().join("background.pid");
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    terminal.write_all(background_command(&marker).as_bytes())?;
    let pid = wait_for_pid(&marker)?;
    terminal.close()?;
    assert_process_stopped(pid)
}

fn background_command(marker: &std::path::Path) -> String {
    format!(
        "set -m; (nohup sleep 600 >/dev/null 2>&1 & echo $! > {0}.part; mv {0}.part {0})\n",
        shell_quote(&marker.display().to_string())
    )
}

fn wait_for_pid(marker: &std::path::Path) -> Result<u32, Box<dyn std::error::Error>> {
    Ok(wait_for_any_pids(marker)?[0])
}

#[test]
fn trình_canh_dừng_phần_còn_sót_trong_hai_giây_khi_tiến_trình_cha_bị_sigkill() -> TestResult {
    let directory = tempdir()?;
    let background = directory.path().join("background.pid");
    let detached = directory.path().join("detached.pid");
    let mut parent = Command::new(std::env::current_exe()?)
        .args(["--exact", "cha_thử_nghiệm_có_trình_canh", "--nocapture"])
        .env("FLOW_TERMINAL_GUARDED_DIRECTORY", directory.path())
        .spawn()?;
    let mut survivors = wait_for_any_pids(&background)?;
    survivors.extend(wait_for_any_pids(&detached)?);
    thread::sleep(Duration::from_millis(1500));
    parent.kill()?;
    let killed = Instant::now();
    parent.wait()?;
    let parent_exit = killed.elapsed();
    let mut observations = Vec::new();
    for pid in survivors {
        assert_process_stopped(pid)?;
        observations.push((pid, killed.elapsed()));
    }
    let elapsed = killed.elapsed();
    eprintln!(
        "guard shutdown: parent={parent_exit:?} observed={observations:?} total_us={}",
        elapsed.as_micros()
    );
    assert!(
        elapsed < Duration::from_secs(2),
        "shutdown took {elapsed:?}"
    );
    Ok(())
}

#[test]
fn cha_thử_nghiệm_có_trình_canh() -> TestResult {
    let Ok(directory) = std::env::var("FLOW_TERMINAL_GUARDED_DIRECTORY") else {
        return Ok(());
    };
    let directory = std::path::Path::new(&directory);
    let supervisor = Supervisor::new(4096).guarded_by(test_guard()?);
    let terminal = supervisor.open(TerminalConfig::new(directory).shell("/bin/sh"))?;
    terminal.write_all(background_command(&directory.join("background.pid")).as_bytes())?;
    terminal.write_all(attached_command(&directory.join("detached.pid"))?.as_bytes())?;
    thread::sleep(Duration::from_secs(30));
    Ok(())
}

#[test]
fn trình_canh_thử_nghiệm() -> TestResult {
    if std::env::var("FLOW_TERMINAL_IS_GUARD").is_ok() {
        guard_sessions(std::io::BufReader::new(std::io::stdin()))?;
    }
    Ok(())
}

fn test_guard() -> Result<Command, std::io::Error> {
    let mut guard = Command::new(std::env::current_exe()?);
    guard
        .args(["--exact", "trình_canh_thử_nghiệm", "--nocapture"])
        .env("FLOW_TERMINAL_IS_GUARD", "1");
    Ok(guard)
}

#[test]
fn trình_canh_nhả_ống_lệnh_thừa_kế_để_lệnh_khác_không_chờ_mãi() -> TestResult {
    let (reader, writer) = nix::unistd::pipe()?;
    let mut guard = test_guard()?
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()?;
    drop(writer);
    let (ended, end) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut rest = Vec::new();
        let read = std::io::Read::read_to_end(&mut std::fs::File::from(reader), &mut rest);
        let _ = ended.send(read.map(|_| rest.len()));
    });
    let released = end.recv_timeout(Duration::from_secs(5));
    let is_alive = guard.try_wait()?.is_none();
    drop(guard.stdin.take());
    guard.wait()?;
    assert_eq!(released.map_err(|_| "the guard kept the pipe")??, 0);
    assert!(is_alive, "the guard stopped before it was asked to");
    Ok(())
}

#[test]
fn không_chạy_được_trình_canh_thì_không_mở_terminal() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(4096).guarded_by(Command::new("/does/not/exist"));
    let refused = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"));
    let message = refused.err().ok_or("the terminal opened unguarded")?;
    assert!(message.to_string().contains("terminal guard"), "{message}");
    Ok(())
}

#[test]
fn đóng_theo_mã_rồi_thì_không_còn_terminal_đó() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    let pid = terminal.process_id()?;
    supervisor.close(terminal.id())?;
    assert_process_stopped(pid)?;
    assert!(supervisor.terminal(terminal.id()).is_err());
    while terminal.next_output(Duration::from_secs(1))?.is_some() {}
    assert!(
        terminal
            .output_activity()
            .is_some_and(|output| output.closed)
    );
    Ok(())
}

fn attached_command(marker: &std::path::Path) -> Result<String, Box<dyn std::error::Error>> {
    helper_command(marker, "cha_thử_nghiệm_tách_phiên")
}

#[cfg(target_os = "macos")]
fn daemon_command(marker: &std::path::Path) -> Result<String, Box<dyn std::error::Error>> {
    helper_command(marker, "cha_thử_nghiệm_con_tách_phiên")
}

fn helper_command(
    marker: &std::path::Path,
    helper: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    Ok(format!(
        "(FLOW_TERMINAL_DETACHED_MARKER={} {} --exact {helper} >/dev/null 2>&1 &)\n",
        shell_quote(&marker.display().to_string()),
        shell_quote(&std::env::current_exe()?.display().to_string()),
    ))
}

fn wait_for_any_pids(marker: &std::path::Path) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let written = std::fs::read_to_string(marker).unwrap_or_default();
        let pids = written
            .split_whitespace()
            .filter_map(|pid| pid.parse().ok())
            .collect::<Vec<_>>();
        if !pids.is_empty() {
            return Ok(pids);
        }
        if Instant::now() >= deadline {
            return Err(format!("no process id in {}", marker.display()).into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(target_os = "macos")]
#[test]
fn đóng_terminal_dừng_tiến_trình_tự_tách_hẳn_khỏi_shell() -> TestResult {
    let directory = tempdir()?;
    let marker = directory.path().join("daemon.pid");
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    terminal.write_all(daemon_command(&marker)?.as_bytes())?;
    let survivors = wait_for_any_pids(&marker)?;
    terminal.close()?;
    for pid in survivors {
        assert_process_stopped(pid)?;
    }
    Ok(())
}

fn wait_for_foreground(terminal: &Terminal, name: &str) -> TestResult {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let process = terminal.foreground_process()?;
        if process.as_deref() == Some(name) {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err(format!("foreground is {process:?}, not {name}").into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn tiến_trình_tiền_cảnh_theo_lệnh_đang_chạy_rồi_trở_lại_shell() -> TestResult {
    let directory = tempdir()?;
    let program = directory.path().join("two words").join("builder");
    std::fs::create_dir(directory.path().join("two words"))?;
    std::os::unix::fs::symlink("/bin/sleep", &program)?;
    let supervisor = Supervisor::new(4096);
    let terminal = supervisor.open(TerminalConfig::new(directory.path()).shell("/bin/sh"))?;
    wait_for_foreground(&terminal, "sh")?;
    terminal.write_all(b"sleep 600\n")?;
    wait_for_foreground(&terminal, "sleep")?;
    terminal.write_all(b"\x03")?;
    wait_for_foreground(&terminal, "sh")?;
    if cfg!(target_os = "macos") {
        let command = format!("{} 600\n", shell_quote(&program.to_string_lossy()));
        terminal.write_all(command.as_bytes())?;
        wait_for_foreground(&terminal, "builder")?;
    }
    terminal.close()?;
    assert_eq!(terminal.foreground_process()?, None);
    Ok(())
}

#[test]
fn đọc_lại_từ_bản_sao_trả_tiêu_đề_và_phần_cuối_bắt_đầu_ở_đầu_dòng() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(1024 * 1024);
    let read_all = |terminal: &Terminal| -> Result<Vec<u8>, flow_terminal::TerminalError> {
        let mut shown = Vec::new();
        while let Some(bytes) = terminal.next_output(Duration::from_secs(5))? {
            shown.extend(bytes);
        }
        Ok(shown)
    };
    let open = |limit: usize| {
        let arguments = ["-c".to_owned(), "printf 'one\ntwo\nthree\n'".to_owned()];
        supervisor.open(
            TerminalConfig::new(directory.path())
                .program("/bin/sh", &arguments)
                .copying_last(limit)
                .heading("$ run\r\n"),
        )
    };
    let whole = open(1000)?;
    let first = read_all(&whole)?;
    assert_eq!(first, b"$ run\r\none\r\ntwo\r\nthree\r\n");
    assert!(!whole.rewind()?);
    assert_eq!(read_all(&whole)?, first);
    assert_eq!(whole.discarded_bytes()?, 0);
    let cut = open(9)?;
    read_all(&cut)?;
    assert!(cut.rewind()?);
    assert_eq!(read_all(&cut)?, b"$ run\r\nthree\r\n");
    assert_eq!(cut.discarded_bytes()?, 10);
    Ok(())
}

#[test]
fn terminal_hiện_đủ_đầu_ra_còn_bản_sao_chỉ_giữ_phần_cuối_và_đếm_phần_bỏ() -> TestResult {
    let directory = tempdir()?;
    let supervisor = Supervisor::new(1024 * 1024);
    let id = flow_terminal::reserve_id();
    let arguments = [
        "-c".to_owned(),
        "head -c 9000 /dev/zero | tr '\\0' x; printf end".to_owned(),
    ];
    let terminal = supervisor.open(
        TerminalConfig::new(directory.path())
            .program("/bin/sh", &arguments)
            .reserved(id)
            .copying_last(1000)
            .heading("$ setup\r\n"),
    )?;
    assert_eq!(terminal.id(), id);
    let started = Instant::now();
    let mut shown = Vec::new();
    while started.elapsed() < Duration::from_secs(5) {
        let Some(bytes) = terminal.next_output(Duration::from_millis(100))? else {
            break;
        };
        shown.extend(bytes);
    }
    assert!(shown.starts_with(b"$ setup\r\nxxx"));
    assert_eq!(shown.len(), 9 + 9003);
    let copy = terminal.output_copy()?;
    assert_eq!(copy.bytes.len(), 1000);
    assert!(copy.bytes.ends_with(b"xend"));
    assert_eq!(copy.discarded, 8003);
    Ok(())
}
