use crate::{TerminalError, retain_first_error};
use nix::errno::Errno;
use nix::sys::signal::{Signal, kill, killpg};
use nix::unistd::{Pid, getsid};
use std::collections::HashMap;
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

pub(crate) const SESSION_VARIABLE: &str = "FLOW_TERMINAL_SESSION";
const SIGNAL_GRACE: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ProcessIdentity {
    pid: u32,
    parent_pid: u32,
    process_group: u32,
    start_time: String,
}

impl ProcessIdentity {
    fn is_same_process(&self, other: &Self) -> bool {
        self.pid == other.pid && self.start_time == other.start_time
    }
}

pub(crate) struct ProcessTree {
    leader: u32,
    token: String,
    members: Vec<ProcessIdentity>,
    detached: Vec<ProcessIdentity>,
}

impl ProcessTree {
    pub(crate) fn new(leader: u32, token: impl Into<String>) -> Self {
        Self {
            leader,
            token: token.into(),
            members: Vec::new(),
            detached: Vec::new(),
        }
    }

    pub(crate) fn observe(&mut self, processes: &[ProcessIdentity]) {
        self.follow(processes, &[]);
    }

    fn follow(&mut self, processes: &[ProcessIdentity], tagged: &[u32]) {
        let is_followed = |process: &ProcessIdentity| {
            let session = session_of(process.pid);
            session == Some(self.leader)
                || tagged.contains(&process.pid)
                || self
                    .detached
                    .iter()
                    .any(|known| known.is_same_process(process) || session == Some(known.pid))
        };
        let mut known = Vec::new();
        self.members.clear();
        let mut detached = Vec::new();
        for process in processes {
            if process.process_group == self.leader {
                known.push(process.pid);
                self.members.push(process.clone());
            } else if is_followed(process) {
                known.push(process.pid);
                detached.push(process.clone());
            }
        }
        loop {
            let children = processes
                .iter()
                .filter(|process| {
                    known.contains(&process.parent_pid) && !known.contains(&process.pid)
                })
                .cloned()
                .collect::<Vec<_>>();
            if children.is_empty() {
                break;
            }
            known.extend(children.iter().map(|process| process.pid));
            detached.extend(children);
        }
        self.detached = detached;
    }

    pub(crate) fn stop(&mut self) -> Result<(), TerminalError> {
        let mut failure = None;
        let tagged = tagged_processes(&self.token).unwrap_or_else(|error| {
            failure = Some(error.to_string());
            Vec::new()
        });
        for (step, signal) in [Signal::SIGHUP, Signal::SIGTERM, Signal::SIGKILL]
            .into_iter()
            .enumerate()
        {
            if step > 0 {
                thread::sleep(SIGNAL_GRACE);
            }
            match process_snapshot() {
                Ok(processes) if step == 0 => self.follow(&processes, &tagged),
                Ok(processes) => self.observe(&processes),
                Err(error) => {
                    retain_first_error(&mut failure, Err(error));
                    retain_first_error(&mut failure, signal_group(self.leader, signal));
                    continue;
                }
            }
            if self.members.is_empty() && self.detached.is_empty() {
                break;
            }
            if !self.members.is_empty() {
                retain_first_error(&mut failure, self.signal_members(signal));
            }
            for process in &self.detached {
                retain_first_error(&mut failure, signal_process(process, signal));
            }
        }
        failure.map_or(Ok(()), |message| Err(TerminalError(message)))
    }

    fn signal_members(&self, signal: Signal) -> Result<(), TerminalError> {
        match killpg(Pid::from_raw(self.leader as i32), signal) {
            Err(Errno::EPERM) => self
                .members
                .iter()
                .try_for_each(|process| signal_process(process, signal)),
            result => accept_missing(result),
        }
    }
}

type Scan<T> = Arc<OnceLock<Result<Arc<T>, TerminalError>>>;

struct Scans<T> {
    pending: Mutex<Option<Scan<T>>>,
    running: Mutex<()>,
}

impl<T> Scans<T> {
    const fn new() -> Self {
        Self {
            pending: Mutex::new(None),
            running: Mutex::new(()),
        }
    }

    fn read(
        &self,
        scan: impl FnOnce() -> Result<T, TerminalError>,
    ) -> Result<Arc<T>, TerminalError> {
        let slot = self
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(Scan::default)
            .clone();
        slot.get_or_init(|| {
            let _running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
            self.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            scan().map(Arc::new)
        })
        .clone()
    }
}

pub(crate) fn process_snapshot() -> Result<Arc<Vec<ProcessIdentity>>, TerminalError> {
    static SNAPSHOTS: Scans<Vec<ProcessIdentity>> = Scans::new();
    SNAPSHOTS.read(read_processes)
}

fn read_processes() -> Result<Vec<ProcessIdentity>, TerminalError> {
    let output = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,pgid=,lstart="])
        .output()?;
    if !output.status.success() {
        return Err(TerminalError(
            "could not inspect terminal process tree".into(),
        ));
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| {
            let mut fields = line.split_whitespace();
            let pid = parse_process_field(fields.next(), "pid")?;
            let parent_pid = parse_process_field(fields.next(), "parent pid")?;
            let process_group = parse_process_field(fields.next(), "process group")?;
            let start_time = fields.collect::<Vec<_>>().join(" ");
            if start_time.is_empty() {
                return Err(TerminalError("could not inspect process start time".into()));
            }
            Ok(ProcessIdentity {
                pid,
                parent_pid,
                process_group,
                start_time,
            })
        })
        .collect()
}

pub(crate) fn process_name(pid: u32) -> Result<Option<String>, TerminalError> {
    let output = Command::new("/bin/ps")
        .args(["-o", "comm=", "-p", &pid.to_string()])
        .output()?;
    Ok(program_of(&String::from_utf8_lossy(&output.stdout)))
}

fn program_of(command: &str) -> Option<String> {
    let command = command.trim().trim_start_matches('-');
    let program = if command.starts_with('/') {
        command.rsplit('/').next()
    } else {
        command
            .split_whitespace()
            .next()
            .and_then(|word| word.rsplit('/').next())
    };
    program.filter(|name| !name.is_empty()).map(str::to_owned)
}

fn tagged_processes(token: &str) -> Result<Vec<u32>, TerminalError> {
    if !cfg!(target_os = "macos") {
        return Ok(Vec::new());
    }
    static TAGS: Scans<SessionTags> = Scans::new();
    TAGS.read(read_tags)?
        .get(token)
        .cloned()
        .unwrap_or_else(|| Ok(Vec::new()))
}

type SessionTags = HashMap<String, Result<Vec<u32>, TerminalError>>;

fn read_tags() -> Result<SessionTags, TerminalError> {
    let output = Command::new("/bin/ps")
        .args(["-axEww", "-o", "pid=,command="])
        .output()?;
    if !output.status.success() {
        return Err(TerminalError(
            "could not inspect the environment of terminal processes".into(),
        ));
    }
    Ok(parse_tags(&String::from_utf8_lossy(&output.stdout)))
}

fn parse_tags(output: &str) -> SessionTags {
    let prefix = format!("{SESSION_VARIABLE}=");
    let mut tags = SessionTags::new();
    for line in output.lines() {
        let mut words = line.split_whitespace();
        let field = words.next();
        for token in words.filter_map(|word| word.strip_prefix(&prefix)) {
            let entry = tags
                .entry(token.to_owned())
                .or_insert_with(|| Ok(Vec::new()));
            match (entry.as_mut(), parse_process_field(field, "pid")) {
                (Ok(pids), Ok(pid)) if pids.last() != Some(&pid) => pids.push(pid),
                (Ok(_), Err(error)) => *entry = Err(error),
                _ => {}
            }
        }
    }
    tags
}

pub(crate) fn parse_process_field(value: Option<&str>, name: &str) -> Result<u32, TerminalError> {
    value
        .ok_or_else(|| TerminalError(format!("could not inspect process {name}")))?
        .parse()
        .map_err(|_| TerminalError(format!("could not parse process {name}")))
}

pub fn belongs_to_terminal(leader: u32, peer: u32) -> bool {
    if leader <= 1 || peer <= 1 || session_of(leader) != Some(leader) {
        return false;
    }
    if session_of(peer) == Some(leader) {
        return true;
    }
    let Ok(processes) = process_snapshot() else {
        return false;
    };
    let mut current = peer;
    for _ in 0..64 {
        let Some(process) = processes.iter().find(|p| p.pid == current) else {
            return false;
        };
        current = process.parent_pid;
        if current == leader {
            return true;
        }
        if current <= 1 {
            return false;
        }
    }
    false
}

fn session_of(pid: u32) -> Option<u32> {
    getsid(Some(Pid::from_raw(pid as i32)))
        .ok()
        .and_then(|session| u32::try_from(session.as_raw()).ok())
}

fn signal_group(leader: u32, signal: Signal) -> Result<(), TerminalError> {
    accept_missing(killpg(Pid::from_raw(leader as i32), signal))
}

fn signal_process(process: &ProcessIdentity, signal: Signal) -> Result<(), TerminalError> {
    accept_missing(kill(Pid::from_raw(process.pid as i32), signal))
}

fn accept_missing(result: Result<(), Errno>) -> Result<(), TerminalError> {
    match result {
        Ok(()) | Err(Errno::ESRCH) => Ok(()),
        Err(error) => Err(TerminalError(format!(
            "could not signal a terminal process: {error}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn các_yêu_cầu_chờ_dùng_chung_lượt_sau_khi_lượt_đang_chạy_kết_thúc() {
        let scans = Scans::new();
        let (started, wait) = std::sync::mpsc::channel();
        let (release, finish) = std::sync::mpsc::channel();
        thread::scope(|scope| {
            let first = scope.spawn(|| {
                scans.read(move || {
                    started.send(()).unwrap();
                    finish.recv_timeout(Duration::from_secs(5)).unwrap();
                    Ok(1)
                })
            });
            wait.recv_timeout(Duration::from_secs(5)).unwrap();
            let a = scope.spawn(|| scans.read(|| Ok(2)));
            let b = scope.spawn(|| scans.read(|| Ok(2)));
            let deadline = Instant::now() + Duration::from_secs(3);
            while !scans
                .pending
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|slot| Arc::strong_count(slot) == 3)
            {
                assert!(Instant::now() < deadline);
                thread::yield_now();
            }
            release.send(()).unwrap();
            assert_eq!(*first.join().unwrap().unwrap(), 1);
            let next = a.join().unwrap().unwrap();
            assert_eq!(*next, 2);
            assert!(Arc::ptr_eq(&next, &b.join().unwrap().unwrap()));
        });
        assert!(scans.read(|| Err(TerminalError("failed".into()))).is_err());
        assert_eq!(*scans.read(|| Ok(3)).unwrap(), 3);
    }

    #[test]
    fn pid_hỏng_không_làm_mất_kết_quả_của_phiên_khác() {
        let tags =
            parse_tags("bad cmd FLOW_TERMINAL_SESSION=7-1\n13 cmd FLOW_TERMINAL_SESSION=7-10");
        assert!(tags["7-1"].is_err());
        assert_eq!(tags["7-10"].as_deref().unwrap(), [13]);
    }

    #[test]
    fn chỉ_lấy_pid_của_đúng_thẻ_phiên_và_không_lặp() {
        let tags = parse_tags(
            "12 cmd FLOW_TERMINAL_SESSION=7-1 FLOW_TERMINAL_SESSION=7-1\n13 cmd FLOW_TERMINAL_SESSION=7-10\n14 cmd OTHER_FLOW_TERMINAL_SESSION=7-1\n15 cmd FLOW_TERMINAL_SESSION=7-1",
        );
        assert_eq!(tags.len(), 2);
        assert_eq!(tags["7-1"].as_deref().unwrap(), [12, 15]);
        assert_eq!(tags["7-10"].as_deref().unwrap(), [13]);
    }

    #[test]
    fn tên_chương_trình_bỏ_đường_dẫn_dấu_shell_đăng_nhập_và_tham_số() {
        for (command, name) in [
            ("-zsh\n", "zsh"),
            ("/bin/zsh\n", "zsh"),
            ("npm run dev\n", "npm"),
            ("target/debug/flow-local\n", "flow-local"),
            ("/Applications/My App/Code Helper\n", "Code Helper"),
        ] {
            assert_eq!(program_of(command).as_deref(), Some(name));
        }
        assert_eq!(program_of("\n"), None);
    }
}
