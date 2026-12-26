use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use flow_local::error::{Error, ErrorCode, Result};

const MAX_STARTING: usize = 8;
const MAX_SERVER_STARTS: usize = 2;
const MAX_WAITING: usize = 64;

#[derive(Default)]
pub(super) struct LaunchQueue {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    active: usize,
    resuming: bool,
    resume_keys: HashSet<String>,
    server: usize,
    paused: usize,
    next: u64,
    preparing: HashSet<u64>,
    waiting: VecDeque<Request>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    New,
    Resume,
    Setup(u64),
}

pub(crate) struct Pending {
    queue: Arc<LaunchQueue>,
    resume_id: Option<String>,
    ticket: u64,
}

impl Drop for Pending {
    fn drop(&mut self) {
        let mut state = self.queue.lock();
        state.preparing.remove(&self.ticket);
        if let Some(id) = &self.resume_id {
            state.resume_keys.remove(id);
        }
    }
}

struct Request {
    ticket: u64,
    server: bool,
    origin: Origin,
}

pub(super) struct Slot<'a> {
    queue: &'a LaunchQueue,
    server: bool,
    origin: Origin,
    pub(super) waited: bool,
    pending: Option<Pending>,
}

pub(super) struct Pause<'a>(&'a LaunchQueue);

impl State {
    fn check_capacity(&self) -> Result<()> {
        if self.paused != 0 {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "agent startup was cancelled",
            ));
        }
        if self.waiting.len() + self.preparing.len() >= MAX_WAITING {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "agent startup queue is full, retry after a launch finishes",
            ));
        }
        Ok(())
    }
}

impl LaunchQueue {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn busy(&self) -> bool {
        let state = self.lock();
        state.active != 0 || !state.waiting.is_empty() || !state.preparing.is_empty()
    }

    pub(super) fn prepare(self: &Arc<Self>) -> Result<Pending> {
        self.register(None)
    }

    pub(super) fn prepare_resume(self: &Arc<Self>, id: &str) -> Result<Pending> {
        self.register(Some(id))
    }

    fn register(self: &Arc<Self>, resume_id: Option<&str>) -> Result<Pending> {
        let mut state = self.lock();
        state.check_capacity()?;
        if let Some(id) = resume_id
            && !state.resume_keys.insert(id.to_owned())
        {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                "a resume request for this session is already running in Desk",
            ));
        }
        let ticket = state.next;
        state.next += 1;
        state.preparing.insert(ticket);
        Ok(Pending {
            queue: Arc::clone(self),
            resume_id: resume_id.map(str::to_owned),
            ticket,
        })
    }

    pub(super) fn admit(&self, server: bool, origin: Origin, pending: Pending) -> Result<Slot<'_>> {
        let mut slot = self.acquire(server, origin, Some(&pending), || true)?;
        slot.pending = Some(pending);
        Ok(slot)
    }

    pub(super) fn enter(&self, server: bool, origin: Origin) -> Result<Slot<'_>> {
        self.acquire(server, origin, None, || true)
    }

    pub(super) fn acquire(
        &self,
        server: bool,
        origin: Origin,
        pending: Option<&Pending>,
        ready: impl FnOnce() -> bool,
    ) -> Result<Slot<'_>> {
        let mut state = self.lock();
        let cancelled = || Error::new(ErrorCode::InvalidArgument, "agent startup was cancelled");
        if state.paused != 0 || !ready() {
            return Err(cancelled());
        }
        if let Some(pending) = pending
            && (!std::ptr::eq(self, pending.queue.as_ref())
                || !state.preparing.remove(&pending.ticket))
        {
            return Err(cancelled());
        }
        state.check_capacity()?;
        let ticket = state.next;
        state.next += 1;
        state.waiting.push_back(Request {
            ticket,
            server,
            origin,
        });
        let mut waited = false;
        loop {
            if !state.waiting.iter().any(|r| r.ticket == ticket) {
                return Err(cancelled());
            }
            if state.active < MAX_STARTING
                && let Some(index) = state.waiting.iter().position(|r| {
                    (!r.server || state.server < MAX_SERVER_STARTS)
                        && (r.origin != Origin::Resume || !state.resuming)
                })
                && state.waiting[index].ticket == ticket
            {
                state.waiting.remove(index);
                state.active += 1;
                state.resuming |= origin == Origin::Resume;
                state.server += usize::from(server);
                self.changed.notify_all();
                return Ok(Slot {
                    queue: self,
                    pending: None,
                    server,
                    origin,
                    waited,
                });
            }
            waited = true;
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub(super) fn cancel(&self, id: u64) {
        self.lock()
            .waiting
            .retain(|r| r.origin != Origin::Setup(id));
        self.changed.notify_all();
    }

    pub(super) fn pause(&self) -> Pause<'_> {
        let mut state = self.lock();
        state.paused += 1;
        state.preparing.clear();
        state.waiting.clear();
        self.changed.notify_all();
        while state.active != 0 {
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        Pause(self)
    }
}

impl Drop for Pause<'_> {
    fn drop(&mut self) {
        self.0.lock().paused -= 1;
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut state = self.queue.lock();
        state.active -= 1;
        if self.origin == Origin::Resume {
            state.resuming = false;
        }
        state.server -= usize::from(self.server);
        self.queue.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::{Duration, Instant};

    fn wait_for(predicate: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !predicate() {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
    }

    #[test]
    fn giữ_chỗ_trước_khi_tra_lịch_sử_và_nhả_khi_hủy_hoặc_hoàn_tất() {
        let queue = Arc::new(LaunchQueue::default());
        let request = || queue.prepare_resume("session");
        let lookup = request().unwrap();
        assert!(request().is_err());
        drop(lookup);
        let opening = queue
            .admit(false, Origin::Resume, request().unwrap())
            .unwrap();
        assert!(request().is_err());
        drop(opening);
        assert!(request().is_ok());
    }

    #[test]
    fn đủ_suất_model_vẫn_mở_được_cli_khác_và_hủy_đúng_phiên() {
        let queue = LaunchQueue::default();
        let slots: Vec<_> = (0..2)
            .map(|_| queue.enter(true, Origin::New).unwrap())
            .collect();
        thread::scope(|scope| {
            let waiting = scope.spawn(|| queue.enter(true, Origin::Setup(42)).is_err());
            wait_for(|| queue.lock().waiting.len() == 1);
            let other = queue.enter(false, Origin::New).unwrap();
            queue.cancel(42);
            assert!(waiting.join().unwrap());
            drop(other);
        });
        drop(slots);
        assert!(queue.enter(true, Origin::New).is_ok());
    }

    #[test]
    fn từ_chối_lượt_thứ_65_đang_chờ_và_dừng_hết_không_mở_lại_lượt_cũ() {
        let queue = LaunchQueue::default();
        let slots: Vec<_> = (0..8)
            .map(|_| queue.enter(false, Origin::New).unwrap())
            .collect();
        thread::scope(|scope| {
            let waiting: Vec<_> = (0..64)
                .map(|_| scope.spawn(|| queue.enter(false, Origin::New).is_err()))
                .collect();
            wait_for(|| queue.lock().waiting.len() == 64);
            assert!(queue.enter(false, Origin::New).is_err());
            let stopping = scope.spawn(|| queue.pause());
            wait_for(|| queue.lock().paused > 0);
            assert!(queue.enter(false, Origin::New).is_err());
            drop(slots);
            drop(stopping.join().unwrap());
            for worker in waiting {
                assert!(worker.join().unwrap());
            }
        });
        assert!(queue.enter(false, Origin::New).is_ok());
    }

    #[test]
    fn tiếp_tục_từng_phiên_theo_thứ_tự_mà_không_chặn_lượt_mới() {
        let queue = LaunchQueue::default();
        let first = queue.enter(false, Origin::Resume).unwrap();
        thread::scope(|scope| {
            let second = scope.spawn(|| queue.enter(false, Origin::Resume).unwrap());
            wait_for(|| queue.lock().waiting.len() == 1);
            let third = scope.spawn(|| queue.enter(false, Origin::Resume).unwrap());
            wait_for(|| queue.lock().waiting.len() == 2);
            assert!(!queue.enter(false, Origin::New).unwrap().waited);
            drop(first);
            let next = second.join().unwrap();
            assert!(next.waited);
            assert!(!third.is_finished());
            drop(next);
            assert!(third.join().unwrap().waited);
        });
        assert!(!queue.busy());
    }

    #[test]
    fn dừng_tất_cả_hủy_lượt_mở_thật_đang_chờ_trước_khi_chạy_cli() {
        use crate::agents::{AgentDefinition, AgentSupervisor};
        use std::path::Path;
        let root = tempfile::tempdir().unwrap();
        let supervisor = AgentSupervisor::with_hook_state(
            std::sync::Arc::new(flow_terminal::Supervisor::new(1024)),
            root.path().join("events.jsonl"),
        );
        let mut agent = AgentDefinition::new("test", Path::new("/bin/true"), "local");
        agent.enabled = true;
        let queue = &supervisor.launches;
        let slots: Vec<_> = (0..MAX_STARTING)
            .map(|_| queue.enter(false, Origin::New).unwrap())
            .collect();
        thread::scope(|scope| {
            let waiting = scope.spawn(|| supervisor.start(&agent, "main".into(), root.path()));
            wait_for(|| queue.lock().waiting.len() == 1);
            assert!(supervisor.has_running());
            let stop = scope.spawn(|| supervisor.stop_all());
            wait_for(|| queue.lock().paused != 0);
            drop(slots);
            stop.join().unwrap();
            assert!(
                waiting
                    .join()
                    .unwrap()
                    .unwrap_err()
                    .to_string()
                    .contains("cancelled")
            );
        });
        assert!(supervisor.list().is_empty());
        assert!(!supervisor.has_running());
    }

    #[test]
    fn dừng_khi_đang_tra_lịch_sử_không_thể_mở_muộn() {
        let queue = std::sync::Arc::new(LaunchQueue::default());
        let pending = queue.prepare().unwrap();
        assert!(queue.busy());
        drop(queue.pause());
        assert!(!queue.busy());
        assert!(queue.admit(false, Origin::Resume, pending).is_err());
        let fresh = queue.prepare().unwrap();
        assert!(queue.admit(false, Origin::Resume, fresh).is_ok());
    }

    #[test]
    fn yêu_cầu_đang_chuẩn_bị_tính_vào_hạn_mức_và_trả_chỗ_khi_lỗi() {
        let queue = Arc::new(LaunchQueue::default());
        let mut pending: Vec<_> = (0..MAX_WAITING).map(|_| queue.prepare().unwrap()).collect();
        assert!(queue.prepare().is_err());
        drop(pending.pop());
        let replacement = queue.prepare().unwrap();
        let slot = queue.admit(false, Origin::New, replacement).unwrap();
        assert!(queue.prepare().is_ok());
        drop(slot);
        drop(pending);
        assert!(!queue.busy());
    }
}
