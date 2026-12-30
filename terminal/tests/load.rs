#![expect(clippy::unwrap_used)]

use flow_terminal::{Supervisor, Terminal, TerminalConfig, guard_sessions, host_sessions};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{BufReader, Write, stdin};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

const ROLE: &str = "FLOW_TERMINAL_LOAD_ROLE";
const FOLDER: &str = "FLOW_TERMINAL_LOAD_FOLDER";
const DESKS_ASKED: &str = "FLOW_TERMINAL_LOAD_DESKS";
const SECONDS_ASKED: &str = "FLOW_TERMINAL_LOAD_SECONDS";
const ROUND: &str = "FLOW_TERMINAL_LOAD_ROUND";
const DESKS: u64 = 6;
const LASTS: u64 = 30;
const SAMPLES: u32 = 12;
const ROUNDS: usize = 10;
const WRITERS: usize = 4;
const WAIT: Duration = Duration::from_secs(20);
const TERMINALS_OF_A_DESK: usize = 8;
const MOST_TERMINALS: usize = 144;
const DESK_WAITS: Duration = Duration::from_millis(300);
const ECHO: &str = r#"stty -echo; while IFS= read -r line; do echo "$line" >>"$LINES_FILE"; echo "got $line."; done"#;

#[test]
fn vai_phụ_của_phép_thử_tải() {
    match std::env::var(ROLE).as_deref() {
        Ok("host") => {
            let supervisor = Supervisor::new(256 * 1024).guarded_by(role("guard"));
            host_sessions(supervisor, |_, request| Ok(request)).unwrap();
        }
        Ok("guard") => guard_sessions(BufReader::new(stdin())).unwrap(),
        Ok("desk") => live_as_a_desk(&folder_given()),
        Ok("squeezed") => live_without_files(&folder_given()),
        _ => {}
    }
}

fn folder_given() -> PathBuf {
    PathBuf::from(std::env::var_os(FOLDER).unwrap())
}

fn asked(name: &str, usual: u64) -> u64 {
    std::env::var(name).map_or(usual, |value| value.parse().unwrap())
}

fn role(name: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "vai_phụ_của_phép_thử_tải", "--nocapture"])
        .env(ROLE, name);
    command
}

fn hosted(folder: &Path) -> Supervisor {
    Supervisor::hosted(folder.join("hosts"), role("host"))
}

fn note(folder: &Path, name: &str, line: &str) {
    let mut file = OpenOptions::new()
        .append(true)
        .create(true)
        .open(folder.join(name))
        .unwrap();
    file.write_all(format!("{line}\n").as_bytes()).unwrap();
}

fn lines(path: &Path) -> Vec<String> {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

fn running(folder: &Path) -> usize {
    let closed = lines(&folder.join("closed")).len();
    lines(&folder.join("opened")).len().saturating_sub(closed)
}

fn random(below: u64) -> u64 {
    RandomState::new().hash_one(0) % below
}

fn live_as_a_desk(folder: &Path) {
    let me = unique_name();
    let desk = hosted(folder);
    let begun = Instant::now();
    let adopted = desk.adopt().unwrap();
    if !adopted.terminals.is_empty() {
        note(folder, "adopted", &begun.elapsed().as_micros().to_string());
    }
    for failure in &adopted.failures {
        note(folder, "failures", &format!("adopt: {failure}"));
    }
    let mut terminals = adopted.terminals;
    let ends = Instant::now() + Duration::from_millis(400 + random(1500));
    let mut sent = 0;
    while Instant::now() < ends {
        let wants =
            terminals.len() < 3 || (terminals.len() < TERMINALS_OF_A_DESK && random(4) == 0);
        if wants && running(folder) < MOST_TERMINALS {
            let name = unique_name();
            match desk.open(echo_in(folder, &name)) {
                Ok(terminal) => {
                    note(folder, "opened", &terminal.id().to_string());
                    terminals.push((terminal, name.into()));
                }
                Err(error) => note(folder, "failures", &format!("open: {error}")),
            }
        }
        if terminals.is_empty() {
            thread::sleep(Duration::from_millis(10));
            continue;
        }
        let chosen = random(terminals.len() as u64) as usize;
        if random(200) == 0 {
            let (closing, _) = terminals.swap_remove(chosen);
            note(folder, "closed", &closing.id().to_string());
            if let Err(error) = desk.close(closing.id()) {
                note(folder, "failures", &format!("close: {error}"));
            }
            continue;
        }
        let (terminal, name) = &terminals[chosen];
        sent += 1;
        let line = format!("{me}-{sent}");
        let typed = Instant::now();
        let answered = terminal
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|()| terminal.read_until(format!("got {line}.").as_bytes(), WAIT));
        match answered {
            Ok(_) => {
                let name = name.as_str().unwrap();
                let took = typed.elapsed().as_micros();
                note(folder, "answered", &format!("{name} {line} {took}"));
            }
            Err(error) => note(folder, "failures", &format!("line {line}: {error}")),
        }
    }
    if random(2) == 0 {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &std::process::id().to_string()])
            .status();
    }
    let waiting = terminals.pop().map(|(terminal, _)| {
        thread::spawn(move || {
            while terminal.next_output(DESK_WAITS).is_ok() {}
            Instant::now()
        })
    });
    thread::sleep(Duration::from_millis(50));
    let left = Instant::now();
    desk.leave().unwrap();
    if let Some(waiting) = waiting {
        let took = waiting.join().unwrap().duration_since(left);
        note(folder, "cancelled", &took.as_micros().to_string());
    }
}

fn adopt_one(desk: &Supervisor) -> Terminal {
    let deadline = Instant::now() + WAIT;
    loop {
        let adopted = desk.adopt().unwrap();
        assert!(adopted.failures.is_empty(), "{:?}", adopted.failures);
        if let Some((terminal, _)) = adopted.terminals.into_iter().next() {
            return terminal;
        }
        assert!(Instant::now() < deadline, "nobody let go of the session");
        thread::sleep(Duration::from_millis(5));
    }
}

fn identity(desk: &Supervisor, terminal: &Terminal) -> String {
    let (shell, host) = (terminal.process_id().unwrap(), desk.host_process().unwrap());
    format!("{} {shell} {host}", terminal.id())
}

fn live_without_files(folder: &Path) {
    let round = asked(ROUND, 0);
    let desk = hosted(folder);
    let terminal = adopt_one(&desk);
    note(folder, &format!("took-{round}"), "");
    note(folder, "identities", &identity(&desk, &terminal));
    if round > 0 {
        terminal.rewind().unwrap();
        let last = format!("got {}-last.", round - 1);
        terminal.read_until(last.as_bytes(), WAIT).unwrap();
    }
    let say = |line: &str| {
        terminal.write_all(format!("{line}\n").as_bytes()).unwrap();
        let answer = format!("got {line}.");
        terminal.read_until(answer.as_bytes(), WAIT).unwrap();
    };
    say(&format!("{round}-first"));
    let reading = terminal.clone();
    let reader = thread::spawn(move || reading.next_output(WAIT));
    thread::sleep(Duration::from_millis(100));
    let mut files = Vec::new();
    while let Ok(file) = File::open("/dev/null") {
        files.push(file);
    }
    assert!(!files.is_empty());
    let (done, accepted) = channel();
    for writer in 0..WRITERS {
        let (terminal, done) = (terminal.clone(), done.clone());
        thread::spawn(move || {
            let line = format!("{round}-{writer}\n");
            done.send(terminal.write_all(line.as_bytes())).unwrap();
        });
    }
    let early = accepted.recv_timeout(Duration::from_millis(100));
    assert!(early.is_err(), "a line went out without a descriptor");
    drop(files);
    for _ in 0..WRITERS {
        accepted.recv_timeout(WAIT).unwrap().unwrap();
    }
    reader.join().unwrap().unwrap();
    say(&format!("{round}-last"));
    if round % 2 == 1 {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &std::process::id().to_string()])
            .status();
    }
    desk.leave().unwrap();
    note(folder, &format!("left-{round}"), "");
    wait_for(&folder.join(format!("took-{}", round + 1)));
    assert!(terminal.write_all(b"stale\n").is_err());
}

#[track_caller]
fn wait_for(path: &Path) {
    let deadline = Instant::now() + WAIT;
    while !path.exists() {
        assert!(Instant::now() < deadline, "{} is missing", path.display());
        thread::sleep(Duration::from_millis(5));
    }
}

fn stop_everything(last: Supervisor, folder: &Path) {
    last.close_all().unwrap();
    drop(last);
    let closing = Instant::now();
    while fs::read_dir(folder.join("hosts")).unwrap().count() > 0 {
        assert!(closing.elapsed() < WAIT, "a session host is still running");
        thread::sleep(Duration::from_millis(20));
    }
}

fn echo_in(folder: &Path, name: &str) -> TerminalConfig {
    let file = folder.join("lines").join(name);
    TerminalConfig::new(folder)
        .program("/bin/sh", &["-c".into(), ECHO.into()])
        .environment("LINES_FILE", file.to_string_lossy())
        .note(serde_json::json!(name))
}

fn unique_name() -> String {
    format!("{:x}", RandomState::new().hash_one(Instant::now()))
}

#[test]
fn desk_cạn_descriptor_thay_nhau_giữ_phiên_thì_không_mất_dòng_và_bản_cũ_không_ghi_được() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().canonicalize().unwrap();
    fs::create_dir(folder.join("lines")).unwrap();
    let first = hosted(&folder);
    let terminal = first
        .open(echo_in(&folder, "only").copying_last(4096))
        .unwrap();
    let session = identity(&first, &terminal);
    first.leave().unwrap();
    let mut leaving: Option<Child> = None;
    for round in 0..ROUNDS {
        let desk = role("squeezed");
        let mut desk = Command::new("/bin/sh")
            .args(["-c", "ulimit -n 64 || exit 1; exec \"$0\" \"$@\""])
            .arg(desk.get_program())
            .args(desk.get_args())
            .env(ROLE, "squeezed")
            .env(FOLDER, &folder)
            .env(ROUND, round.to_string())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        if let Some(mut old) = leaving.take() {
            assert!(old.wait().unwrap().success(), "round {round}");
        }
        if round % 2 == 1 {
            assert_eq!(desk.wait().unwrap().code(), None, "round {round}");
        } else {
            wait_for(&folder.join(format!("left-{round}")));
            leaving = Some(desk);
        }
    }

    let last = hosted(&folder);
    let kept = adopt_one(&last);
    assert_eq!(identity(&last, &kept), session);
    assert_eq!(lines(&folder.join("identities")), vec![session; ROUNDS]);
    let written = lines(&folder.join("lines").join("only"));
    let mut expected = Vec::new();
    for round in 0..ROUNDS {
        expected.push(format!("{round}-first"));
        expected.extend((0..WRITERS).map(|writer| format!("{round}-{writer}")));
        expected.push(format!("{round}-last"));
    }
    let mut ordered = written.clone();
    for part in ordered.chunks_mut(WRITERS + 2) {
        let end = part.len() - 1;
        part[1..end].sort_unstable();
    }
    assert_eq!(ordered, expected, "{written:?}");
    stop_everything(last, &folder);
}

fn percentiles(mut taken: Vec<u64>) -> String {
    taken.sort_unstable();
    let Some(longest) = taken.last() else {
        return "none".into();
    };
    let at = |percent: usize| taken[(taken.len() - 1) * percent / 100];
    format!(
        "n {} p50 {} p95 {} p99 {} max {longest}",
        taken.len(),
        at(50),
        at(95),
        at(99)
    )
}

fn micros(path: &Path) -> Vec<u64> {
    lines(path)
        .iter()
        .map(|line| line.parse().unwrap())
        .collect()
}

fn output(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn descriptors(process: u32) -> usize {
    if cfg!(target_os = "linux") {
        return fs::read_dir(format!("/proc/{process}/fd")).map_or(0, Iterator::count);
    }
    let process = process.to_string();
    let listed = output(
        "lsof",
        &["-nP", "-a", "-p", &process, "-d", "0-9999", "-Ff"],
    );
    listed.lines().filter(|line| line.starts_with('f')).count()
}

fn sample(folder: &Path, begun: Instant, desks: &[Child]) -> String {
    let program = std::env::current_exe().unwrap();
    let program = program.to_string_lossy();
    let listed = output("ps", &["-axww", "-o", "pid=,rss=,command="]);
    let (mut count, mut memory, mut largest, mut files, mut most) = (0, 0, 0, 0, 0);
    for line in listed.lines() {
        if !line.contains(&*program) || !line.contains("vai_phụ") {
            continue;
        }
        let mut fields = line.split_whitespace();
        let process: u32 = fields.next().unwrap().parse().unwrap();
        let resident: u64 = fields.next().unwrap().parse().unwrap();
        if desks.iter().any(|desk| desk.id() == process) {
            continue;
        }
        let open = descriptors(process);
        count += 1;
        memory += resident;
        largest = largest.max(resident);
        files += open;
        most = most.max(open);
    }
    format!(
        "{:>5} s: {} terminals, {count} hosts and guards, {memory} KiB (largest {largest}), {files} descriptors (most {most})",
        begun.elapsed().as_secs(),
        running(folder)
    )
}

fn start_a_desk(folder: &Path) -> Child {
    role("desk")
        .env(FOLDER, folder)
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

fn assert_one_owner_at_a_time(written: &[String]) {
    let mut owners: Vec<&str> = Vec::new();
    for line in written {
        let owner = line.split('-').next().unwrap();
        if owners.last() != Some(&owner) {
            assert!(!owners.contains(&owner), "{owner} wrote after a takeover");
            owners.push(owner);
        }
    }
}

#[test]
#[ignore = "starts and kills many Desks for half a minute"]
fn nhiều_desk_bị_buộc_dừng_và_tranh_nhau_thì_không_mất_dòng_hay_phiên_nào() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().canonicalize().unwrap();
    fs::create_dir(folder.join("lines")).unwrap();
    let count = asked(DESKS_ASKED, DESKS);
    let mut desks: Vec<_> = (0..count).map(|_| start_a_desk(&folder)).collect();
    let mut lives = desks.len();
    let begun = Instant::now();
    let lasts = Duration::from_secs(asked(SECONDS_ASKED, LASTS));
    let ends = begun + lasts;
    let mut next_sample = begun + lasts / SAMPLES;
    while Instant::now() < ends {
        for desk in &mut desks {
            if let Some(status) = desk.try_wait().unwrap() {
                assert!(status.success() || status.code().is_none(), "{status}");
                *desk = start_a_desk(&folder);
                lives += 1;
            }
        }
        if Instant::now() >= next_sample {
            println!("{}", sample(&folder, begun, &desks));
            next_sample += lasts / SAMPLES;
        }
        thread::sleep(Duration::from_millis(10));
    }
    for desk in &mut desks {
        desk.wait().unwrap();
    }

    let last = hosted(&folder);
    let adopted = last.adopt().unwrap();
    assert!(adopted.failures.is_empty(), "{:?}", adopted.failures);
    assert_eq!(lines(&folder.join("failures")), Vec::<String>::new());
    let kept: BTreeSet<String> = adopted
        .terminals
        .iter()
        .map(|(terminal, _)| terminal.id().to_string())
        .collect();
    let opened = lines(&folder.join("opened"));
    let closed: BTreeSet<String> = lines(&folder.join("closed")).into_iter().collect();
    assert!(closed.is_disjoint(&kept), "a closed terminal still runs");
    let lost: Vec<_> = opened
        .iter()
        .filter(|id| !kept.contains(*id) && !closed.contains(*id))
        .collect();
    assert!(lost.is_empty(), "lost terminals {lost:?}");
    assert_eq!(adopted.terminals.len(), kept.len());

    let mut answered: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut delays = Vec::new();
    for entry in lines(&folder.join("answered")) {
        let [name, line, took] = entry.split(' ').collect::<Vec<_>>()[..] else {
            panic!("cannot read {entry:?}");
        };
        answered.entry(name.into()).or_default().push(line.into());
        delays.push(took.parse::<u64>().unwrap());
    }
    for (name, expected) in &answered {
        let written = lines(&folder.join("lines").join(name));
        let mut times: HashMap<&str, usize> = HashMap::new();
        for line in &written {
            *times.entry(line).or_default() += 1;
        }
        for line in expected {
            assert_eq!(times.get(line.as_str()), Some(&1), "line {line}");
        }
        assert_one_owner_at_a_time(&written);
    }
    println!(
        "{lives} Desks of {count} at once, {} terminals opened, {} closed, {} kept",
        opened.len(),
        closed.len(),
        kept.len()
    );
    println!("answered in µs: {}", percentiles(delays));
    println!(
        "adopted in µs: {}",
        percentiles(micros(&folder.join("adopted")))
    );
    println!(
        "wait cancelled in µs: {}",
        percentiles(micros(&folder.join("cancelled")))
    );
    stop_everything(last, &folder);
}
