#![expect(clippy::unwrap_used)]

use flow_terminal::{Supervisor, TerminalConfig, guard_sessions, host_sessions};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{BufReader, Write, stdin};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const ROLE: &str = "FLOW_TERMINAL_LOAD_ROLE";
const FOLDER: &str = "FLOW_TERMINAL_LOAD_FOLDER";
const DESKS: usize = 6;
const LASTS: Duration = Duration::from_secs(30);
const WAIT: Duration = Duration::from_secs(20);
const TERMINALS_OF_A_DESK: usize = 8;
const ECHO: &str = r#"stty -echo; while IFS= read -r line; do echo "$line" >>"$LINES_FOLDER/$$"; echo "got $line."; done"#;

#[test]
fn vai_phụ_của_phép_thử_tải() {
    match std::env::var(ROLE).as_deref() {
        Ok("host") => {
            let supervisor = Supervisor::new(256 * 1024).guarded_by(role("guard"));
            host_sessions(supervisor, |_, request| Ok(request)).unwrap();
        }
        Ok("guard") => guard_sessions(BufReader::new(stdin())).unwrap(),
        Ok("desk") => live_as_a_desk(&PathBuf::from(std::env::var_os(FOLDER).unwrap())),
        _ => {}
    }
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

fn random(below: u64) -> u64 {
    RandomState::new().hash_one(0) % below
}

fn live_as_a_desk(folder: &Path) {
    let me = std::process::id();
    let desk = hosted(folder);
    let adopted = desk.adopt().unwrap();
    for failure in &adopted.failures {
        note(folder, "failures", &format!("adopt: {failure}"));
    }
    let mut terminals: Vec<_> = adopted.terminals.into_iter().map(|(own, _)| own).collect();
    let ends = Instant::now() + Duration::from_millis(400 + random(1500));
    let mut sent = 0;
    while Instant::now() < ends {
        if terminals.len() < 3 || (terminals.len() < TERMINALS_OF_A_DESK && random(4) == 0) {
            let config = TerminalConfig::new(folder)
                .program("/bin/sh", &["-c".into(), ECHO.into()])
                .environment("LINES_FOLDER", folder.join("lines").to_string_lossy());
            match desk.open(config) {
                Ok(terminal) => {
                    note(folder, "opened", &terminal.id().to_string());
                    terminals.push(terminal);
                }
                Err(error) => note(folder, "failures", &format!("open: {error}")),
            }
        }
        if terminals.is_empty() {
            continue;
        }
        let terminal = &terminals[random(terminals.len() as u64) as usize];
        sent += 1;
        let line = format!("{me}-{sent}");
        let typed = Instant::now();
        let answered = terminal
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|()| terminal.read_until(format!("got {line}.").as_bytes(), WAIT))
            .and_then(|_| terminal.process_id());
        match answered {
            Ok(process) => {
                let took = typed.elapsed().as_micros();
                note(folder, "answered", &format!("{process} {line} {took}"));
            }
            Err(error) => note(folder, "failures", &format!("line {line}: {error}")),
        }
    }
    if random(2) == 0 {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &me.to_string()])
            .status();
    }
    desk.leave().unwrap();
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
    let mut desks: Vec<_> = (0..DESKS).map(|_| start_a_desk(&folder)).collect();
    let mut lives = desks.len();
    let ends = Instant::now() + LASTS;
    while Instant::now() < ends {
        for desk in &mut desks {
            if let Some(status) = desk.try_wait().unwrap() {
                assert!(status.success() || status.code().is_none(), "{status}");
                *desk = start_a_desk(&folder);
                lives += 1;
            }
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
    let lost: Vec<_> = opened.iter().filter(|id| !kept.contains(*id)).collect();
    assert!(lost.is_empty(), "lost terminals {lost:?}");
    assert_eq!(adopted.terminals.len(), kept.len());

    let mut answered: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut delays = Vec::new();
    for entry in lines(&folder.join("answered")) {
        let [process, line, took] = entry.split(' ').collect::<Vec<_>>()[..] else {
            panic!("cannot read {entry:?}");
        };
        answered
            .entry(process.into())
            .or_default()
            .push(line.into());
        delays.push(took.parse::<u64>().unwrap());
    }
    for (process, expected) in &answered {
        let written = lines(&folder.join("lines").join(process));
        let mut times: HashMap<&str, usize> = HashMap::new();
        for line in &written {
            *times.entry(line).or_default() += 1;
        }
        for line in expected {
            assert_eq!(times.get(line.as_str()), Some(&1), "line {line}");
        }
        assert_one_owner_at_a_time(&written);
    }
    delays.sort_unstable();
    let at = |percent: usize| delays[(delays.len() - 1) * percent / 100];
    println!(
        "{lives} Desks, {} terminals, {} lines; answered in µs p50 {} p95 {} p99 {}",
        opened.len(),
        delays.len(),
        at(50),
        at(95),
        at(99)
    );
    last.close_all().unwrap();
    drop(last);
    let closing = Instant::now();
    while fs::read_dir(folder.join("hosts")).unwrap().count() > 0 {
        assert!(closing.elapsed() < WAIT, "a session host is still running");
        thread::sleep(Duration::from_millis(20));
    }
}
