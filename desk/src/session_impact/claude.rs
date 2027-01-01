use super::channel::{authenticate, peer, read_limit, send, server};
use super::{Failure, Listener, Member, SessionImpactRegistry, State, Target, snapshot};
use crate::edit_event::MAX_BYTES;
use crate::impact::validate_target;
use crate::live_impact::{EditEvent, Phase};
use flow_local::agent_protocol::is_session_id;
use flow_local::git::checked_out_branch;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{
    Arc, MutexGuard,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(2);
const MAX_RUNNING: usize = 64;

pub(crate) struct ClaudeChannel {
    _stop: UnixStream,
    active: Arc<AtomicBool>,
}

fn timeout(socket: &UnixStream) -> io::Result<()> {
    socket.set_read_timeout(Some(TIMEOUT))?;
    socket.set_write_timeout(Some(TIMEOUT))
}

fn edit_frame(payload: &Value) -> Option<Value> {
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
        _ => return None,
    }
    Some(
        json!({"hook_event_name":payload["hook_event_name"],"session_id":payload["session_id"],"tool_use_id":payload["tool_use_id"],"cwd":payload["cwd"],"tool_name":payload["tool_name"],"tool_input":fields}),
    )
}

fn channel_frame(payload: &Value) -> Option<Value> {
    let name = match payload["hook_event_name"].as_str()? {
        "PreToolUse" | "PostToolUse" => return edit_frame(payload),
        "Stop" | "StopFailure" | "Interrupt" => "Stop",
        "UserPromptSubmit" => "UserPromptSubmit",
        _ => return None,
    };
    Some(json!({"hook_event_name":name,"session_id":payload["session_id"]}))
}

pub(crate) fn forward_claude(session: &str, payload: &Value) -> io::Result<()> {
    let Some(folder) = std::env::var_os("FLOW_CLAUDE_IMPACT").filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let Some(frame) = channel_frame(payload) else {
        return Ok(());
    };
    let mut socket = UnixStream::connect(Path::new(&folder).join("impact"))?;
    authenticate(&socket, server())?;
    timeout(&socket)?;
    super::channel::send_limit(&mut socket, &(session, frame), MAX_BYTES)?;
    let result: Result<(), Failure> = read_limit(&mut socket, 256)?;
    result.map_err(|e| io::Error::other(format!("unverified Claude edit: {e:?}")))
}

impl ClaudeChannel {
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
        is_installed: impl Fn() -> bool + Send + 'static,
    ) -> io::Result<Self> {
        let member = registry.member(id, root)?;
        let (stop, shutdown) = UnixStream::pair()?;
        let active = Arc::new(AtomicBool::new(true));
        let alive = active.clone();
        std::thread::Builder::new()
            .name(format!("claude-impact-{id}"))
            .spawn(move || {
                let mut recorder = Recorder::new(member);
                if let Err(error) =
                    recorder.serve(&listener, &shutdown, pid, &key, &alive, &is_installed)
                {
                    eprintln!("Claude impact channel stopped: {}", error.kind());
                }
                recorder.release_all();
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

struct Running {
    path: String,
    input: u64,
}

struct Recorder {
    member: Member,
    thread: String,
    running: BTreeMap<String, Running>,
    refused: BTreeMap<String, Failure>,
}

fn fingerprint(frame: &Value) -> u64 {
    let mut hasher = DefaultHasher::new();
    frame["tool_name"].as_str().hash(&mut hasher);
    frame["tool_input"].to_string().hash(&mut hasher);
    hasher.finish()
}

impl Recorder {
    fn new(member: Member) -> Self {
        Self {
            thread: format!("claude-{}", member.session),
            member,
            running: BTreeMap::new(),
            refused: BTreeMap::new(),
        }
    }

    fn serve(
        &mut self,
        listener: &Listener,
        shutdown: &UnixStream,
        pid: u32,
        key: &str,
        active: &AtomicBool,
        is_installed: &dyn Fn() -> bool,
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
            if !active.load(Ordering::Acquire) || !is_installed() {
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
        frame["session_id"]
            .as_str()
            .filter(|id| is_session_id(id))
            .ok_or(Failure::Identity)?;
        let start = match frame["hook_event_name"].as_str() {
            Some("PreToolUse") => true,
            Some("PostToolUse") => false,
            Some("Stop" | "UserPromptSubmit") => {
                self.release_all();
                return Ok(());
            }
            _ => return Err(Failure::Unsupported),
        };
        let item = frame["tool_use_id"]
            .as_str()
            .filter(|s| crate::edit_event::valid_id(s))
            .ok_or(Failure::Identity)?;
        if start {
            let result = self.begin(item, frame);
            if let Err(reason) = result {
                if self.refused.len() >= MAX_RUNNING {
                    self.refused.pop_first();
                }
                self.refused.insert(item.to_owned(), reason);
            }
            return result;
        }
        let result = match self.refused.remove(item) {
            Some(reason) => Err(reason),
            None => self.finish(item, frame),
        };
        if let Err(reason) = result {
            let path = shown(&self.member.root, frame);
            let mut state = self.state()?;
            state.revision += 1;
            state.miss(self.member.session, path, reason);
        }
        result
    }

    fn state(&self) -> Result<MutexGuard<'_, State>, Failure> {
        self.member
            .group
            .state
            .lock()
            .map_err(|_| Failure::Unverified)
    }

    fn release_all(&mut self) {
        self.refused.clear();
        let running = std::mem::take(&mut self.running);
        let Ok(mut state) = self.member.group.state.lock() else {
            return;
        };
        if running.is_empty() || self.member.generation != state.generation {
            return;
        }
        state.revision += 1;
        for item in running.keys() {
            let _ = state.stream.abandon_tool(&self.thread, item);
        }
    }

    fn target<'a>(&self, frame: &'a Value) -> Result<(&'a str, &'a str), Failure> {
        if !matches!(frame["tool_name"].as_str(), Some("Edit" | "Write")) {
            return Err(Failure::Unsupported);
        }
        let root = &self.member.root;
        self.member.check_root()?;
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
        Ok((absolute, path))
    }

    fn normalized(&self, frame: &Value) -> Value {
        let mut frame = frame.clone();
        frame["session_id"] = json!(self.thread);
        frame["cwd"] = json!(self.member.root);
        frame
    }

    fn read(&self, path: &str) -> Result<(Option<String>, Option<String>), Failure> {
        let root = &self.member.root;
        let mut branch = checked_out_branch(root);
        loop {
            let text = snapshot(root, path)?;
            self.member.check_root()?;
            let current = checked_out_branch(root);
            if current == branch {
                return Ok((branch, text));
            }
            branch = current;
        }
    }

    fn begin(&mut self, item: &str, frame: &Value) -> Result<(), Failure> {
        let (absolute, path) = self.target(frame)?;
        if self.running.contains_key(item) {
            return Err(Failure::Duplicate);
        }
        let (branch, text) = self.read(path)?;
        let frame = self.normalized(frame);
        let group = self.member.group.clone();
        let mut state = group.state.lock().map_err(|_| Failure::Unverified)?;
        state.arrive(branch);
        if self.member.generation != state.generation {
            self.running.clear();
        }
        let unfinished = self
            .running
            .iter()
            .find(|(_, running)| running.path == path)
            .map(|(id, _)| id.clone());
        if let Some(previous) = unfinished {
            state.revision += 1;
            self.running.remove(&previous);
            let _ = state.stream.abandon_tool(&self.thread, &previous);
        }
        if self.running.len() >= MAX_RUNNING {
            return Err(Failure::Limit);
        }
        if state.stream.writing(absolute) {
            return Err(Failure::Unverified);
        }
        if state.stream.present(absolute).is_some() {
            state.revision += 1;
            state.stream.refresh(absolute, text.as_deref())?;
        }
        let session = self.member.session;
        if !state.stream.registered_paths(session).any(|p| p == path) {
            state.stream.bind_snapshot(
                session,
                &self.thread,
                1,
                &self.member.root,
                path,
                text.as_deref(),
            )?;
        }
        self.member.thread = Some(self.thread.clone());
        self.member.generation = state.generation;
        let generation = state.generation;
        state.members.insert(session, Some(generation));
        state.revision += 1;
        let turn = state.stream.active(&self.thread).unwrap_or(item).to_owned();
        state.stream.begin_claude(&self.thread, &turn, &frame)?;
        self.running.insert(
            item.to_owned(),
            Running {
                path: path.to_owned(),
                input: fingerprint(&frame),
            },
        );
        Ok(())
    }

    fn finish(&mut self, item: &str, frame: &Value) -> Result<(), Failure> {
        let (absolute, path) = self.target(frame)?;
        let frame = self.normalized(frame);
        let running = self.running.get(item).ok_or(Failure::Incomplete)?;
        let same = running.path == path && running.input == fingerprint(&frame);
        let (branch, text) = self.read(path)?;
        let group = self.member.group.clone();
        let mut state = group.state.lock().map_err(|_| Failure::Unverified)?;
        state.arrive(branch);
        self.running.remove(item);
        if self.member.generation != state.generation {
            return Err(Failure::Unverified);
        }
        state.revision += 1;
        if !same {
            state.stream.abandon_tool(&self.thread, item)?;
            return Err(Failure::Incomplete);
        }
        let expected = match state.stream.expected(&self.thread, item, absolute) {
            Ok(expected) => expected,
            Err(reason) => {
                let _ = state.stream.abandon_tool(&self.thread, item);
                return Err(reason);
            }
        };
        let active = state.stream.active(&self.thread);
        let turn = active.ok_or(Failure::Incomplete)?.to_owned();
        let raw = serde_json::to_vec(&frame).map_err(|_| Failure::Patch)?;
        let mut written = Some(expected);
        let result = state
            .stream
            .receive_claude_edit(&self.thread, &turn, &raw, |tree, p| {
                if tree != 1 || p != path {
                    return Err(Failure::Identity);
                }
                written.take().map(Some).ok_or(Failure::Duplicate)
            })
            .and_then(|_| {
                if state.stream.pending(&self.thread) {
                    return Ok(0);
                }
                state.stream.receive_event(
                    EditEvent::Turn {
                        thread: &self.thread,
                        turn: &turn,
                        phase: Phase::Finish,
                    },
                    |_, _| Err(Failure::Incomplete),
                )
            })
            .map(|_| ());
        if result.is_err() {
            state.reset();
            return result;
        }
        state.stream.absorb(absolute, text.as_deref())
    }
}

fn shown(root: &Path, frame: &Value) -> String {
    let path = Path::new(
        frame["tool_input"]["file_path"]
            .as_str()
            .unwrap_or_default(),
    );
    path.strip_prefix(root)
        .ok()
        .or_else(|| path.file_name().map(Path::new))
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    mod landed;

    type FileRows = (String, Vec<(usize, String)>, usize);

    const FIRST: &str = "12345678-abcd-4321-aaaa-123456789abc";
    const SECOND: &str = "12345678-abcd-4321-aaaa-123456789abd";

    struct Desk {
        _dir: tempfile::TempDir,
        root: PathBuf,
        registry: SessionImpactRegistry,
    }

    impl Desk {
        fn new(files: &[(&str, &str)]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().canonicalize().unwrap();
            for (path, text) in files {
                fs::write(root.join(path), text).unwrap();
            }
            Self {
                _dir: dir,
                root,
                registry: SessionImpactRegistry::default(),
            }
        }

        fn claude(&self, session: u64) -> Recorder {
            Recorder::new(self.registry.member(session, &self.root).unwrap())
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn hook(&self, name: &str, item: &str, path: &str, old: &str, new: &str) -> Value {
            json!({"session_id":FIRST,"tool_use_id":item,"cwd":self.root,"hook_event_name":name,"tool_name":"Edit","tool_input":{"file_path":self.root.join(path),"old_string":old,"new_string":new}})
        }

        fn edit(
            &self,
            claude: &mut Recorder,
            item: &str,
            path: &str,
            [old, new]: [&str; 2],
            disk: &str,
        ) -> Result<(), Failure> {
            let before = claude.event(&self.hook("PreToolUse", item, path, old, new));
            self.write(path, disk);
            before.and(claude.event(&self.hook("PostToolUse", item, path, old, new)))
        }

        fn diff(&self, session: u64) -> super::super::SessionDiff {
            self.registry.diff(session, &self.root).unwrap()
        }

        fn added(&self, session: u64) -> Vec<FileRows> {
            let files = self.diff(session).files.into_iter();
            files.map(|f| (f.path, f.added, f.outside)).collect()
        }
    }

    fn row(line: usize, text: &str) -> (usize, String) {
        (line, text.to_owned())
    }

    #[test]
    fn hai_phiên_giữ_đúng_dòng_và_biết_nhau_cùng_sửa_một_tệp() {
        let desk = Desk::new(&[("a.txt", "one\ntwo\n")]);
        std::os::unix::fs::symlink(desk.root.join("a.txt"), desk.root.join("link")).unwrap();
        let mut a = desk.claude(1);
        let mut b = desk.claude(2);
        for path in ["../x", ".env", "link"] {
            assert!(
                a.event(&desk.hook("PreToolUse", "bad", path, "one", "ONE"))
                    .is_err()
            );
        }
        desk.edit(&mut a, "1", "a.txt", ["one", "ONE"], "ONE\ntwo\n")
            .unwrap();
        desk.edit(&mut b, "1", "a.txt", ["two", "TWO"], "ONE\nTWO\n")
            .unwrap();
        assert_eq!(desk.diff(1).files[0].added, [row(1, "ONE")]);
        assert_eq!(desk.diff(2).files[0].added, [row(2, "TWO")]);
        assert_eq!(desk.diff(1).files[0].others, [2]);
        assert_eq!(desk.diff(2).files[0].others, [1]);
        drop(b);
        assert!(desk.diff(1).files[0].others.is_empty());
    }

    #[test]
    fn sửa_từ_thư_mục_con_vẫn_được_ghi_nhận() {
        let desk = Desk::new(&[("a.txt", "one\n")]);
        let mut claude = desk.claude(1);
        for (name, disk) in [("PreToolUse", "one\n"), ("PostToolUse", "ONE\n")] {
            desk.write("a.txt", disk);
            let mut hook = desk.hook(name, "1", "a.txt", "one", "ONE");
            hook["cwd"] = json!(desk.root.join("ui"));
            claude.event(&hook).unwrap();
        }
        assert_eq!(desk.diff(1).files[0].added, [row(1, "ONE")]);
    }

    #[test]
    fn sửa_song_song_nhiều_tệp_không_mất_tệp_nào() {
        let desk = Desk::new(&[("a.txt", "one\n"), ("b.txt", "one\n")]);
        let mut claude = desk.claude(1);
        for path in ["a.txt", "b.txt"] {
            claude
                .event(&desk.hook("PreToolUse", path, path, "one", "ONE"))
                .unwrap();
        }
        for path in ["a.txt", "b.txt"] {
            desk.write(path, "ONE\n");
            claude
                .event(&desk.hook("PostToolUse", path, path, "one", "ONE"))
                .unwrap();
        }
        let one = vec![row(1, "ONE")];
        assert_eq!(
            desk.added(1),
            [("a.txt".into(), one.clone(), 0), ("b.txt".into(), one, 0)]
        );
        assert_eq!(desk.diff(1).missed_total, 0);
    }

    #[test]
    fn lệnh_shell_đổi_tệp_giữa_hai_lần_sửa_không_xoá_dấu_tác_giả() {
        let desk = Desk::new(&[("a.txt", "one\ntwo\nthree\n")]);
        let mut claude = desk.claude(1);
        desk.edit(
            &mut claude,
            "1",
            "a.txt",
            ["one", "ONE"],
            "ONE\ntwo\nthree\n",
        )
        .unwrap();
        desk.write("a.txt", "ONE\ntwo\nthree\nshell\n");
        assert_eq!(desk.added(1), [("a.txt".into(), vec![row(1, "ONE")], 1)]);
        desk.edit(
            &mut claude,
            "2",
            "a.txt",
            ["two", "TWO"],
            "ONE\nTWO\nthree\nshell\n",
        )
        .unwrap();
        assert_eq!(
            desk.added(1),
            [("a.txt".into(), vec![row(1, "ONE"), row(2, "TWO")], 1)]
        );
    }

    #[test]
    fn công_cụ_định_dạng_chạy_ngay_sau_khi_sửa_không_xoá_lịch_sử_của_cây() {
        let desk = Desk::new(&[("a.txt", "one\ntwo\n"), ("b.txt", "one\n")]);
        let mut a = desk.claude(1);
        let mut b = desk.claude(2);
        desk.edit(&mut b, "1", "b.txt", ["one", "ONE"], "ONE\n")
            .unwrap();
        desk.edit(
            &mut a,
            "1",
            "a.txt",
            ["one", "ONE\nmess"],
            "ONE\nneat\ntwo\n",
        )
        .unwrap();
        assert_eq!(desk.added(1)[0].1, [row(1, "ONE")]);
        assert!(desk.added(1)[0].2 > 0);
        assert_eq!(desk.added(2), [("b.txt".into(), vec![row(1, "ONE")], 0)]);
    }

    #[test]
    fn lần_sửa_không_ghi_nhận_được_thì_được_đếm_và_nêu_tên() {
        let desk = Desk::new(&[("a.txt", "one")]);
        let mut claude = desk.claude(1);
        assert!(
            claude
                .event(&desk.hook("PreToolUse", "denied", "a.txt", "one", "ONE"))
                .is_err()
        );
        assert_eq!(desk.diff(1).missed_total, 0);
        assert!(
            desk.edit(&mut claude, "1", "a.txt", ["one", "ONE"], "ONE")
                .is_err()
        );
        let diff = desk.diff(1);
        assert_eq!(diff.missed_total, 1);
        assert_eq!(diff.missed[0].path, "a.txt");
        assert_eq!(diff.missed[0].reason, Failure::Unsupported);
    }

    #[test]
    fn lần_sửa_bị_từ_chối_quyền_không_khoá_tệp_sau_khi_hết_lượt() {
        let desk = Desk::new(&[("a.txt", "one\n")]);
        let mut a = desk.claude(1);
        let mut b = desk.claude(2);
        a.event(&desk.hook("PreToolUse", "denied", "a.txt", "one", "ONE"))
            .unwrap();
        assert!(
            desk.edit(&mut b, "1", "a.txt", ["one", "two"], "one\n")
                .is_err()
        );
        for ended in ["StopFailure", "Interrupt"] {
            let frame = json!({"hook_event_name":ended,"session_id":FIRST});
            assert_eq!(
                super::channel_frame(&frame).unwrap()["hook_event_name"],
                "Stop"
            );
        }
        let interrupted = json!({"hook_event_name":"Interrupt","session_id":FIRST,"source":"user","reason":"stop"});
        a.event(&super::channel_frame(&interrupted).unwrap())
            .unwrap();
        desk.edit(&mut b, "2", "a.txt", ["one", "two"], "two\n")
            .unwrap();
        assert_eq!(desk.diff(2).files[0].added, [row(1, "two")]);
        let asked = json!({"hook_event_name":"PermissionRequest","session_id":FIRST});
        assert!(super::channel_frame(&asked).is_none());
    }

    #[test]
    fn hội_thoại_mới_trong_cùng_phiên_vẫn_được_ghi_cho_phiên_đó() {
        let desk = Desk::new(&[("a.txt", "one\n")]);
        let mut claude = desk.claude(1);
        desk.edit(&mut claude, "1", "a.txt", ["one", "two"], "two\n")
            .unwrap();
        for (name, disk) in [("PreToolUse", "two\n"), ("PostToolUse", "three\n")] {
            desk.write("a.txt", disk);
            let mut hook = desk.hook(name, "2", "a.txt", "two", "three");
            hook["session_id"] = json!(SECOND);
            claude.event(&hook).unwrap();
        }
        assert_eq!(desk.diff(1).files[0].added, [row(1, "three")]);
    }

    #[test]
    fn tạo_tệp_trong_thư_mục_chưa_có_vẫn_được_ghi_nhận() {
        let desk = Desk::new(&[]);
        let mut claude = desk.claude(1);
        let mut hook = desk.hook("PreToolUse", "1", "new/deep/a.txt", "", "");
        hook["tool_name"] = json!("Write");
        hook["tool_input"] =
            json!({"file_path":desk.root.join("new/deep/a.txt"),"content":"one\n"});
        claude.event(&hook).unwrap();
        desk.write("new/deep/a.txt", "one\n");
        hook["hook_event_name"] = json!("PostToolUse");
        claude.event(&hook).unwrap();
        let diff = desk.diff(1);
        assert_eq!(diff.files[0].status.as_deref(), Some("added"));
        assert_eq!(diff.files[0].added, [row(1, "one")]);
    }

    #[test]
    fn phiên_kết_thúc_vẫn_xem_được_diff_tới_khi_đóng_phiên() {
        let desk = Desk::new(&[("a.txt", "one\n")]);
        let seat = desk.registry.seat(1, &desk.root).unwrap();
        let mut claude = desk.claude(1);
        desk.edit(&mut claude, "1", "a.txt", ["one", "ONE"], "ONE\n")
            .unwrap();
        drop(claude);
        assert_eq!(desk.diff(1).files[0].added, [row(1, "ONE")]);
        drop(seat);
        assert!(desk.registry.diff(1, &desk.root).is_err());
    }

    #[test]
    fn vượt_giới_hạn_nội_dung_vẫn_có_số_dòng() {
        let desk = Desk::new(&[]);
        let mut claude = desk.claude(1);
        let text = "x\n".repeat(3000);
        let mut hook = desk.hook("PreToolUse", "1", "a.txt", "", "");
        hook["tool_name"] = json!("Write");
        hook["tool_input"] = json!({"file_path":desk.root.join("a.txt"),"content":text});
        claude.event(&hook).unwrap();
        desk.write("a.txt", &text);
        hook["hook_event_name"] = json!("PostToolUse");
        claude.event(&hook).unwrap();
        let file = &desk.diff(1).files[0];
        assert_eq!((file.added_total, file.added.len()), (3000, 0));
        assert_eq!(file.problem.as_deref(), Some("Limit"));
    }

    impl Desk {
        fn repo(files: &[(&str, &str)]) -> Self {
            let desk = Self::new(files);
            desk.git(&["init", "-q", "-b", "main"]);
            desk.commit();
            desk.git(&["switch", "-qc", "feat/a"]);
            desk
        }

        fn git(&self, args: &[&str]) {
            let done = std::process::Command::new("git")
                .current_dir(&self.root)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(args)
                .status();
            assert!(done.unwrap().success(), "git {args:?}");
        }

        fn commit(&self) {
            self.git(&["add", "."]);
            self.git(&["commit", "-qm", "work"]);
        }

        fn change(&self, claude: &mut Recorder, path: &str, old: &str, new: &str) {
            let [old, new] = [old, new].map(|text| format!("{text}\n"));
            let disk = fs::read_to_string(self.root.join(path)).unwrap();
            let item = format!("{}-{new}", claude.member.session).replace('\n', "");
            let disk = disk.replacen(&old, &new, 1);
            self.edit(claude, &item, path, [&old, &new], &disk).unwrap();
        }

        fn elsewhere(&self, session: u64) -> Vec<(String, Vec<FileRows>)> {
            let branches = self.diff(session).elsewhere.into_iter();
            branches
                .map(|item| {
                    let files = item.files.into_iter();
                    let files = files.map(|f| (f.path, f.added, f.outside)).collect();
                    (item.branch, files)
                })
                .collect()
        }
    }

    const APP: &str = "1\n2\n3\n4\n5\n6\n7\n8\n";

    fn file(path: &str, rows: &[(usize, &str)]) -> FileRows {
        let rows = rows.iter().map(|(line, text)| row(*line, text)).collect();
        (path.to_owned(), rows, 0)
    }

    #[test]
    fn ba_phiên_một_cây_đổi_nhánh_rồi_quay_lại_vẫn_giữ_tác_giả_theo_nhánh() {
        let desk = Desk::repo(&[("app", APP), ("api", APP)]);
        let [mut one, mut two, mut three] = [1, 2, 3].map(|id| desk.claude(id));
        desk.change(&mut one, "app", "2", "A1");
        desk.change(&mut two, "app", "5", "A2");
        desk.change(&mut three, "api", "3", "A3");
        desk.commit();
        desk.git(&["switch", "-qc", "feat/b", "main"]);
        assert!([1, 2, 3].iter().all(|id| desk.added(*id).is_empty()));

        desk.change(&mut one, "app", "7", "B1");
        desk.change(&mut three, "api", "6", "B3");
        let one_on_a = ("feat/a".to_owned(), vec![file("app", &[(2, "A1")])]);
        let two_on_a = ("feat/a".to_owned(), vec![file("app", &[(5, "A2")])]);
        assert_eq!(desk.added(1), [file("app", &[(7, "B1")])]);
        assert!(desk.diff(1).files[0].others.is_empty());
        assert!(desk.added(2).is_empty());
        assert_eq!(desk.elsewhere(1), [one_on_a]);
        assert_eq!(desk.elsewhere(2), [two_on_a]);
        assert_eq!(desk.diff(1).elsewhere[0].files[0].others, [2]);

        desk.commit();
        desk.git(&["switch", "-q", "feat/a"]);
        assert_eq!(desk.added(1), [file("app", &[(2, "A1")])]);
        assert_eq!(desk.added(2), [file("app", &[(5, "A2")])]);
        assert_eq!(desk.added(3), [file("api", &[(3, "A3")])]);
        let on_b = ("feat/b".to_owned(), vec![file("app", &[(7, "B1")])]);
        assert_eq!(desk.elsewhere(1), [on_b]);
        assert!(desk.elsewhere(2).is_empty());

        desk.change(&mut two, "app", "8", "A2 sau");
        assert_eq!(desk.added(2), [file("app", &[(5, "A2"), (8, "A2 sau")])]);
        assert_eq!(desk.diff(2).missed_total, 0);
    }

    #[test]
    fn thay_đổi_chưa_commit_đi_theo_sang_nhánh_mới_và_không_tính_cho_nhánh_cũ() {
        let desk = Desk::repo(&[("app", APP)]);
        let mut one = desk.claude(1);
        desk.change(&mut one, "app", "2", "A1");
        desk.git(&["switch", "-qc", "feat/b"]);
        assert_eq!(desk.added(1), [file("app", &[(2, "A1")])]);
        assert!(desk.elsewhere(1).is_empty());
        desk.commit();
        desk.git(&["switch", "-q", "feat/a"]);
        assert!(desk.added(1).is_empty());
        let on_b = ("feat/b".to_owned(), vec![file("app", &[(2, "A1")])]);
        assert_eq!(desk.elsewhere(1), [on_b]);
    }

    #[test]
    fn nhánh_mới_có_nội_dung_riêng_không_bị_tính_là_thay_đổi_bên_ngoài() {
        let desk = Desk::repo(&[("app", APP)]);
        desk.git(&["switch", "-qc", "feat/b"]);
        desk.write("app", "x\ny\nz\n");
        desk.commit();
        desk.git(&["switch", "-q", "feat/a"]);
        let mut one = desk.claude(1);
        desk.change(&mut one, "app", "2", "A1");
        desk.commit();
        desk.git(&["switch", "-q", "feat/b"]);
        assert!(desk.added(1).is_empty());
        desk.change(&mut one, "app", "y", "B1");
        assert_eq!(desk.added(1), [file("app", &[(2, "B1")])]);
    }

    #[test]
    fn sửa_dở_khi_phiên_khác_đổi_nhánh_không_khoá_các_lần_sửa_sau() {
        let desk = Desk::repo(&[("app", APP), ("api", APP)]);
        let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
        desk.change(&mut one, "app", "2", "A1");
        desk.commit();
        desk.git(&["switch", "-qc", "feat/b", "main"]);
        desk.change(&mut two, "app", "7", "B2");
        let _ = one.event(&desk.hook("PreToolUse", "dở", "app", "3\n", "B1\n"));
        desk.commit();
        desk.git(&["switch", "-q", "feat/a"]);
        desk.change(&mut two, "api", "3", "A2");
        desk.write("app", &APP.replace("2\n", "A1\n").replace("3\n", "B1\n"));
        assert!(
            one.event(&desk.hook("PostToolUse", "dở", "app", "3\n", "B1\n"))
                .is_err()
        );
        assert_eq!(desk.diff(1).missed_total, 1);
        desk.change(&mut one, "app", "5", "A1 sau");
        assert_eq!(
            desk.added(1),
            [("app".into(), vec![row(2, "A1"), row(5, "A1 sau")], 2)]
        );
        assert_eq!(desk.added(2), [file("api", &[(3, "A2")])]);
    }

    #[test]
    fn nhánh_đã_xoá_được_nêu_tên_và_nhánh_khác_theo_đúng_commit_mới_nhất() {
        let desk = Desk::repo(&[("app", APP)]);
        let mut one = desk.claude(1);
        desk.change(&mut one, "app", "2", "A1");
        desk.change(&mut one, "app", "7", "A1 cuối");
        desk.commit();
        desk.git(&["switch", "-qc", "feat/b", "main"]);
        assert_eq!(
            desk.elsewhere(1)[0].1,
            [file("app", &[(2, "A1"), (7, "A1 cuối")])]
        );
        let other = tempfile::tempdir().unwrap();
        let other = other.path().join("wt");
        desk.git(&["worktree", "add", "-q", other.to_str().unwrap(), "feat/a"]);
        fs::write(other.join("app"), APP.replace("2\n", "A1\n")).unwrap();
        desk.git(&["-C", other.to_str().unwrap(), "commit", "-qam", "bớt"]);
        assert_eq!(desk.elsewhere(1)[0].1, [file("app", &[(2, "A1")])]);
        desk.git(&["worktree", "remove", other.to_str().unwrap()]);
        desk.git(&["branch", "-qD", "feat/a"]);
        let gone = &desk.diff(1).elsewhere[0];
        assert_eq!(
            (gone.branch.as_str(), gone.deleted, gone.files.len()),
            ("feat/a", true, 0)
        );
    }

    #[test]
    fn rebase_gỡ_xung_đột_giữ_tác_giả_khi_head_tách_rời() {
        let desk = Desk::repo(&[("app", APP)]);
        let mut one = desk.claude(1);
        desk.change(&mut one, "app", "2", "A1");
        desk.commit();
        desk.git(&["checkout", "-q", "--detach"]);
        desk.change(&mut one, "app", "7", "A1 cuối");
        desk.commit();
        desk.git(&["switch", "-qC", "feat/a"]);
        assert_eq!(desk.added(1), [file("app", &[(2, "A1"), (7, "A1 cuối")])]);
        assert!(desk.elsewhere(1).is_empty());
    }

    #[test]
    fn merge_nhánh_của_phiên_khác_vẫn_giữ_đúng_tác_giả_từng_dòng() {
        let desk = Desk::repo(&[("app", APP), ("api", APP)]);
        let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
        desk.change(&mut one, "app", "2", "A1");
        desk.change(&mut one, "api", "3", "A1 api");
        desk.commit();
        desk.git(&["switch", "-qc", "feat/b", "main"]);
        desk.change(&mut two, "app", "7", "B2");
        desk.commit();
        desk.change(&mut two, "app", "5", "B2 sau");
        desk.commit();
        assert!(desk.added(1).is_empty());

        desk.git(&["merge", "-q", "--no-edit", "feat/a"]);
        let of_one = [file("api", &[(3, "A1 api")]), file("app", &[(2, "A1")])];
        let of_two = [file("app", &[(5, "B2 sau"), (7, "B2")])];
        assert_eq!(desk.added(1), of_one);
        assert_eq!(desk.added(2), of_two);
        assert_eq!(desk.diff(1).files[1].removed, [row(2, "2")]);
        assert_eq!(desk.diff(2).files[0].others, [1]);

        desk.git(&["branch", "-qD", "feat/a"]);
        assert_eq!(desk.added(1), of_one);
        desk.change(&mut two, "app", "8", "B2 cuối");
        assert_eq!(desk.added(1), of_one);
        desk.write("app", &APP.replace('2', "người").replace('7', "B2"));
        let app = &desk.diff(1).files[1];
        assert_eq!((app.added.len(), app.outside), (0, 1));
        assert_eq!(app.removed, [row(2, "2")]);
    }

    #[test]
    fn đang_xung_đột_đã_biết_dòng_của_nhánh_kia_và_nhánh_chưa_merge_không_được_gán() {
        let desk = Desk::repo(&[("app", APP)]);
        let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
        desk.change(&mut one, "app", "4", "A1");
        desk.commit();
        desk.git(&["switch", "-qc", "feat/b", "main"]);
        desk.change(&mut two, "app", "4", "B2");
        desk.commit();
        desk.write("app", &APP.replace('4', "A1"));
        assert!(desk.added(1).is_empty());
        desk.git(&["checkout", "-q", "--", "app"]);
        let merge = std::process::Command::new("git")
            .current_dir(&desk.root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["merge", "-q", "feat/a"])
            .output();
        assert!(!merge.unwrap().status.success());
        let lines = |id| desk.added(id)[0].1.clone();
        assert_eq!(lines(1), [row(7, "A1")]);
        assert_eq!(lines(2), [row(5, "B2")]);
        desk.write("app", &APP.replace('4', "A1"));
        desk.commit();
        assert_eq!(desk.added(1), [file("app", &[(4, "A1")])]);
        assert_eq!(desk.added(2), [file("app", &[])]);
        assert_eq!(desk.diff(2).files[0].removed_total, 0);
    }

    fn authors(desk: &Desk, path: &str) -> Option<Vec<u64>> {
        let started = || flow_local::git::committed_text(&desk.root, "main", path).ok();
        let found = desk
            .registry
            .authored(&desk.root, path)
            .and_then(|authored| authored.confirmed(&desk.root, started));
        found.map(|authors| authors.into_iter().collect())
    }

    #[test]
    fn tệp_chỉ_có_dòng_đã_xác_minh_thì_biết_chắc_tác_giả() {
        let desk = Desk::repo(&[("app", APP), ("api", APP)]);
        let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
        assert_eq!(authors(&desk, "app"), None);
        desk.change(&mut one, "app", "2", "A1");
        assert_eq!(authors(&desk, "app"), Some(vec![1]));
        assert_eq!(authors(&desk, "api"), None);
        desk.change(&mut two, "app", "5", "A2");
        assert_eq!(authors(&desk, "app"), Some(vec![1, 2]));
        desk.commit();
        assert_eq!(authors(&desk, "app"), Some(vec![1, 2]));
        desk.git(&["switch", "-qc", "feat/b", "main"]);
        assert_eq!(authors(&desk, "app"), None);
        desk.change(&mut two, "app", "7", "B2");
        assert_eq!(authors(&desk, "app"), Some(vec![2]));
    }

    #[test]
    fn tệp_còn_phần_không_rõ_nguồn_thì_không_kết_luận_tác_giả() {
        let desk = Desk::repo(&[
            ("before", APP),
            ("after", APP),
            ("gone", APP),
            ("empty", "x\n"),
        ]);
        let mut one = desk.claude(1);
        desk.write("before", &APP.replace('7', "shell"));
        desk.change(&mut one, "before", "2", "P1");
        assert_eq!(desk.added(1), [file("before", &[(2, "P1")])]);
        assert_eq!(authors(&desk, "before"), None);
        desk.change(&mut one, "after", "2", "A1");
        assert_eq!(authors(&desk, "after"), Some(vec![1]));
        desk.write("after", &APP.replace('2', "A1").replace('7', "shell"));
        assert_eq!(authors(&desk, "after"), None);
        desk.change(&mut one, "gone", "2", "G1");
        fs::remove_file(desk.root.join("gone")).unwrap();
        assert_eq!(authors(&desk, "gone"), None);
        desk.edit(&mut one, "empty", "empty", ["x\n", ""], "")
            .unwrap();
        assert_eq!(authors(&desk, "empty"), Some(vec![1]));
        fs::remove_file(desk.root.join("empty")).unwrap();
        assert_eq!(authors(&desk, "empty"), None);
    }

    #[test]
    fn tệp_mới_do_phiên_tạo_thuộc_về_phiên_đó() {
        let desk = Desk::repo(&[("app", APP)]);
        let mut one = desk.claude(1);
        let hook = |name: &str| json!({"session_id":FIRST,"tool_use_id":"new","cwd":desk.root,"hook_event_name":name,"tool_name":"Write","tool_input":{"file_path":desk.root.join("new"),"content":"n\n"}});
        one.event(&hook("PreToolUse")).unwrap();
        desk.write("new", "n\n");
        one.event(&hook("PostToolUse")).unwrap();
        assert_eq!(authors(&desk, "new"), Some(vec![1]));
    }
}
