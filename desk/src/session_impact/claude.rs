use super::channel::{authenticate, peer, read_limit, send};
use super::{Failure, Listener, Member, SessionImpactRegistry, Target, snapshot};
use crate::agent_hooks::HookConfiguration;
use crate::impact::{MAX_BYTES, validate_target};
use crate::live_impact::{EditEvent, Phase};
use flow_local::agent_protocol::is_session_id;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use serde_json::{Value, json};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) struct ClaudeChannel {
    _stop: UnixStream,
    active: Arc<AtomicBool>,
}

fn timeout(socket: &UnixStream) -> io::Result<()> {
    socket.set_read_timeout(Some(TIMEOUT))?;
    socket.set_write_timeout(Some(TIMEOUT))
}

pub(crate) fn forward_claude(session: &str, payload: &Value) -> io::Result<()> {
    let Some(folder) = std::env::var_os("FLOW_CLAUDE_IMPACT").filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let Some(pid) = session
        .strip_prefix("claude:")
        .and_then(|s| s.split_once('-'))
        .and_then(|(pid, _)| pid.parse::<u32>().ok())
    else {
        return Ok(());
    };
    if !matches!(
        payload["hook_event_name"].as_str(),
        Some("PreToolUse" | "PostToolUse")
    ) {
        return Ok(());
    }
    let input = &payload["tool_input"];
    let mut fields = json!({"file_path":input["file_path"]});
    match payload["tool_name"].as_str() {
        Some("Edit") => {
            fields["old_string"] = input["old_string"].clone();
            fields["new_string"] = input["new_string"].clone();
            if let Some(all) = input.get("replace_all") {
                fields["replace_all"] = all.clone();
            }
        }
        Some("Write") => fields["content"] = input["content"].clone(),
        _ => return Ok(()),
    }
    let frame = json!({"hook_event_name":payload["hook_event_name"],"session_id":payload["session_id"],"tool_use_id":payload["tool_use_id"],"cwd":payload["cwd"],"tool_name":payload["tool_name"],"tool_input":fields});
    let mut socket = UnixStream::connect(Path::new(&folder).join("impact"))?;
    authenticate(&socket, pid)?;
    timeout(&socket)?;
    super::channel::send_limit(&mut socket, &(session, frame), MAX_BYTES)?;
    let result: Result<(), Failure> = read_limit(&mut socket, 256)?;
    result.map_err(|e| io::Error::other(format!("unverified Claude edit: {e:?}")))
}

impl ClaudeChannel {
    pub(crate) fn enabled() -> bool {
        std::env::current_exe()
            .is_ok_and(|exe| HookConfiguration::user(exe).status("claude").status == "installed")
    }

    pub(crate) fn active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    pub(crate) fn open(
        listener: Listener,
        registry: &SessionImpactRegistry,
        id: u64,
        root: &Path,
        pid: u32,
        key: String,
    ) -> io::Result<Self> {
        let member = registry.member(id, root)?;
        let (stop, shutdown) = UnixStream::pair()?;
        let active = Arc::new(AtomicBool::new(true));
        let alive = active.clone();
        std::thread::Builder::new()
            .name(format!("claude-impact-{id}"))
            .spawn(move || {
                let mut recorder = Recorder {
                    member,
                    pending: None,
                };
                if let Err(error) = recorder.serve(&listener, &shutdown, pid, &key, &alive) {
                    eprintln!("Claude impact channel stopped: {}", error.kind());
                }
                alive.store(false, Ordering::Release);
            })?;
        Ok(Self {
            _stop: stop,
            active,
        })
    }
}

impl Drop for ClaudeChannel {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
    }
}

struct Recorder {
    member: Member,
    pending: Option<(String, String)>,
}

impl Recorder {
    fn serve(
        &mut self,
        listener: &Listener,
        shutdown: &UnixStream,
        pid: u32,
        key: &str,
        active: &AtomicBool,
    ) -> io::Result<()> {
        let mut events = [
            PollFd::new(listener.socket.as_fd(), PollFlags::POLLIN),
            PollFd::new(shutdown.as_fd(), PollFlags::POLLIN),
        ];
        loop {
            match poll(&mut events, PollTimeout::NONE) {
                Err(nix::errno::Errno::EINTR) => continue,
                Err(e) => return Err(e.into()),
                Ok(_) => {}
            }
            if !active.load(Ordering::Acquire) || events[1].any().unwrap_or(true) {
                return Ok(());
            }
            let (mut socket, _) = listener.socket.accept()?;
            let Ok(client) = peer(&socket) else { continue };
            if !flow_terminal::belongs_to_terminal(pid, client) {
                continue;
            }
            timeout(&socket)?;
            let Ok((session, frame)) = read_limit::<(String, Value)>(&mut socket, MAX_BYTES) else {
                continue;
            };
            if session != key {
                continue;
            }
            if !active.load(Ordering::Acquire) || !ClaudeChannel::enabled() {
                active.store(false, Ordering::Release);
                send(&mut socket, &Err::<(), _>(Failure::Unverified))?;
                return Ok(());
            }
            let result = self.event(&frame);
            if let Err(error) = send(&mut socket, &result) {
                eprintln!("Claude impact reply failed: {}", error.kind());
            }
        }
    }

    fn event(&mut self, frame: &Value) -> Result<(), Failure> {
        let thread = frame["session_id"]
            .as_str()
            .filter(|id| is_session_id(id))
            .ok_or(Failure::Identity)?;
        let item = frame["tool_use_id"]
            .as_str()
            .filter(|s| crate::edit_event::valid_id(s))
            .ok_or(Failure::Identity)?;
        if self.member.thread.as_deref().is_some_and(|id| id != thread) {
            return Err(Failure::Identity);
        }
        if !matches!(frame["tool_name"].as_str(), Some("Edit" | "Write")) {
            return Err(Failure::Unsupported);
        }
        let start = match frame["hook_event_name"].as_str() {
            Some("PreToolUse") => true,
            Some("PostToolUse") => false,
            _ => return Err(Failure::Unsupported),
        };
        let root = &self.member.root;
        self.member.check_root()?;
        if frame["cwd"].as_str() != root.to_str() {
            return Err(Failure::Path);
        }
        let absolute = frame["tool_input"]["file_path"]
            .as_str()
            .ok_or(Failure::Path)?;
        let path = Path::new(absolute)
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .ok_or(Failure::Path)?;
        validate_target(Target { tree: 1, path })?;
        if root.join(path).to_str() != Some(absolute) {
            return Err(Failure::Path);
        }
        if !start
            && !self
                .pending
                .as_ref()
                .is_some_and(|(id, p)| id == item && p == path)
        {
            return Err(Failure::Incomplete);
        }

        let text = snapshot(root, path)?;
        self.member.check_root()?;
        let mut state = self
            .member
            .group
            .state
            .lock()
            .map_err(|_| Failure::Unverified)?;
        let session = self.member.session;
        if self.member.generation != state.generation {
            self.pending = None;
            if !start {
                return Err(Failure::Unverified);
            }
        }
        if start {
            if let Some((previous, previous_path)) = &self.pending {
                if previous == item {
                    return Err(Failure::Duplicate);
                }
                state.stream.abandon_tool(thread, previous)?;
                let overlap = previous_path == path;
                self.pending = None;
                state.revision += 1;
                eprintln!("Claude edit omitted: missing completion");
                if overlap {
                    return Err(Failure::Unverified);
                }
            }
            if state.stream.writing(absolute) {
                return Err(Failure::Unverified);
            }
            let known = state.stream.registered_paths(session).any(|p| p == path);
            if !known {
                state
                    .stream
                    .bind_snapshot(session, thread, 1, root, path, text.as_deref())?;
            } else if !state.stream.matches_snapshot(absolute, text.as_deref()) {
                return Err(Failure::Revision);
            }
            self.member.thread = Some(thread.into());
            self.member.generation = state.generation;
            let generation = state.generation;
            state.members.insert(session, Some(generation));
        }
        state.revision += 1;
        if start {
            state.stream.begin_claude(thread, item, frame)?;
            self.pending = Some((item.into(), path.into()));
            return Ok(());
        }
        let raw = serde_json::to_vec(frame).map_err(|_| Failure::Patch)?;
        let mut snapshot = Some(text);
        let result = state
            .stream
            .receive_claude_edit(thread, item, &raw, |tree, p| {
                if tree != 1 || p != path {
                    return Err(Failure::Identity);
                }
                snapshot.take().ok_or(Failure::Duplicate)
            })
            .and_then(|_| {
                state.stream.receive_event(
                    EditEvent::Turn {
                        thread,
                        turn: item,
                        phase: Phase::Finish,
                    },
                    |_, _| Err(Failure::Incomplete),
                )
            })
            .map(|_| ());
        if result.is_err() {
            state.reset();
        }
        self.pending = None;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn hai_phiên_giữ_đúng_dòng_khi_hook_khác_sai_dữ_liệu() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let file = root.join("a.txt");
        std::os::unix::fs::symlink(&file, root.join("link")).unwrap();
        fs::write(&file, "one\ntwo\n").unwrap();
        let registry = SessionImpactRegistry::default();
        let recorder = |session| Recorder {
            member: registry.member(session, &root).unwrap(),
            pending: None,
        };
        let mut a = recorder(1);
        let mut b = recorder(2);
        let mut event = json!({"session_id":"12345678-abcd-4321-aaaa-123456789abc","tool_use_id":"one","cwd":root,"hook_event_name":"PreToolUse","tool_name":"Edit","tool_input":{"file_path":file,"old_string":"one","new_string":"ONE"}});
        for path in [root.join("../x"), root.join(".env"), root.join("link")] {
            let mut bad = event.clone();
            bad["tool_input"]["file_path"] = json!(path);
            assert!(a.event(&bad).is_err());
        }
        a.event(&event).unwrap();
        fs::write(&file, "ONE\ntwo\n").unwrap();
        event["hook_event_name"] = json!("PostToolUse");
        a.event(&event).unwrap();
        event["session_id"] = json!("12345678-abcd-4321-aaaa-123456789abd");
        event["hook_event_name"] = json!("PreToolUse");
        assert!(a.event(&event).is_err());
        assert!(b.event(&event).is_err());
        event["tool_use_id"] = json!("two");
        event["tool_input"]["old_string"] = json!("two");
        event["tool_input"]["new_string"] = json!("TWO");
        b.event(&event).unwrap();
        fs::write(&file, "ONE\nTWO\n").unwrap();
        event["hook_event_name"] = json!("PostToolUse");
        b.event(&event).unwrap();
        assert_eq!(
            registry.diff(1, &root).unwrap().files[0].added,
            [(1, "ONE".into())]
        );
        assert_eq!(
            registry.diff(2, &root).unwrap().files[0].added,
            [(2, "TWO".into())]
        );
    }

    #[test]
    fn mất_lịch_sử_claude_được_báo_cho_mọi_phiên_và_tự_theo_dõi_lại_từ_lần_sửa_kế() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let file = root.join("a.txt");
        fs::write(&file, "one\ntwo\n").unwrap();
        let registry = SessionImpactRegistry::default();
        let recorder = |session| Recorder {
            member: registry.member(session, &root).unwrap(),
            pending: None,
        };
        let mut a = recorder(1);
        let mut b = recorder(2);
        let edit = |recorder: &mut Recorder,
                    session: &str,
                    id: &str,
                    old: &str,
                    new: &str,
                    disk: &str| {
            let mut event = json!({"session_id":session,"tool_use_id":id,"cwd":root,"hook_event_name":"PreToolUse","tool_name":"Edit","tool_input":{"file_path":file,"old_string":old,"new_string":new}});
            recorder.event(&event).unwrap();
            fs::write(&file, disk).unwrap();
            event["hook_event_name"] = json!("PostToolUse");
            recorder.event(&event)
        };
        let first = "12345678-abcd-4321-aaaa-123456789abc";
        let second = "12345678-abcd-4321-aaaa-123456789abd";
        edit(&mut a, first, "1", "one", "ONE", "ONE\ntwo\n").unwrap();
        assert!(edit(&mut b, second, "2", "two", "TWO", "other\n").is_err());
        for session in [1, 2] {
            assert_eq!(
                registry.diff(session, &root).err(),
                Some(Failure::HistoryReset)
            );
        }
        edit(&mut a, first, "3", "other", "next", "next\n").unwrap();
        assert_eq!(
            registry.diff(1, &root).unwrap().files[0].added,
            [(1, "next".into())]
        );
        assert_eq!(registry.diff(2, &root).err(), Some(Failure::HistoryReset));
    }
}
