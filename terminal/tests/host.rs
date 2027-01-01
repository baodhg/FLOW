use flow_terminal::{
    Supervisor, Terminal, TerminalConfig, guard_sessions, host_sessions, reserve_id,
};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const WAIT: Duration = Duration::from_secs(10);
const CAPACITY: usize = 64 * 1024;

#[test]
fn tiến_trình_giữ_phiên_thử_nghiệm() -> TestResult {
    if std::env::var("FLOW_TERMINAL_IS_HOST").is_ok() {
        let guard = helper("trình_canh_thử_nghiệm", "FLOW_TERMINAL_IS_GUARD")?;
        host_sessions(Supervisor::new(CAPACITY).guarded_by(guard), |_, request| {
            Ok(serde_json::json!({ "process": std::process::id(), "asked": request }))
        })?;
    }
    Ok(())
}

#[test]
fn trình_canh_thử_nghiệm() -> TestResult {
    if std::env::var("FLOW_TERMINAL_IS_GUARD").is_ok() {
        guard_sessions(std::io::BufReader::new(std::io::stdin()))?;
    }
    Ok(())
}

fn helper(name: &str, variable: &str) -> std::io::Result<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["--exact", name, "--nocapture"])
        .env(variable, "1");
    Ok(command)
}

fn hosted(folder: &Path) -> std::io::Result<Supervisor> {
    let mut start = helper("tiến_trình_giữ_phiên_thử_nghiệm", "FLOW_TERMINAL_IS_HOST")?;
    start.env("ONLY_THE_HOST_HAS_THIS", "1");
    Ok(Supervisor::hosted(folder.join("hosts"), start))
}

fn shell(
    supervisor: &Supervisor,
    folder: &TempDir,
) -> Result<Terminal, flow_terminal::TerminalError> {
    supervisor.open(TerminalConfig::new(folder.path()).shell("/bin/sh"))
}

fn sockets(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder.join("hosts"))
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default()
}

#[track_caller]
fn wait_until(what: &str, is_done: impl Fn() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !is_done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn is_running(pid: u32) -> bool {
    Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn terminal_chạy_trong_tiến_trình_khác_và_dùng_môi_trường_của_bên_gọi() -> TestResult {
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let terminal = supervisor.open(
        TerminalConfig::new(folder.path())
            .shell("/bin/sh")
            .environment("GIVEN", "có dấu"),
    )?;
    let host = supervisor.host_process().ok_or("no host")?;
    assert_ne!(host, std::process::id());
    terminal.write_all(
        "echo \"[$GIVEN][$ONLY_THE_HOST_HAS_THIS][$FLOW_SESSION_HOST_SOCKET][${HOME:+home}][$PPID]\"\n"
            .as_bytes(),
    )?;
    terminal.read_until(format!("[có dấu][][][home][{host}]").as_bytes(), WAIT)?;
    Ok(())
}

#[test]
fn mọi_thao_tác_của_terminal_đi_qua_được_tiến_trình_giữ_phiên() -> TestResult {
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let terminal = supervisor.open(
        TerminalConfig::new(folder.path())
            .shell("/bin/sh")
            .copying_last(4096)
            .heading("tiêu đề\r\n"),
    )?;
    assert_eq!(terminal.next_output(WAIT)?, Some("tiêu đề\r\n".into()));
    assert!(terminal.try_exit_status()?.is_none());
    assert!(!terminal.output_activity().ok_or("no activity")?.closed);
    assert!(is_running(terminal.process_id()?));
    terminal.resize(37, 91)?;
    terminal.write_all(b"stty size\n")?;
    terminal.read_until(b"37 91", WAIT)?;
    wait_until("shell in front", || {
        terminal
            .foreground_process()
            .is_ok_and(|name| name.as_deref() == Some("sh"))
    });
    assert_eq!(terminal.foreground_group()?, Some(terminal.process_id()?));
    assert!(!terminal.rewind()?);
    assert_eq!(terminal.next_output(WAIT)?, Some("tiêu đề\r\n".into()));
    terminal.read_until(b"37 91", WAIT)?;
    terminal.ask_to_redraw()?;
    terminal.write_all(b"stty size; exit 7\n")?;
    terminal.read_until(b"36 91", WAIT)?;
    while terminal.next_output(WAIT)?.is_some() {}
    wait_until("exit status", || {
        terminal
            .try_exit_status()
            .is_ok_and(|status| status.is_some_and(|status| status.exit_code() == 7))
    });
    assert!(String::from_utf8(terminal.output_copy()?.bytes)?.contains("36 91"));
    supervisor.close(terminal.id())?;
    assert!(supervisor.terminal(terminal.id()).is_err());
    assert!(
        terminal
            .try_exit_status()?
            .is_some_and(|status| status.exit_code() == 7)
    );
    assert!(String::from_utf8(terminal.output_copy()?.bytes)?.contains("36 91"));
    assert!(terminal.output_activity().ok_or("no activity")?.closed);
    assert_eq!(terminal.next_output(WAIT)?, None);
    assert!(!terminal.rewind()?);
    terminal.ask_to_redraw()?;
    assert_eq!(terminal.next_output(WAIT)?, Some("tiêu đề\r\n".into()));
    terminal.read_until(b"36 91", WAIT)?;
    assert_eq!(terminal.next_output(WAIT)?, None);
    let refused = terminal
        .write_all(b"x")
        .err()
        .ok_or("wrote to a closed terminal")?;
    assert!(refused.to_string().contains("is not open"), "{refused}");
    Ok(())
}

#[test]
fn yêu_cầu_ngoài_terminal_do_tiến_trình_giữ_phiên_trả_lời() -> TestResult {
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let answer = supervisor.ask_host_for(reserve_id(), serde_json::json!({ "path": "tệp" }))?;
    assert_eq!(answer["asked"]["path"], "tệp");
    assert_eq!(
        answer["process"],
        supervisor.host_process().ok_or("no host")?
    );
    let error = Supervisor::new(CAPACITY)
        .ask_host_for(reserve_id(), serde_json::Value::Null)
        .unwrap_err();
    assert!(error.to_string().contains("no terminal session host"));
    Ok(())
}

#[test]
fn đầu_ra_lớn_qua_tiến_trình_giữ_phiên_không_mất_và_không_đảo() -> TestResult {
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let terminal = supervisor.open(TerminalConfig::new(folder.path()).program(
        "/bin/sh",
        &["-c".into(), "stty -opost; seq 1 200000; read _".into()],
    ))?;
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\n200000\n") {
        let next = terminal.next_output(WAIT)?.ok_or("ended early")?;
        assert!(!next.is_empty(), "no output for {WAIT:?}");
        bytes.extend(next);
    }
    let kept = terminal.discarded_bytes()?;
    let expected: String = (1..=200_000).map(|line| format!("{line}\n")).collect();
    assert_eq!(bytes.len() as u64 + kept, expected.len() as u64);
    assert!(kept > 0 || bytes == expected.as_bytes());
    Ok(())
}

#[test]
fn chỉ_chủ_máy_vào_được_thư_mục_và_chỉ_một_desk_giữ_được_tiến_trình() -> TestResult {
    let folder = tempdir()?;
    std::fs::create_dir(folder.path().join("hosts"))?;
    std::fs::set_permissions(
        folder.path().join("hosts"),
        PermissionsExt::from_mode(0o755),
    )?;
    let supervisor = hosted(folder.path())?;
    let terminal = shell(&supervisor, &folder)?;
    let mode = std::fs::metadata(folder.path().join("hosts"))?
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
    let [socket] = &sockets(folder.path())[..] else {
        return Err("expected one socket".into());
    };
    let mut second = UnixStream::connect(socket)?;
    let answer = ask(&mut second, r#"{"do":"claim","version":1}"#)?;
    assert!(answer.contains(r#""is_held":false"#), "{answer}");
    let answer = ask(&mut second, r#"{"do":"claim","version":2}"#)?;
    assert!(answer.contains(r#""version":1"#), "{answer}");
    let other = hosted(folder.path())?;
    let adopted = other.adopt()?;
    assert_eq!((adopted.terminals.len(), adopted.held_by_others), (0, 1));
    let answer = ask(&mut second, r#"{"do":"added_in_a_later_version"}"#)?;
    assert!(answer.contains("does not know"), "{answer}");
    drop(second);
    terminal.write_all(b"echo still-''here\n")?;
    terminal.read_until(b"still-here", WAIT)?;
    Ok(())
}

fn ask(stream: &mut UnixStream, header: &str) -> std::io::Result<String> {
    begin(stream, header, 0)?;
    response(stream)
}

fn begin(stream: &mut UnixStream, header: &str, size: u32) -> std::io::Result<()> {
    stream.write_all(&(header.len() as u32).to_be_bytes())?;
    stream.write_all(&size.to_be_bytes())?;
    stream.write_all(header.as_bytes())
}

fn response(stream: &mut UnixStream) -> std::io::Result<String> {
    let mut sizes = [0; 8];
    stream.read_exact(&mut sizes)?;
    let mut answer = vec![0; u32::from_be_bytes([sizes[0], sizes[1], sizes[2], sizes[3]]) as usize];
    stream.read_exact(&mut answer)?;
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

#[test]
fn thả_supervisor_thì_tiến_trình_giữ_phiên_dừng_mọi_terminal_rồi_thoát() -> TestResult {
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let shell = shell(&supervisor, &folder)?.process_id()?;
    let host = supervisor.host_process().ok_or("no host")?;
    drop(supervisor);
    wait_until("shell stopped", || !is_running(shell));
    wait_until("host stopped", || !is_running(host));
    assert_eq!(sockets(folder.path()), Vec::<PathBuf>::new());
    Ok(())
}

fn killed_desk(folder: &Path) -> Result<(u32, u32), Box<dyn std::error::Error>> {
    let mut desk = helper("desk_thử_nghiệm", "FLOW_TERMINAL_IS_DESK")?
        .env("FLOW_TERMINAL_DESK_FOLDER", folder)
        .spawn()?;
    let marker = folder.join("pids");
    wait_until("desk ready", || marker.exists());
    let pids: Vec<u32> = std::fs::read_to_string(&marker)?
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    desk.kill()?;
    desk.wait()?;
    let [shell, host] = pids[..] else {
        return Err("expected two processes".into());
    };
    Ok((shell, host))
}

#[test]
fn desk_rời_đi_là_desk_sau_nhận_được_ngay_không_mất_phiên_nào() -> TestResult {
    let folder = tempdir()?;
    let mut desk = hosted(folder.path())?;
    let id = shell(&desk, &folder)?.id();
    for turn in 0..200 {
        desk.leave()?;
        desk = hosted(folder.path())?;
        let adopted = desk.adopt()?;
        assert_eq!(adopted.held_by_others, 0, "{turn} {:?}", adopted.failures);
        assert_eq!(adopted.terminals[0].0.id(), id, "turn {turn}");
    }
    Ok(())
}

#[test]
fn desk_sau_mở_đúng_lúc_tiến_trình_giữ_phiên_tự_thoát_thì_không_báo_lỗi_giả() -> TestResult {
    let folder = tempdir()?;
    for turn in 0..60 {
        let desk = hosted(folder.path())?;
        let ended = desk.open(
            TerminalConfig::new(folder.path()).program("/bin/sh", &["-c".into(), "exit 0".into()]),
        )?;
        wait_until("ended", || {
            ended.try_exit_status().is_ok_and(|status| status.is_some())
        });
        desk.leave()?;
        thread::sleep(Duration::from_micros(turn * 25));
        let next = hosted(folder.path())?;
        let adopted = next.adopt()?;
        assert!(
            adopted.failures.is_empty() && adopted.held_by_others == 0,
            "turn {turn} {} {:?}",
            adopted.held_by_others,
            adopted.failures
        );
        for (terminal, _) in &adopted.terminals {
            assert!(terminal.try_exit_status()?.is_some(), "turn {turn}");
        }
    }
    Ok(())
}

#[test]
fn desk_bị_sigkill_thì_terminal_chạy_tiếp_và_desk_sau_nối_lại_đúng_phiên() -> TestResult {
    let folder = tempdir()?;
    let (shell, host) = killed_desk(folder.path())?;
    thread::sleep(Duration::from_millis(1500));
    assert!(is_running(shell) && is_running(host));
    let supervisor = hosted(folder.path())?;
    let adopted = supervisor.adopt()?;
    assert!(adopted.failures.is_empty(), "{:?}", adopted.failures);
    let [(terminal, note)] = &adopted.terminals[..] else {
        return Err("expected one terminal".into());
    };
    assert_eq!(note["name"], "phiên cũ");
    assert_eq!(terminal.process_id()?, shell);
    assert_eq!(supervisor.host_process(), Some(host));
    terminal.rewind()?;
    terminal.read_until(b"before-the-end", WAIT)?;
    terminal.write_all(b"echo $KEPT-value\n")?;
    terminal.read_until(b"shell-value", WAIT)?;
    let next = self::shell(&supervisor, &folder)?;
    assert!(next.id() > terminal.id());
    assert_eq!(supervisor.host_process(), Some(host));
    drop(supervisor);
    wait_until("all stopped", || !is_running(shell) && !is_running(host));
    Ok(())
}

#[test]
fn rời_đi_rồi_quay_lại_thì_hồ_sơ_mới_nhất_còn_nguyên_và_nhận_được_hai_tiến_trình() -> TestResult {
    let folder = tempdir()?;
    let note = |text: &str| serde_json::json!({ "name": text });
    let desks = [hosted(folder.path())?, hosted(folder.path())?];
    let mut ids = Vec::new();
    for desk in &desks {
        let config = TerminalConfig::new(folder.path()).shell("/bin/sh");
        let terminal = desk.open(config.note(note("đầu")))?;
        desk.note(terminal.id(), note("sau"))?;
        ids.push(terminal.id());
        desk.leave()?;
        desk.leave()?;
        assert!(terminal.next_output(WAIT).is_err());
        assert!(desk.terminal(terminal.id()).is_err());
    }
    drop(desks);
    let desk = hosted(folder.path())?;
    let adopted = desk.adopt()?;
    let mut found: Vec<_> = adopted
        .terminals
        .iter()
        .map(|(terminal, note)| (terminal.id(), note["name"].clone()))
        .collect();
    found.sort_by_key(|(id, _)| *id);
    let expected: Vec<_> = ids.iter().map(|id| (*id, "sau".into())).collect();
    assert_eq!(found, expected);
    assert!(desk.adopt()?.terminals.is_empty());
    let request = serde_json::json!("ai");
    let answers = desk.ask_every_host(&request)?;
    assert_ne!(answers[0]["process"], answers[1]["process"]);
    for id in ids {
        assert_eq!(desk.ask_host_of(id, request.clone())?["asked"], "ai");
        desk.close(id)?;
    }
    drop(desk);
    wait_until("hosts stopped", || sockets(folder.path()).is_empty());
    Ok(())
}

#[test]
fn không_có_desk_thì_shell_đã_thoát_được_bỏ_còn_phiên_cần_giữ_vẫn_có_mã_thoát() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let ending = |code: u8| {
        let script = format!("sleep 0.5; echo ended-{code}; exit {code}");
        TerminalConfig::new(folder.path())
            .program("/bin/sh", &["-c".into(), script])
            .copying_last(4096)
    };
    desk.open(ending(3))?;
    let kept = desk.open(ending(4).outliving_its_end())?.id();
    desk.leave()?;
    thread::sleep(Duration::from_millis(2500));
    let next = hosted(folder.path())?;
    let adopted = next.adopt()?;
    let [(terminal, _)] = &adopted.terminals[..] else {
        return Err("expected only the kept terminal".into());
    };
    assert_eq!(terminal.id(), kept);
    let status = terminal.try_exit_status()?.ok_or("still running")?;
    assert_eq!(status.exit_code(), 4);
    assert!(String::from_utf8(terminal.output_copy()?.bytes)?.contains("ended-4"));
    terminal.acknowledge_end()?;
    next.leave()?;
    wait_until("host stopped", || sockets(folder.path()).is_empty());
    Ok(())
}

#[test]
fn phiên_kết_thúc_mà_desk_chưa_kịp_biết_thì_desk_sau_vẫn_nhận_được_mã_thoát() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let config = TerminalConfig::new(folder.path())
        .program(
            "/bin/sh",
            &["-c".into(), "read line; touch ended; exit 4".into()],
        )
        .outliving_its_end();
    let terminal = desk.open(config)?;
    let id = terminal.id();
    let host = desk.host_process().ok_or("no host")?;
    terminal.write_all(b"go\n")?;
    wait_until("the agent ended", || folder.path().join("ended").exists());
    thread::sleep(Duration::from_millis(300));
    desk.leave()?;
    thread::sleep(Duration::from_millis(1500));

    let next = hosted(folder.path())?;
    let adopted = next.adopt()?;
    let [(terminal, _)] = &adopted.terminals[..] else {
        return Err("the result nobody saw was dropped".into());
    };
    assert_eq!(terminal.id(), id);
    let status = terminal.try_exit_status()?.ok_or("still running")?;
    assert_eq!(status.exit_code(), 4);
    terminal.acknowledge_end()?;
    next.leave()?;
    wait_until("host stopped once the result was seen", || {
        !is_running(host)
    });
    Ok(())
}

#[test]
fn đọc_mã_thoát_chưa_phải_là_đã_nhận_nên_chỉ_bỏ_khi_desk_xác_nhận() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let config = TerminalConfig::new(folder.path())
        .program("/bin/sh", &["-c".into(), "read line; exit 4".into()])
        .outliving_its_end();
    let terminal = desk.open(config)?;
    let host = desk.host_process().ok_or("no host")?;
    terminal.acknowledge_end()?;
    terminal.write_all(b"go\n")?;
    wait_until("the agent ended", || {
        matches!(terminal.try_exit_status(), Ok(Some(_)))
    });
    desk.leave()?;
    thread::sleep(Duration::from_millis(500));

    let next = hosted(folder.path())?;
    let adopted = next.adopt()?;
    let [(terminal, _)] = &adopted.terminals[..] else {
        return Err("a result nobody confirmed was dropped".into());
    };
    let status = terminal.try_exit_status()?.ok_or("still running")?;
    assert_eq!(status.exit_code(), 4);
    terminal.acknowledge_end()?;
    next.leave()?;
    wait_until("host stopped once the result was confirmed", || {
        !is_running(host)
    });
    Ok(())
}

#[test]
fn desk_khác_đã_tiếp_quản_thì_kết_nối_cũ_không_điều_khiển_được_nữa() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let id = shell(&desk, &folder)?.id();
    let [socket] = &sockets(folder.path())[..] else {
        return Err("expected one socket".into());
    };
    let mut old = UnixStream::connect(socket)?;
    assert!(ask(&mut old, r#"{"do":"list"}"#)?.contains("value"));
    desk.leave()?;
    let next = hosted(folder.path())?;
    let adopted = next.adopt()?;
    let (terminal, _) = &adopted.terminals[0];
    let config = r#"{"directory":"/","shell":"/bin/sh","arguments":[],"environment":[],"rows":24,"columns":80,"id":null,"copy_limit":0,"heading":""}"#;
    for request in [
        format!(r#"{{"do":"open","config":{config}}}"#),
        format!(r#"{{"do":"note","id":{id},"note":"old"}}"#),
        format!(r#"{{"do":"write","id":{id}}}"#),
        r#"{"do":"service","request":{}}"#.to_owned(),
        format!(r#"{{"do":"stop","id":{id}}}"#),
        format!(r#"{{"do":"close","id":{id}}}"#),
    ] {
        let answer = ask(&mut old, &request)?;
        assert!(answer.contains("another FLOW Desk took over"), "{answer}");
    }
    assert!(terminal.try_exit_status()?.is_none());
    terminal.write_all(b"echo still-''mine\n")?;
    terminal.read_until(b"still-mine", WAIT)?;
    Ok(())
}

#[test]
fn kết_nối_mở_sau_khi_bị_tiếp_quản_mang_số_lượt_giữ_cũ_thì_bị_từ_chối() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let id = shell(&desk, &folder)?.id();
    desk.leave()?;
    let [socket] = &sockets(folder.path())[..] else {
        return Err("expected one socket".into());
    };
    let mut old = UnixStream::connect(socket)?;
    let claimed: serde_json::Value =
        serde_json::from_str(&ask(&mut old, r#"{"do":"claim","version":1}"#)?)?;
    assert_eq!(claimed["value"]["is_held"], true, "{claimed}");
    let number = claimed["value"]["claim"].as_u64().ok_or("no number")?;
    old.shutdown(std::net::Shutdown::Both)?;
    let next = hosted(folder.path())?;
    let adopted = next.adopt()?;
    let (terminal, _) = &adopted.terminals[0];
    let mut late = UnixStream::connect(socket)?;
    for request in ["write", "stop", "close", "rewind", "exit_status"] {
        let request = format!(r#"{{"do":"{request}","id":{id},"claim":{number}}}"#);
        let answer = ask(&mut late, &request)?;
        assert!(answer.contains("another FLOW Desk took over"), "{answer}");
    }
    assert!(terminal.try_exit_status()?.is_none());
    terminal.write_all(b"echo still-''mine\n")?;
    terminal.read_until(b"still-mine", WAIT)?;
    Ok(())
}

fn relay(from: &mut UnixStream, to: &mut UnixStream) -> TestResult {
    let mut sizes = [0; 8];
    from.read_exact(&mut sizes)?;
    let size = |at: usize| {
        sizes[at..at + 4]
            .iter()
            .fold(0, |sum, byte| sum << 8 | *byte as usize)
    };
    let (mut header, mut payload) = (vec![0; size(0)], vec![0; size(4)]);
    from.read_exact(&mut header)?;
    from.read_exact(&mut payload)?;
    let mut message: serde_json::Value = serde_json::from_slice(&header)?;
    for part in ["", "/value"] {
        if let Some(fields) = message
            .pointer_mut(part)
            .and_then(|part| part.as_object_mut())
        {
            fields.remove("claim");
        }
    }
    begin(to, &message.to_string(), payload.len() as u32)?;
    to.write_all(&payload)?;
    Ok(())
}

fn relay_every_message(mut desk: UnixStream, host: &Path) -> TestResult {
    let mut host = UnixStream::connect(host)?;
    loop {
        relay(&mut desk, &mut host)?;
        relay(&mut host, &mut desk)?;
    }
}

fn host_without_claim_numbers(folder: &Path, host: PathBuf) -> std::io::Result<PathBuf> {
    let place = folder.join("hosts");
    std::fs::create_dir(&place)?;
    let socket = place.join("old");
    let listener = std::os::unix::net::UnixListener::bind(&socket)?;
    thread::spawn(move || {
        for desk in listener.incoming().flatten() {
            let host = host.clone();
            thread::spawn(move || relay_every_message(desk, &host).is_ok());
        }
    });
    Ok(socket)
}

#[test]
fn bản_cũ_không_cấp_số_vẫn_dùng_được_nhưng_không_được_coi_là_chặn_được_yêu_cầu_trễ() -> TestResult {
    for is_old in [false, true] {
        let (folder, old_folder) = (tempdir()?, tempdir()?);
        let desk = hosted(folder.path())?;
        let first = shell(&desk, &folder)?;
        assert!(first.refuses_replaced_desk());
        let (id, pid) = (first.id(), first.process_id()?);
        desk.leave()?;
        let [host] = &sockets(folder.path())[..] else {
            return Err("expected one socket".into());
        };
        let (place, socket) = if is_old {
            let socket = host_without_claim_numbers(old_folder.path(), host.clone())?;
            (old_folder.path(), socket)
        } else {
            (folder.path(), host.clone())
        };
        let mut replaced = UnixStream::connect(&socket)?;
        let claimed = ask(&mut replaced, r#"{"do":"claim","version":1}"#)?;
        assert_eq!(claimed.contains(r#""claim":"#), !is_old, "{claimed}");
        if is_old {
            replaced.shutdown(std::net::Shutdown::Write)?;
            replaced.read_to_end(&mut Vec::new())?;
        } else {
            replaced.shutdown(std::net::Shutdown::Both)?;
        }
        let next = hosted(place)?;
        let adopted = next.adopt()?;
        assert_eq!(adopted.failures.len(), 0);
        let (terminal, _) = &adopted.terminals[0];
        assert_eq!((terminal.id(), terminal.process_id()?), (id, pid));
        assert_eq!(terminal.refuses_replaced_desk(), !is_old);
        assert_eq!(next.terminal(id)?.refuses_replaced_desk(), !is_old);
        let mut late = UnixStream::connect(&socket)?;
        let request = format!(r#"{{"do":"resize","id":{id},"rows":33,"columns":77,"claim":2}}"#);
        let answer = ask(&mut late, &request)?;
        assert_eq!(
            answer.contains("another FLOW Desk took over"),
            !is_old,
            "{answer}"
        );
        terminal.write_all(b"stty size; echo first-''answer\n")?;
        let shown = terminal.read_until(b"first-answer", WAIT)?;
        let was_resized = String::from_utf8_lossy(&shown).contains("33 77");
        assert_eq!(was_resized, is_old);
        let mut old_desk = UnixStream::connect(&socket)?;
        let request = format!(r#"{{"do":"resize","id":{id},"rows":22,"columns":66}}"#);
        assert_eq!(ask(&mut old_desk, &request)?, r#"{"value":null}"#);
        terminal.write_all(b"stty size\n")?;
        terminal.read_until(b"22 66", WAIT)?;
        let fresh = shell(&next, &folder)?;
        assert!(fresh.refuses_replaced_desk());
        assert_eq!(sockets(place).len(), if is_old { 2 } else { 1 });
        next.close(fresh.id())?;
        next.close(id)?;
        wait_until("shell stopped", || !is_running(pid));
    }
    Ok(())
}

#[test]
fn hết_terminal_hoặc_không_ai_tới_được_nữa_thì_tiến_trình_giữ_phiên_tự_thoát() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let host = {
        let terminal = shell(&desk, &folder)?;
        terminal.write_all(b"sleep 0.5; exit\n")?;
        desk.host_process().ok_or("no host")?
    };
    desk.leave()?;
    wait_until("the empty host stopped", || !is_running(host));

    let desk = hosted(folder.path())?;
    let pid = shell(&desk, &folder)?.process_id()?;
    let host = desk.host_process().ok_or("no host")?;
    desk.leave()?;
    std::fs::remove_file(&sockets(folder.path())[0])?;
    wait_until("the unreachable host stopped", || {
        !is_running(host) && !is_running(pid)
    });

    let stale = folder.path().join("hosts/stale");
    drop(std::os::unix::net::UnixListener::bind(&stale)?);
    let adopted = hosted(folder.path())?.adopt()?;
    assert!(adopted.failures.is_empty() && adopted.held_by_others == 0);
    assert_eq!(adopted.ended.len(), 1);
    assert!(!stale.exists());
    Ok(())
}

fn kill(process: u32) -> TestResult {
    Command::new("/bin/kill")
        .args(["-KILL", &process.to_string()])
        .status()?;
    wait_until("killed", || !is_running(process));
    Ok(())
}

#[test]
fn tiến_trình_giữ_phiên_bị_giết_khi_không_có_desk_thì_desk_sau_báo_một_lần() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let pid = shell(&desk, &folder)?.process_id()?;
    let host = desk.host_process().ok_or("no host")?;
    let opened = std::time::SystemTime::now();
    desk.leave()?;
    assert!(is_running(host) && is_running(pid));
    kill(host)?;
    wait_until("guard stopped the shell", || !is_running(pid));

    let adopted = hosted(folder.path())?.adopt()?;
    assert!(adopted.terminals.is_empty() && adopted.failures.is_empty());
    let [started] = adopted.ended[..] else {
        return Err(format!("{:?}", adopted.ended).into());
    };
    assert!(started <= opened && opened.duration_since(started)? < WAIT);
    assert!(hosted(folder.path())?.adopt()?.ended.is_empty());
    Ok(())
}

#[test]
fn desk_đã_thấy_tiến_trình_giữ_phiên_chết_thì_lần_mở_sau_không_báo_lại() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let lost = shell(&desk, &folder)?;
    kill(desk.host_process().ok_or("no host")?)?;
    assert!(lost.try_exit_status().is_err());
    desk.close(lost.id())?;
    desk.leave()?;
    assert!(hosted(folder.path())?.adopt()?.ended.is_empty());
    Ok(())
}

#[test]
fn desk_thử_nghiệm() -> TestResult {
    if std::env::var("FLOW_TERMINAL_IS_DESK").is_err() {
        return Ok(());
    }
    let folder = PathBuf::from(std::env::var("FLOW_TERMINAL_DESK_FOLDER")?);
    let supervisor = hosted(&folder)?;
    let terminal = supervisor.open(
        TerminalConfig::new(&folder)
            .shell("/bin/sh")
            .copying_last(4096)
            .note(serde_json::json!({ "name": "phiên cũ" })),
    )?;
    terminal.write_all(b"KEPT=shell; echo before-the-''end\n")?;
    terminal.read_until(b"before-the-end", WAIT)?;
    let host = supervisor.host_process().ok_or("no host")?;
    let unready = folder.join("pids.new");
    std::fs::write(&unready, format!("{} {host}", terminal.process_id()?))?;
    std::fs::rename(unready, folder.join("pids"))?;
    thread::sleep(Duration::from_secs(30));
    Ok(())
}

#[test]
fn tiến_trình_giữ_phiên_bị_sigkill_thì_báo_rõ_dọn_sạch_và_mở_lại_được() -> TestResult {
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let lost = shell(&supervisor, &folder)?;
    let pid = lost.process_id()?;
    let host = supervisor.host_process().ok_or("no host")?;
    Command::new("/bin/kill")
        .args(["-KILL", &host.to_string()])
        .status()?;
    wait_until("guard stopped the shell", || !is_running(pid));
    let error = lost
        .try_exit_status()
        .err()
        .ok_or("a lost terminal has no status")?;
    assert!(error.to_string().contains("session host"), "{error}");
    assert!(lost.next_output(WAIT).is_err());
    assert!(lost.output_copy().is_err() && lost.discarded_bytes().is_err());
    supervisor.close(lost.id())?;
    let next = shell(&supervisor, &folder)?;
    next.write_all(b"echo again-''ready\n")?;
    next.read_until(b"again-ready", WAIT)?;
    assert_ne!(supervisor.host_process(), Some(host));
    Ok(())
}

#[test]
fn desk_hết_descriptor_thử_nghiệm() -> TestResult {
    let Ok(mode) = std::env::var("FLOW_TERMINAL_RUNS_OUT_OF_FILES") else {
        return Ok(());
    };
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let terminal = shell(&supervisor, &folder)?;
    let host = supervisor.host_process().ok_or("no host")?;
    let pid = terminal.process_id()?;
    terminal.write_all(b"stty -echo; echo start-''reading; exec cat\n")?;
    terminal.read_until(b"start-reading", WAIT)?;
    let reading = terminal.clone();
    let reader = thread::spawn(move || reading.next_output(Duration::from_secs(4)));
    thread::sleep(Duration::from_millis(200));
    let mut files = Vec::new();
    loop {
        match std::fs::File::open("/dev/null") {
            Ok(file) => files.push(file),
            Err(error) => {
                assert_eq!(error.raw_os_error(), Some(nix::errno::Errno::EMFILE as i32));
                break;
            }
        }
    }
    assert!(!files.is_empty());
    let (done, responses) = std::sync::mpsc::channel();
    let count = 8;
    let start = std::sync::Arc::new(std::sync::Barrier::new(count + 1));
    for _ in 0..count {
        let (ready, session, send) = (start.clone(), terminal.clone(), done.clone());
        thread::spawn(move || {
            ready.wait();
            send.send(session.try_exit_status()).unwrap();
        });
    }
    drop(done);
    start.wait();
    let waiting = Instant::now();
    assert!(matches!(
        responses.recv_timeout(Duration::from_millis(1200)),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
    ));
    let released = Instant::now();
    let leaving = mode == "leave";
    if leaving {
        supervisor.leave()?;
    } else {
        files.clear();
    }
    for _ in 0..count {
        let answer = responses.recv_timeout(WAIT.saturating_sub(released.elapsed()))?;
        if leaving {
            assert!(
                answer
                    .unwrap_err()
                    .to_string()
                    .contains("no longer running")
            );
        } else {
            assert!(answer?.is_none());
        }
    }
    println!(
        "mode={mode} requests={count} hold_ms={} elapsed_ms={}",
        released.duration_since(waiting).as_millis(),
        released.elapsed().as_millis()
    );
    drop(files);
    reader.join().map_err(|_| "the reader failed")??;
    let next = if leaving {
        let adopted = supervisor.adopt()?;
        adopted
            .terminals
            .into_iter()
            .find(|(item, _)| item.id() == terminal.id())
            .ok_or("missing session")?
            .0
    } else {
        terminal
    };
    assert_eq!(supervisor.host_process(), Some(host));
    assert_eq!(next.process_id()?, pid);
    next.write_all(b"still-here\n")?;
    next.read_until(b"still-here", WAIT)?;
    shell(&supervisor, &folder)?;
    assert_eq!(supervisor.host_process(), Some(host));
    Ok(())
}

#[test]
fn desk_hết_descriptor_một_lúc_thì_chờ_chứ_không_bỏ_phiên_đang_chạy() -> TestResult {
    under_pressure("recover")
}

#[test]
fn rời_desk_khi_hết_descriptor_thì_huỷ_lượt_chờ_nhưng_phiên_vẫn_nối_lại_được() -> TestResult {
    under_pressure("leave")
}

fn under_pressure(mode: &str) -> TestResult {
    let ended = Command::new("/bin/sh")
        .args(["-c", "ulimit -n 64 || exit 1; exec \"$0\" \"$@\""])
        .arg(std::env::current_exe()?)
        .args(["--exact", "desk_hết_descriptor_thử_nghiệm", "--nocapture"])
        .env("FLOW_TERMINAL_RUNS_OUT_OF_FILES", mode)
        .stdin(std::process::Stdio::null())
        .status()?;
    assert!(ended.success(), "{ended}");
    Ok(())
}

#[test]
fn desk_có_nhiều_terminal_thử_nghiệm() -> TestResult {
    if std::env::var("FLOW_TERMINAL_HAS_MANY").is_err() {
        return Ok(());
    }
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let terminals = (0..70)
        .map(|_| shell(&supervisor, &folder))
        .collect::<Result<Vec<_>, _>>()?;
    let readers: Vec<_> = terminals
        .iter()
        .cloned()
        .map(|terminal| {
            thread::spawn(move || {
                let started = Instant::now();
                while started.elapsed() < Duration::from_secs(1) {
                    terminal.next_output(Duration::from_millis(200))?;
                }
                Ok::<_, flow_terminal::TerminalError>(())
            })
        })
        .collect();
    thread::sleep(Duration::from_millis(300));
    for terminal in &terminals {
        assert!(terminal.try_exit_status()?.is_none());
    }
    for reader in readers {
        reader.join().map_err(|_| "a reader failed")??;
    }
    assert!(sockets(folder.path()).len() > 1);
    supervisor.close_all()?;
    Ok(())
}

#[test]
fn nhiều_terminal_hơn_một_tiến_trình_giữ_được_thì_mở_thêm_tiến_trình() -> TestResult {
    let ended = Command::new("/bin/sh")
        .args(["-c", "ulimit -n 256; exec \"$0\" \"$@\""])
        .arg(std::env::current_exe()?)
        .args([
            "--exact",
            "desk_có_nhiều_terminal_thử_nghiệm",
            "--nocapture",
        ])
        .env("FLOW_TERMINAL_HAS_MANY", "1")
        .stdin(std::process::Stdio::null())
        .status()?;
    assert!(ended.success(), "{ended}");
    Ok(())
}

#[test]
fn hỏi_trước_khi_mở_thì_terminal_vào_đúng_tiến_trình_đã_hỏi() -> TestResult {
    let folder = tempdir()?;
    let supervisor = hosted(folder.path())?;
    let process = |answer: serde_json::Value| answer["process"].as_u64();
    let first = reserve_id();
    let prepared = process(supervisor.ask_host_for(first, serde_json::Value::Null)?);
    let others = (0..45)
        .map(|_| shell(&supervisor, &folder))
        .collect::<Result<Vec<_>, _>>()?;
    let config = TerminalConfig::new(folder.path()).shell("/bin/sh");
    supervisor.open(config.reserved(first))?;
    assert_eq!(
        process(supervisor.ask_host_of(first, serde_json::Value::Null)?),
        prepared
    );
    assert_eq!(sockets(folder.path()).len(), 2);
    others[0].close()?;
    let next = shell(&supervisor, &folder)?;
    assert_eq!(
        process(supervisor.ask_host_of(next.id(), serde_json::Value::Null)?),
        prepared
    );
    supervisor.close(first)?;
    assert_eq!(
        process(supervisor.ask_host_of(first, serde_json::Value::Null)?),
        prepared
    );
    assert!(
        supervisor
            .ask_host_of(reserve_id(), serde_json::Value::Null)
            .is_err()
    );
    supervisor.close_all()?;
    Ok(())
}

#[test]
fn desk_khác_nhận_mất_tiến_trình_vừa_khởi_chạy_thì_khởi_chạy_tiến_trình_khác() -> TestResult {
    let folder = tempdir()?;
    let taken = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let others = std::sync::Arc::clone(&taken);
    let supervisor = Supervisor::hosted_by(folder.path().join("hosts"), move |socket| {
        let host = helper("tiến_trình_giữ_phiên_thử_nghiệm", "FLOW_TERMINAL_IS_HOST")?
            .env("FLOW_SESSION_HOST_SOCKET", socket)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .spawn()?;
        let mut others = others.lock().unwrap_or_else(|error| error.into_inner());
        if others.is_empty() {
            wait_until("host ready", || socket.exists());
            let mut other = UnixStream::connect(socket)?;
            ask(&mut other, r#"{"do":"claim","version":1}"#)?;
            others.push(other);
        }
        Ok(Box::new(host))
    });
    let terminal = shell(&supervisor, &folder)?;
    terminal.write_all(b"echo mine-''too\n")?;
    terminal.read_until(b"mine-too", WAIT)?;
    assert_eq!(sockets(folder.path()).len(), 2);
    Ok(())
}

#[test]
fn hai_tiến_trình_có_terminal_trùng_mã_thì_báo_ra_chứ_không_đè_lặng_lẽ() -> TestResult {
    let folder = tempdir()?;
    let id = reserve_id();
    let desks = [hosted(folder.path())?, hosted(folder.path())?];
    for desk in &desks {
        desk.open(
            TerminalConfig::new(folder.path())
                .shell("/bin/sh")
                .reserved(id),
        )?;
    }
    for desk in &desks {
        desk.leave()?;
    }
    let next = hosted(folder.path())?;
    let adopted = next.adopt()?;
    assert_eq!(adopted.terminals.len(), 1);
    let [failure] = &adopted.failures[..] else {
        return Err("the second terminal was dropped silently".into());
    };
    assert!(failure.to_string().contains(&id.to_string()), "{failure}");
    next.close_all()?;
    Ok(())
}

#[test]
fn không_chạy_được_tiến_trình_giữ_phiên_thì_nêu_nguyên_nhân() -> TestResult {
    let folder = tempdir()?;
    let long = Supervisor::hosted(
        folder.path().join("x".repeat(100)),
        helper("tiến_trình_giữ_phiên_thử_nghiệm", "FLOW_TERMINAL_IS_HOST")?,
    );
    let error = shell(&long, &folder).err().ok_or("used too long a path")?;
    assert!(
        error.to_string().contains("cannot hold a socket"),
        "{error}"
    );
    for program in ["/does/not/exist", "/usr/bin/false"] {
        let supervisor = Supervisor::hosted(folder.path().join("hosts"), Command::new(program));
        let error = shell(&supervisor, &folder)
            .err()
            .ok_or("opened without a host")?;
        assert!(
            error
                .to_string()
                .contains("cannot start the terminal session host"),
            "{error}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "measures typing delay and throughput here and through the session host"]
fn đo_độ_trễ_gõ_và_thông_lượng_so_với_chạy_cùng_tiến_trình() -> TestResult {
    const BYTES: usize = 64 * 1024 * 1024;
    let folder = tempdir()?;
    for (name, supervisor) in [
        ("here", Supervisor::new(2 * 1024 * 1024)),
        ("hosted", hosted(folder.path())?),
    ] {
        let echo = supervisor.open(TerminalConfig::new(folder.path()).program(
            "/bin/sh",
            &["-c".into(), "stty raw -echo; echo ready; exec cat".into()],
        ))?;
        echo.read_until(b"ready", WAIT)?;
        echo.read_output(Duration::from_millis(50))?;
        let mut delays = Vec::new();
        for _ in 0..2000 {
            let typed = Instant::now();
            echo.write_all(b"x")?;
            while echo.next_output(WAIT)?.ok_or("ended")?.is_empty() {}
            delays.push(typed.elapsed());
        }
        delays.sort();
        let flood = supervisor.open(TerminalConfig::new(folder.path()).program(
            "/bin/sh",
            &[
                "-c".into(),
                format!("head -c {BYTES} /dev/zero; echo end; read _"),
            ],
        ))?;
        let started = Instant::now();
        let mut received = 0;
        while received as u64 + flood.discarded_bytes()? < BYTES as u64 {
            received += flood.next_output(WAIT)?.ok_or("ended")?.len();
        }
        let speed = BYTES as f64 / started.elapsed().as_secs_f64() / 1024.0 / 1024.0;
        println!(
            "{name}: typing p50 {:?} p95 {:?} p99 {:?}; {speed:.0} MiB/s, {} bytes dropped",
            delays[1000],
            delays[1900],
            delays[1980],
            flood.discarded_bytes()?
        );
    }
    Ok(())
}

#[test]
fn tiếp_quản_giữa_lúc_nhận_tin_thì_từ_chối_ghi_dừng_và_đóng_của_desk_cũ() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let id = shell(&desk, &folder)?.id();
    let socket = &sockets(folder.path())[0];
    let mut pending = Vec::new();
    for action in ["write", "stop", "close"] {
        let mut old = UnixStream::connect(socket)?;
        old.set_read_timeout(Some(WAIT))?;
        assert!(ask(&mut old, r#"{"do":"list"}"#)?.contains("value"));
        begin(&mut old, &format!(r#"{{"do":"{action}","id":{id}}}"#), 1)?;
        pending.push(old);
    }
    desk.leave()?;
    let next = hosted(folder.path())?;
    let adopted = next.adopt()?;
    let (terminal, _) = &adopted.terminals[0];
    assert_eq!(terminal.id(), id);
    for mut old in pending {
        old.write_all(b"x")?;
        let reply = response(&mut old)?;
        assert!(reply.contains("another FLOW Desk took over"), "{reply}");
    }
    terminal.write_all(b"echo still-''here\n")?;
    terminal.read_until(b"still-here", WAIT)?;
    Ok(())
}

#[test]
fn tiếp_quản_khi_pty_đầy_vẫn_để_lượt_ghi_đã_nhận_chạy_xong() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let terminal = shell(&desk, &folder)?;
    terminal.write_all(b"stty raw -echo; echo start-''reading; dd bs=1 count=1 of=first 2>/dev/null; i=0; while [ ! -e resume ] && [ $i -lt 500 ]; do sleep .02; i=$((i+1)); done; cat > remainder\n")?;
    terminal.read_until(b"start-reading", WAIT)?;
    let mut old = UnixStream::connect(&sockets(folder.path())[0])?;
    old.set_read_timeout(Some(WAIT))?;
    let header = format!(r#"{{"do":"write","id":{}}}"#, terminal.id());
    let bytes = vec![b'a'; CAPACITY * 4];
    begin(&mut old, &header, bytes.len() as u32)?;
    old.write_all(&bytes)?;
    wait_until("first byte", || {
        std::fs::metadata(folder.path().join("first")).is_ok_and(|m| m.len() == 1)
    });
    desk.leave()?;
    let next = hosted(folder.path())?;
    let adopted = next.adopt()?;
    let (current, _) = &adopted.terminals[0];
    assert_eq!(current.id(), terminal.id());
    old.set_nonblocking(true)?;
    assert_eq!(
        old.read(&mut [0]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    old.set_nonblocking(false)?;
    let mut fresh = UnixStream::connect(&sockets(folder.path())[0])?;
    fresh.set_read_timeout(Some(WAIT))?;
    begin(&mut fresh, &header, 1)?;
    fresh.write_all(b"b")?;
    std::fs::write(folder.path().join("resume"), [])?;
    let answer = response(&mut old)?;
    assert!(answer.contains("value"), "{answer}");
    let answer = response(&mut fresh)?;
    assert!(answer.contains("value"), "{answer}");
    let rest = folder.path().join("remainder");
    wait_until("last byte", || {
        std::fs::metadata(&rest).is_ok_and(|m| m.len() >= bytes.len() as u64)
    });
    let mut expected = bytes;
    *expected.last_mut().unwrap() = b'b';
    assert!(std::fs::read(rest)? == expected);
    Ok(())
}

#[test]
fn desk_cũ_đang_chờ_đầu_ra_lâu_thì_desk_sau_vẫn_nhận_được_phiên_ngay() -> TestResult {
    let folder = tempdir()?;
    let desk = hosted(folder.path())?;
    let terminal = shell(&desk, &folder)?;
    terminal.write_all(b"stty -echo; echo start-''waiting; exec cat\n")?;
    terminal.read_until(b"start-waiting", WAIT)?;
    let id = terminal.id();
    let waiting = thread::spawn(move || while terminal.next_output(WAIT).is_ok() {});
    thread::sleep(Duration::from_millis(200));
    desk.leave()?;
    let next = hosted(folder.path())?;
    let begun = Instant::now();
    let adopted = next.adopt()?;
    let took = begun.elapsed();
    assert!(adopted.failures.is_empty(), "{:?}", adopted.failures);
    assert_eq!(adopted.terminals[0].0.id(), id);
    assert!(took < Duration::from_secs(2), "{took:?}");
    waiting.join().map_err(|_| "the reader failed")?;
    Ok(())
}
