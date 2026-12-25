use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::Duration;

use flow_local::branch_trail::{self, BranchPoll, BranchTrail, PollSnapshot, StartPoint};
use flow_local::error::{Error, ErrorCode, Result};
use flow_local::output::ErrorBody;
use serde::Serialize;
use tauri::ipc::Channel;

use crate::agents::AgentSupervisor;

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
    pub trail: Option<BranchTrail>,
    pub error: Option<ErrorBody>,
}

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

#[derive(Default)]
struct Tree {
    starts: Vec<(u64, Captured)>,
    status: Option<BranchStatus>,
    snapshot: Option<PollSnapshot>,
    polling: Option<Sender<()>>,
}

impl Tree {
    fn start(&self) -> Option<Arc<StartPoint>> {
        self.starts
            .iter()
            .find_map(|(_, captured)| captured.as_ref().ok())
            .cloned()
    }

    fn capture_error(&self) -> Option<ErrorBody> {
        let (_, captured) = self.starts.first()?;
        captured.as_ref().err().cloned()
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
            trail: None,
            error: None,
        }
    }

    fn read(start: &StartPoint, poll: BranchPoll) -> Self {
        let (trail, error) = match branch_trail::trail(start) {
            Ok(trail) => (Some(trail), None),
            Err(error) => (None, Some((&error).into())),
        };
        Self {
            current: Some(BranchPoint {
                branch: poll.current.branch,
                head: poll.current.head,
            }),
            changed_files: poll.current.changed_files,
            trail,
            error,
            ..Self::at_start(start)
        }
    }

    fn failed(start: &StartPoint, error: &Error) -> Self {
        Self {
            current: None,
            error: Some(error.into()),
            ..Self::at_start(start)
        }
    }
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
            tree.starts.clear();
        }
        let before = tree.start();
        tree.starts.push((session, captured));
        if before.is_none() {
            tree.restart(worktree);
        }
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
            tree.restart(&worktree);
        }
        state.publish();
        drop(state);
        self.0.refresh(&worktree);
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

    pub fn is_polling(&self, worktree: &Path) -> bool {
        let state = self.0.state();
        state
            .trees
            .get(worktree)
            .is_some_and(|tree| tree.polling.is_some())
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

    fn refresh(&self, worktree: &Path) {
        let found = self
            .state()
            .trees
            .get(worktree)
            .and_then(|tree| Some((tree.start()?, tree.snapshot.clone())));
        let Some((start, previous)) = found else {
            return;
        };
        let (status, snapshot) = match branch_trail::poll(&start, previous.as_ref()) {
            Ok((poll, snapshot)) if previous.is_some() && !poll.changed => (None, Some(snapshot)),
            Ok((poll, snapshot)) => (Some(BranchStatus::read(&start, poll)), Some(snapshot)),
            Err(error) => (Some(BranchStatus::failed(&start, &error)), None),
        };
        let mut state = self.state();
        let Some(tree) = state.trees.get_mut(worktree) else {
            return;
        };
        if !tree.start().is_some_and(|now| Arc::ptr_eq(&now, &start)) {
            return;
        }
        tree.snapshot = snapshot;
        if status.is_some() && tree.status != status {
            tree.status = status;
            state.publish();
        }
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

fn keep_reading(watch: &Weak<Watch>, worktree: &Path, stop: &Receiver<()>) {
    loop {
        let Some(watch) = watch.upgrade() else {
            return;
        };
        let is_active = watch.supervisor.is_active_in(worktree, None);
        watch.refresh(worktree);
        if !is_active && watch.rest(worktree) {
            return;
        }
        drop(watch);
        if stop.recv_timeout(POLL_INTERVAL) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}
