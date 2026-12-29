use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::output::ErrorBody;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::ipc::Channel;

use crate::agent_launch::Family;
use crate::agents::{AgentSessionInfo, AgentSupervisor};
use crate::private_file::replace_json;
use crate::settings::SettingsFile;

const FILE: &str = "inbox.json";
const SECTION: &str = "inbox";
const MAX_ITEMS: usize = 200;
const MAX_MUTED_BYTES: usize = 256 * 1024;
const POLL_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InboxKind {
    Waiting,
    Done,
    Failed,
    #[serde(skip_deserializing)]
    Release,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct InboxItem {
    pub id: u64,
    pub agent: String,
    #[serde(default)]
    pub family: Option<Family>,
    pub worktree: String,
    pub branch: String,
    pub kind: InboxKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub at: u64,
    pub read: bool,
    #[serde(default)]
    pub session: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct InboxState {
    pub items: Vec<InboxItem>,
    pub dropped: u64,
    pub problems: Vec<ErrorBody>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct InboxSettings {
    pub waiting: bool,
    pub done: bool,
    pub failed: bool,
    pub muted_worktrees: Vec<String>,
}

impl Default for InboxSettings {
    fn default() -> Self {
        Self {
            waiting: true,
            done: true,
            failed: true,
            muted_worktrees: Vec::new(),
        }
    }
}

impl InboxSettings {
    fn allows(&self, kind: InboxKind, worktree: &str) -> bool {
        let is_on = match kind {
            InboxKind::Waiting => self.waiting,
            InboxKind::Done => self.done,
            InboxKind::Failed => self.failed,
            InboxKind::Release => false,
        };
        is_on && !self.muted_worktrees.iter().any(|muted| muted == worktree)
    }
}

impl InboxKind {
    fn of(state: &str) -> Option<Self> {
        match state {
            "waiting" => Some(Self::Waiting),
            "done" | "exited" => Some(Self::Done),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Kept {
    items: Vec<InboxItem>,
    dropped: u64,
}

impl Kept {
    fn next_id(&self) -> u64 {
        self.items.last().map_or(1, |item| item.id + 1)
    }

    fn trim(&mut self) -> Vec<InboxItem> {
        let excess = self.items.len().saturating_sub(MAX_ITEMS);
        self.dropped += excess as u64;
        self.items.drain(..excess).collect()
    }
}

pub struct Inbox(Arc<Watch>);

struct Watch {
    supervisor: Arc<AgentSupervisor>,
    settings: SettingsFile,
    path: PathBuf,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    kept: Kept,
    saved: HashSet<u64>,
    own: HashSet<u64>,
    ended: HashSet<u64>,
    dropped_unsaved: u64,
    release: Option<InboxItem>,
    seen: HashMap<u64, String>,
    known_ends: HashSet<u64>,
    can_save: bool,
    load_problem: Option<ErrorBody>,
    save_problem: Option<ErrorBody>,
    settings_problem: Option<ErrorBody>,
    page: Option<Channel<InboxState>>,
    polling: Option<Sender<()>>,
}

impl State {
    fn has_unsaved(&self, session: u64) -> bool {
        self.kept
            .items
            .iter()
            .any(|item| item.session == Some(session) && !self.saved.contains(&item.id))
    }

    fn shown(&self) -> InboxState {
        let problems = [
            &self.load_problem,
            &self.save_problem,
            &self.settings_problem,
        ];
        InboxState {
            items: self
                .kept
                .items
                .iter()
                .chain(&self.release)
                .map(|item| InboxItem {
                    session: item.session.filter(|_| self.own.contains(&item.id)),
                    ..item.clone()
                })
                .collect(),
            dropped: self.kept.dropped,
            problems: problems.into_iter().flatten().cloned().collect(),
        }
    }

    fn publish(&self) {
        if let Some(page) = &self.page {
            let _ = page.send(self.shown());
        }
    }

    fn holding(kept: Kept) -> Self {
        let ids: HashSet<u64> = kept.items.iter().map(|item| item.id).collect();
        Self {
            kept,
            own: ids.clone(),
            saved: ids,
            can_save: true,
            ..Self::default()
        }
    }

    fn keep(&mut self, path: &Path, settings: &SettingsFile) {
        if self.can_save {
            let saved = self.save(path, settings);
            self.save_problem = saved.err().map(|error| (&error).into());
        }
        let dropped = self.kept.trim();
        let unsaved = dropped.iter().filter(|item| !self.saved.contains(&item.id));
        self.dropped_unsaved += unsaved.count() as u64;
        self.publish();
    }

    fn save(&mut self, path: &Path, settings: &SettingsFile) -> Result<()> {
        let _turn = settings.lock()?;
        let (mut kept, own) = match stored(path)? {
            Some(stored) => self.joined_to(stored),
            None => (self.kept.clone(), self.own.clone()),
        };
        kept.trim();
        replace_json(path, "inbox", &kept)?;
        self.saved = kept.items.iter().map(|item| item.id).collect();
        self.own = own.intersection(&self.saved).copied().collect();
        self.kept = kept;
        self.dropped_unsaved = 0;
        Ok(())
    }

    fn joined_to(&self, mut stored: Kept) -> (Kept, HashSet<u64>) {
        let (known, added): (Vec<_>, Vec<_>) = self
            .kept
            .items
            .iter()
            .partition(|item| self.saved.contains(&item.id));
        let read: HashSet<u64> = known
            .iter()
            .filter(|item| item.read)
            .map(|item| item.id)
            .collect();
        for item in &mut stored.items {
            item.read |= read.contains(&item.id);
            item.session = item.session.filter(|_| !self.ended.contains(&item.id));
        }
        let mut own: HashSet<u64> = self.own.intersection(&self.saved).copied().collect();
        for item in added {
            let id = stored.next_id();
            own.insert(id);
            stored.items.push(InboxItem { id, ..item.clone() });
        }
        stored.dropped += self.dropped_unsaved;
        (stored, own)
    }
}

impl Inbox {
    pub fn over(settings: SettingsFile, supervisor: Arc<AgentSupervisor>) -> Self {
        let path = settings.beside(FILE);
        let state = opened(&path);
        Self(Arc::new(Watch {
            supervisor,
            settings,
            path,
            state: Mutex::new(state),
        }))
    }

    pub fn state(&self) -> InboxState {
        self.0.state().shown()
    }

    pub fn show(&self, page: Channel<InboxState>) {
        let mut state = self.0.state();
        state.page = Some(page);
        state.publish();
    }

    pub fn follow(&self) {
        let mut state = self.0.state();
        if state.polling.is_some() {
            return;
        }
        let (sender, stop) = channel();
        state.polling = Some(sender);
        let watch = Arc::downgrade(&self.0);
        thread::spawn(move || keep_reading(&watch, &stop));
    }

    pub fn restore(&self, sessions: &[AgentSessionInfo], is_alone: bool) {
        let mut state = self.0.state();
        let belongs = |item: &InboxItem, session: &AgentSessionInfo| {
            item.session == Some(session.id) && item.worktree == session.worktree
        };
        let is_own = |item: &InboxItem| sessions.iter().any(|session| belongs(item, session));
        let (own, others): (Vec<_>, Vec<_>) =
            state.kept.items.iter().partition(|item| is_own(item));
        let own = own.into_iter().map(|item| item.id).collect();
        let others = others.into_iter().map(|item| item.id).collect();
        state.own = own;
        if is_alone {
            state.ended = others;
        }
        for session in sessions {
            let mut items = state.kept.items.iter();
            let last = items.rfind(|item| belongs(item, session));
            if last.map(|item| item.kind) == InboxKind::of(&session.state) {
                state.seen.insert(session.id, session.state.clone());
            }
        }
    }

    pub fn is_following(&self) -> bool {
        self.0.state().polling.is_some()
    }

    pub fn refresh(&self) {
        self.0.refresh();
    }

    pub fn observe(&self, sessions: &[AgentSessionInfo]) {
        self.0.observe(&mut self.0.state(), sessions);
    }

    pub(crate) fn show_release(&self, version: Option<&str>) {
        let mut state = self.0.state();
        if state
            .release
            .as_ref()
            .and_then(|item| item.version.as_deref())
            == version
        {
            return;
        }
        state.release = version.map(|version| InboxItem {
            id: 0,
            agent: String::new(),
            family: None,
            worktree: String::new(),
            branch: String::new(),
            kind: InboxKind::Release,
            version: Some(version.to_owned()),
            at: now(),
            read: false,
            session: None,
        });
        state.publish();
    }

    pub fn mark_read(&self, ids: &[u64]) {
        let mut state = self.0.state();
        if let Some(item) = &mut state.release
            && !item.read
            && ids.contains(&item.id)
        {
            item.read = true;
            state.publish();
        }
        let items = state.kept.items.iter_mut();
        let mut has_changed = false;
        for item in items.filter(|item| !item.read && ids.contains(&item.id)) {
            item.read = true;
            has_changed = true;
        }
        if has_changed {
            state.keep(&self.0.path, &self.0.settings);
        }
    }

    pub fn settings(&self) -> Result<InboxSettings> {
        read_settings(&self.0.settings)
    }

    pub fn save_settings(&self, wanted: &InboxSettings) -> Result<()> {
        let muted = &wanted.muted_worktrees;
        require(
            muted.iter().all(|path| Path::new(path).is_absolute()),
            ErrorCode::InvalidArgument,
            || "a muted worktree must be an absolute path".to_owned(),
        )?;
        require(
            muted.iter().map(String::len).sum::<usize>() <= MAX_MUTED_BYTES,
            ErrorCode::InvalidArgument,
            || format!("the muted worktrees are larger than {MAX_MUTED_BYTES} bytes"),
        )?;
        self.0.settings.change(|settings| {
            let mut section = section_of(settings.remove(SECTION))?;
            for (name, is_on) in [
                ("waiting", wanted.waiting),
                ("done", wanted.done),
                ("failed", wanted.failed),
            ] {
                if is_on {
                    section.remove(name);
                } else {
                    section.insert(name.to_owned(), Value::Bool(false));
                }
            }
            if muted.is_empty() {
                section.remove("muted_worktrees");
            } else {
                section.insert("muted_worktrees".to_owned(), muted.clone().into());
            }
            if !section.is_empty() {
                settings.insert(SECTION.to_owned(), Value::Object(section));
            }
            Ok(())
        })?;
        let mut state = self.0.state();
        if state.settings_problem.take().is_some() {
            state.publish();
        }
        Ok(())
    }

    pub(crate) fn leave_page(&self) {
        self.0.state().page = None;
    }

    pub fn stop(&self) {
        let mut state = self.0.state();
        state.page = None;
        state.polling = None;
    }
}

impl Watch {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn refresh(&self) {
        let mut state = self.state();
        let sessions = self.supervisor.list();
        self.observe(&mut state, &sessions);
    }

    fn observe(&self, state: &mut State, sessions: &[AgentSessionInfo]) {
        self.record(state, sessions);
        state
            .known_ends
            .retain(|id| sessions.iter().any(|session| session.id == *id));
        for session in sessions {
            if session.exit_code.is_some()
                && !state.has_unsaved(session.id)
                && state.known_ends.insert(session.id)
            {
                self.supervisor.acknowledge_end(session.id);
            }
        }
    }

    fn record(&self, state: &mut State, sessions: &[AgentSessionInfo]) {
        let entered: Vec<(&AgentSessionInfo, InboxKind)> = sessions
            .iter()
            .filter(|session| {
                let before = state.seen.get(&session.id).map(String::as_str);
                before != Some(session.state.as_str())
                    && !(before == Some("done") && session.state == "exited")
            })
            .filter_map(|session| Some((session, InboxKind::of(&session.state)?)))
            .collect();
        state.seen = sessions
            .iter()
            .map(|session| (session.id, session.state.clone()))
            .collect();
        if entered.is_empty() {
            return;
        }
        let (settings, problem) = match read_settings(&self.settings) {
            Ok(settings) => (settings, None),
            Err(error) => (InboxSettings::default(), Some((&error).into())),
        };
        let has_new_problem = state.settings_problem != problem;
        state.settings_problem = problem;
        let mut next = state.kept.next_id();
        let before = next;
        for (session, kind) in entered {
            if !settings.allows(kind, &session.worktree) {
                continue;
            }
            state.own.insert(next);
            state.kept.items.push(InboxItem {
                id: next,
                agent: session.name.clone(),
                family: session.family,
                worktree: session.worktree.clone(),
                branch: session.branch.clone(),
                kind,
                version: None,
                at: now(),
                read: false,
                session: Some(session.id),
            });
            next += 1;
        }
        if next > before {
            state.keep(&self.path, &self.settings);
        } else if has_new_problem {
            state.publish();
        }
    }

    fn rest(&self) -> bool {
        let mut state = self.state();
        if self.supervisor.has_running() {
            return false;
        }
        let sessions = self.supervisor.list();
        self.observe(&mut state, &sessions);
        state.polling = None;
        true
    }
}

fn keep_reading(watch: &Weak<Watch>, stop: &Receiver<()>) {
    loop {
        let Some(watch) = watch.upgrade() else {
            return;
        };
        watch.refresh();
        if watch.rest() {
            return;
        }
        drop(watch);
        if stop.recv_timeout(POLL_INTERVAL) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

fn opened(path: &Path) -> State {
    let unreadable = |message: String, error: io::Error| {
        Some((&Error::new(ErrorCode::WorkspaceUnreadable, message).caused_by(error)).into())
    };
    let contents = match fs::read(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return State {
                can_save: true,
                ..State::default()
            };
        }
        Err(error) => {
            let message = format!(
                "cannot read the inbox file {}; it was left unchanged and new items are not saved",
                path.display()
            );
            return State {
                load_problem: unreadable(message, error),
                ..State::default()
            };
        }
    };
    let broken = match serde_json::from_slice::<Kept>(&contents) {
        Ok(mut kept) => {
            kept.trim();
            return State::holding(kept);
        }
        Err(error) => error,
    };
    let aside = path.with_file_name(format!("inbox.broken-{}.json", now()));
    let what = format!(
        "the inbox file {} is broken at line {}, column {}",
        path.display(),
        broken.line(),
        broken.column()
    );
    match fs::rename(path, &aside) {
        Ok(()) => {
            let message = format!(
                "{what}; it was kept as {} and a new list was started",
                aside.display()
            );
            let error = Error::new(ErrorCode::InvalidArgument, message).caused_by(broken);
            State {
                can_save: true,
                load_problem: Some((&error).into()),
                ..State::default()
            }
        }
        Err(error) => State {
            load_problem: unreadable(
                format!("{what} and cannot be set aside, so new items are not saved"),
                error,
            ),
            ..State::default()
        },
    }
}

fn stored(path: &Path) -> Result<Option<Kept>> {
    let failed = |what: String| Error::new(ErrorCode::WorkspaceUnreadable, what);
    let contents = match fs::read(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            let what = format!("cannot read the inbox file {}", path.display());
            return Err(failed(what).caused_by(error));
        }
    };
    serde_json::from_slice(&contents).map(Some).map_err(|error| {
        failed(format!(
            "the inbox file {} is broken; new items are not saved until it is fixed or Desk restarts",
            path.display()
        ))
        .caused_by(error)
    })
}

fn read_settings(file: &SettingsFile) -> Result<InboxSettings> {
    let section = section_of(file.read()?.remove(SECTION))?;
    serde_json::from_value(Value::Object(section)).map_err(|error| {
        Error::new(ErrorCode::InvalidArgument, "the inbox settings are invalid").caused_by(error)
    })
}

fn section_of(section: Option<Value>) -> Result<Map<String, Value>> {
    match section {
        None => Ok(Map::new()),
        Some(Value::Object(section)) => Ok(section),
        Some(_) => Err(Error::new(
            ErrorCode::InvalidArgument,
            "the inbox settings are not an object; they were left unchanged",
        )),
    }
}

pub(crate) fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}
