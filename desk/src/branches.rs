use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, SystemTime};

use flow_local::branch_trail::{self, BranchPoll, BranchTrail, PollSnapshot, StartPoint};
use flow_local::changed_paths::{self, ChangedPath, PathsReading};
use flow_local::error::{Error, ErrorCode, Result};
use flow_local::git::committed_text;
use flow_local::output::ErrorBody;
use serde::Serialize;
use tauri::ipc::Channel;

use crate::agents::{AgentSessionInfo, AgentSupervisor};
use crate::file_changes::{AgentRun, ChangeTrack, ChangedFile, Verified, since_start};

const POLL_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BranchPoint {
    pub branch: Option<String>,
    pub head: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BranchStatus {
    pub worktree: String,
    pub start: Option<BranchPoint>,
    pub current: Option<BranchPoint>,
    pub changed_files: usize,
    pub files: Vec<ChangedFile>,
    pub files_omitted: usize,
    pub secrets: Vec<String>,
    pub files_error: Option<ErrorBody>,
    pub trail: Option<BranchTrail>,
    pub error: Option<ErrorBody>,
}

#[derive(Clone)]
pub struct BranchWatch(Arc<Watch>);

struct Watch {
    supervisor: Arc<AgentSupervisor>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    trees: BTreeMap<PathBuf, Tree>,
    page: Option<Channel<Vec<BranchStatus>>>,
}

type Captured = std::result::Result<Arc<StartPoint>, ErrorBody>;

struct Committed {
    origin: String,
    branch: Option<String>,
    from: String,
    to: String,
    paths: Vec<ChangedPath>,
}

#[derive(Default)]
struct Tree {
    starts: Vec<(u64, Captured)>,
    first_running: u64,
    changes: ChangeTrack,
    committed: Option<Arc<Committed>>,
    status: Option<BranchStatus>,
    snapshot: Option<PollSnapshot>,
    polling: Option<Sender<()>>,
    review: Arc<Mutex<()>>,
}

impl Tree {
    fn start(&self) -> Option<Arc<StartPoint>> {
        self.current_starts()
            .find_map(|captured| captured.as_ref().ok())
            .cloned()
    }

    fn capture_error(&self) -> Option<ErrorBody> {
        self.current_starts().next()?.as_ref().err().cloned()
    }

    fn current_starts(&self) -> impl Iterator<Item = &Captured> {
        let starts = self.starts.iter();
        starts
            .filter(|(session, _)| *session >= self.first_running)
            .map(|(_, captured)| captured)
    }

    fn origin(&self) -> Option<Arc<StartPoint>> {
        let mut starts = self.starts.iter();
        starts.find_map(|(_, captured)| captured.as_ref().ok().cloned())
    }

    fn observe_start(&mut self, start: &StartPoint, worktree: &Path, runs: &[AgentRun]) {
        let Ok(uncommitted) = start.paths() else {
            return;
        };
        self.changes.arrive(start.branch.as_deref());
        let from = self.origin().map(|origin| origin.head.clone());
        let known = self.committed.as_ref().filter(|committed| {
            committed.to == start.head
                && committed.branch == start.branch
                && Some(&committed.origin) == from.as_ref()
        });
        let committed: &[ChangedPath] = match known {
            Some(committed) => &committed.paths,
            None if self.changes.is_empty() || from.as_ref() == Some(&start.head) => &[],
            None => return,
        };
        let files = since_start(worktree, committed, uncommitted);
        self.changes.observe(files, start.captured_at(), runs);
    }

    fn list_files(&mut self, runs: &[AgentRun]) {
        if let Some(status) = self
            .status
            .as_mut()
            .filter(|status| status.files_error.is_none())
        {
            (status.files, status.files_omitted) = self.changes.listed(runs);
            status.secrets = self.changes.exposed_secrets();
        }
    }

    fn restart(&mut self, worktree: &Path) {
        self.snapshot = None;
        self.status = Some(match self.start() {
            Some(start) => BranchStatus::at_start(&start),
            None => BranchStatus {
                worktree: worktree.to_string_lossy().into_owned(),
                start: None,
                current: None,
                changed_files: 0,
                files: Vec::new(),
                files_omitted: 0,
                secrets: Vec::new(),
                files_error: self.capture_error(),
                trail: None,
                error: self.capture_error(),
            },
        });
    }
}

impl State {
    fn publish(&self) {
        if let Some(page) = &self.page {
            let shown = self.trees.values().filter_map(|tree| tree.status.clone());
            let _ = page.send(shown.collect());
        }
    }
}

impl BranchStatus {
    fn at_start(start: &StartPoint) -> Self {
        let point = BranchPoint {
            branch: start.branch.clone(),
            head: start.head.clone(),
        };
        Self {
            worktree: start.worktree.clone(),
            start: Some(point.clone()),
            current: Some(point),
            changed_files: start.changed_files,
            files: Vec::new(),
            files_omitted: 0,
            secrets: Vec::new(),
            files_error: files_error(start.paths()),
            trail: None,
            error: None,
        }
    }

    fn read(
        start: &StartPoint,
        poll: BranchPoll,
        snapshot: &PollSnapshot,
        known: Option<Self>,
    ) -> Self {
        let (trail, error) = match known {
            Some(known) => (known.trail, known.error),
            None => match snapshot.trail(start) {
                Ok(trail) => (Some(trail), None),
                Err(error) => (None, Some((&error).into())),
            },
        };
        Self {
            current: Some(BranchPoint {
                branch: poll.current.branch,
                head: poll.current.head,
            }),
            changed_files: poll.current.changed_files,
            files_error: None,
            trail,
            error,
            ..Self::at_start(start)
        }
    }

    fn failed(start: &StartPoint, error: &Error) -> Self {
        Self {
            current: None,
            files_error: Some(error.into()),
            error: Some(error.into()),
            ..Self::at_start(start)
        }
    }
}

fn files_error(paths: &PathsReading) -> Option<ErrorBody> {
    paths.as_ref().err().map(|error| error.as_ref().into())
}

impl BranchWatch {
    pub fn new(supervisor: Arc<AgentSupervisor>) -> Self {
        Self(Arc::new(Watch {
            supervisor,
            state: Mutex::default(),
        }))
    }

    pub fn show(&self, page: Channel<Vec<BranchStatus>>) {
        let mut state = self.0.state();
        state.page = Some(page);
        state.publish();
    }

    pub fn begin(&self, session: u64, worktree: &Path, captured: Result<StartPoint>) {
        let captured = captured.map(Arc::new).map_err(|error| (&error).into());
        let mut state = self.0.state();
        let joins = self.0.supervisor.is_active_in(worktree, Some(session));
        let tree = state.trees.entry(worktree.to_owned()).or_default();
        if !joins {
            tree.first_running = session;
        }
        let before = tree.start();
        let runs = self.0.supervisor.runs_in(worktree);
        tree.starts.push((session, captured.clone()));
        if let Ok(start) = &captured {
            tree.observe_start(start, worktree, &runs);
        }
        if before.is_none() {
            tree.restart(worktree);
        }
        tree.list_files(&runs);
        if tree.polling.is_none() && tree.start().is_some() {
            let (sender, stop) = channel();
            tree.polling = Some(sender);
            let watch = Arc::downgrade(&self.0);
            let worktree = worktree.to_owned();
            thread::spawn(move || keep_reading(&watch, &worktree, &stop));
        }
        state.publish();
    }

    pub fn forget(&self, session: u64) {
        let mut state = self.0.state();
        let Some((worktree, tree)) = state.trees.iter_mut().find(|(_, tree)| {
            let mut starts = tree.starts.iter();
            starts.any(|(id, _)| *id == session)
        }) else {
            return;
        };
        let worktree = worktree.clone();
        tree.starts.retain(|(id, _)| *id != session);
        if tree.starts.is_empty() {
            state.trees.remove(&worktree);
        } else {
            if let Some((last, _)) = tree.starts.last() {
                tree.first_running = tree.first_running.min(*last);
            }
            tree.restart(&worktree);
            tree.list_files(&self.0.supervisor.runs_in(&worktree));
        }
        state.publish();
        drop(state);
        self.0.refresh(&worktree, false);
    }

    pub fn start_of(&self, worktree: &Path) -> Result<Arc<StartPoint>> {
        let state = self.0.state();
        let tree = state.trees.get(worktree);
        tree.and_then(Tree::start).ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "no agent start point is known for this worktree",
            )
        })
    }

    pub(crate) fn refresh_for_review(&self, worktree: &Path) {
        let review = self
            .0
            .state()
            .trees
            .get(worktree)
            .filter(|tree| tree.polling.is_none())
            .map(|tree| tree.review.clone());
        if let Some(review) = review {
            let _guard = review.lock().unwrap_or_else(PoisonError::into_inner);
            if !self.is_polling(worktree) {
                self.0.refresh(worktree, true);
            }
        }
    }

    pub fn is_polling(&self, worktree: &Path) -> bool {
        let state = self.0.state();
        state
            .trees
            .get(worktree)
            .is_some_and(|tree| tree.polling.is_some())
    }

    pub(crate) fn leave_page(&self) {
        self.0.state().page = None;
    }

    pub fn stop(&self) {
        let mut state = self.0.state();
        state.page = None;
        for tree in state.trees.values_mut() {
            tree.polling = None;
        }
    }
}

impl Watch {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn refresh(&self, worktree: &Path, reads_files: bool) {
        let found = self.state().trees.get(worktree).and_then(|tree| {
            Some(Reading {
                start: tree.start()?,
                origin: tree.origin()?,
                previous: tree.snapshot.clone(),
                committed: tree.committed.clone(),
                status: tree.status.clone(),
                verified: tree.changes.verified.clone(),
            })
        });
        let Some(reading) = found else {
            return;
        };
        let start = &reading.start;
        let previous = reading.previous.as_ref();
        let polled = if reads_files {
            branch_trail::poll_files(start, previous)
        } else {
            branch_trail::poll(start, previous)
        };
        let (poll, snapshot) = match polled {
            Ok((poll, snapshot)) => (Ok(poll), Some(snapshot)),
            Err(error) => (Err(error), None),
        };
        if snapshot.as_ref().is_some_and(|snapshot| !snapshot.is_fresh) {
            return;
        }
        let mut committed = reading.committed.clone();
        let mut files = Vec::new();
        let mut status = match (poll, &snapshot) {
            (Ok(poll), Some(snapshot)) => {
                let head = poll.current.head.clone();
                let known = reading.status.filter(|_| !snapshot.refs_changed);
                let mut status = BranchStatus::read(start, poll, snapshot, known);
                let branch = status.current.as_ref().and_then(|now| now.branch.clone());
                match changed_since(worktree, &reading.origin, branch, &head, committed.take()) {
                    Ok(found) => match &snapshot.paths {
                        Ok(paths) => {
                            files = since_start(worktree, &found.paths, paths);
                            committed = Some(found);
                        }
                        Err(error) => status.files_error = Some(error.as_ref().into()),
                    },
                    Err(error) => status.files_error = Some((&error).into()),
                }
                status
            }
            (Err(error), _) => BranchStatus::failed(start, &error),
            (Ok(_), None) => return,
        };
        let start_commit = committed.as_ref().map(|committed| committed.from.as_str());
        let verified =
            start_commit.map(|from| self.verify(worktree, from, &files, reading.verified));
        let runs = self.supervisor.runs_in(worktree);
        let mut state = self.state();
        let Some(tree) = state.trees.get_mut(worktree) else {
            return;
        };
        let is_same = |now: Option<Arc<StartPoint>>, then: &Arc<StartPoint>| {
            now.is_some_and(|now| Arc::ptr_eq(&now, then))
        };
        if !is_same(tree.start(), start) || !is_same(tree.origin(), &reading.origin) {
            return;
        }
        if let Some(snapshot) = &snapshot
            && status.files_error.is_none()
        {
            let branch = status
                .current
                .as_ref()
                .and_then(|now| now.branch.as_deref());
            tree.changes.arrive(branch);
            tree.changes.observe(files, snapshot.read_at, &runs);
            tree.changes.verified = verified.unwrap_or_default();
            (status.files, status.files_omitted) = tree.changes.listed(&runs);
            status.secrets = tree.changes.exposed_secrets();
        }
        tree.snapshot = snapshot;
        tree.committed = committed;
        if tree.status.as_ref() != Some(&status) {
            tree.status = Some(status);
            state.publish();
        }
    }

    fn verify(
        &self,
        worktree: &Path,
        start: &str,
        files: &[ChangedPath],
        mut known: BTreeMap<String, Verified>,
    ) -> BTreeMap<String, Verified> {
        let impacts = self.supervisor.impacts();
        let known_or_told = |error| eprintln!("cannot verify who changed files: {error}");
        let revision = impacts
            .revision(worktree)
            .map_err(known_or_told)
            .ok()
            .flatten();
        let mut verified = BTreeMap::new();
        for file in files {
            let known = known.remove(&file.path).filter(|known| {
                known.start == start
                    && known.modified == file.modified
                    && (known.authors.is_some() || Some(known.revision) == revision)
            });
            let found = known.or_else(|| {
                let started = || committed_text(worktree, start, &file.path).ok();
                Some(Verified {
                    modified: file.modified,
                    start: start.to_owned(),
                    revision: revision?,
                    authors: impacts
                        .authors(worktree, &file.path, started)
                        .map_err(known_or_told)
                        .ok()?,
                })
            });
            verified.extend(found.map(|found| (file.path.clone(), found)));
        }
        verified
    }

    fn rest(&self, worktree: &Path) -> bool {
        let mut state = self.state();
        if self.supervisor.is_active_in(worktree, None) {
            return false;
        }
        if let Some(tree) = state.trees.get_mut(worktree) {
            tree.polling = None;
        }
        true
    }
}

struct Reading {
    start: Arc<StartPoint>,
    origin: Arc<StartPoint>,
    previous: Option<PollSnapshot>,
    committed: Option<Arc<Committed>>,
    status: Option<BranchStatus>,
    verified: BTreeMap<String, Verified>,
}

fn changed_since(
    worktree: &Path,
    origin: &StartPoint,
    branch: Option<String>,
    to: &str,
    known: Option<Arc<Committed>>,
) -> Result<Arc<Committed>> {
    if let Some(known) = known
        .filter(|known| known.origin == origin.head && known.branch == branch && known.to == to)
    {
        return Ok(known);
    }
    let from = origin.commit_for(branch.as_deref(), to)?;
    let paths = if from == to {
        Vec::new()
    } else {
        changed_paths::committed(worktree, &from, to)?
    };
    Ok(Arc::new(Committed {
        origin: origin.head.clone(),
        branch,
        from,
        to: to.to_owned(),
        paths,
    }))
}

fn has_settled(before: &[AgentSessionInfo], now: &[AgentSessionInfo]) -> bool {
    before.iter().any(|before| {
        let found = now.iter().find(|session| session.id == before.id);
        found.is_some_and(|now| {
            let stopped = before.is_active() && !now.is_active();
            stopped || (before.state == "running" && now.state == "waiting")
        })
    })
}

fn root_stamp(worktree: &Path) -> [Option<SystemTime>; 2] {
    [worktree.to_owned(), worktree.join(".gitignore")].map(|path| {
        path.symlink_metadata()
            .and_then(|found| found.modified())
            .ok()
    })
}

fn keep_reading(watch: &Weak<Watch>, worktree: &Path, stop: &Receiver<()>) {
    let mut before = Vec::new();
    let mut root = root_stamp(worktree);
    loop {
        let Some(watch) = watch.upgrade() else {
            return;
        };
        let sessions = watch.supervisor.sessions_in(worktree);
        let is_active = sessions.iter().any(AgentSessionInfo::is_active);
        let root_before = std::mem::replace(&mut root, root_stamp(worktree));
        let reads_files = !is_active || root != root_before || has_settled(&before, &sessions);
        watch.refresh(worktree, reads_files);
        before = sessions;
        if !is_active && watch.rest(worktree) {
            return;
        }
        drop(watch);
        if stop.recv_timeout(POLL_INTERVAL) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}
