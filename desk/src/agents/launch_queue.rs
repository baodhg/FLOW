pub(super) mod metrics;
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::agent_launch::AgentDefinition;
use crate::agent_launch::{Network, uses_model_server};
use flow_local::error::{Error, ErrorCode, Result};

#[cfg(target_os = "macos")]
use flow_local::monitor::Pressure;

const SAMPLE_LIFETIME: Duration = Duration::from_secs(15);

#[derive(Default)]
struct Budget {
    cpu: Signal,
    memory: Signal,
}

#[derive(Default)]
struct Signal {
    level: u8,
    #[cfg(target_os = "macos")]
    recovery: u8,
    updated: Option<Instant>,
}

impl Signal {
    fn remaining(&self) -> Option<Duration> {
        SAMPLE_LIFETIME.checked_sub(self.updated?.elapsed())
    }

    fn current(&self) -> u8 {
        self.remaining().map_or(0, |_| self.level)
    }

    #[cfg(target_os = "macos")]
    fn record(&mut self, target: u8) {
        if self.remaining().is_none() {
            *self = Self::default();
        }
        self.updated = Some(Instant::now());
        if target >= self.level {
            self.level = target;
            self.recovery = 0;
        } else {
            self.recovery += 1;
            if self.recovery == 3 {
                self.level -= 1;
                self.recovery = 0;
            }
        }
    }
}

impl Budget {
    fn remaining(&self) -> Option<Duration> {
        [&self.cpu, &self.memory]
            .into_iter()
            .filter(|s| s.level > 0)
            .filter_map(Signal::remaining)
            .min()
    }

    fn limits(&self) -> (usize, usize) {
        match self.cpu.current().max(self.memory.current()) {
            2 => (1, 1),
            1 => (MAX_STARTING / 2, 1),
            _ => (MAX_STARTING, MAX_SERVER_STARTS),
        }
    }

    #[cfg(target_os = "macos")]
    fn update(&mut self, cpu: Option<f32>, pressure: Option<Pressure>) {
        if let Some(cpu) = cpu.filter(|v| v.is_finite()) {
            let level = if cpu >= 95.0 {
                2
            } else if cpu >= 85.0 {
                self.cpu.current().max(1)
            } else if cpu >= 70.0 {
                self.cpu.current()
            } else {
                0
            };
            self.cpu.record(level);
        }
        if let Some(pressure) = pressure {
            self.memory.record(match pressure {
                Pressure::Critical => 2,
                Pressure::Warning => 1,
                Pressure::Normal => 0,
            });
        }
    }
}

const MAX_STARTING: usize = 8;
const MAX_SERVER_STARTS: usize = 2;
const MAX_WAITING: usize = 64;
const BORROW_AFTER: Duration = Duration::from_secs(1);
const REPEAT_AFTER: Duration = Duration::from_millis(250);
const RECOVERY: Duration = Duration::from_secs(5);
const PRIORITY_AGE: Duration = Duration::from_secs(5);
const MAX_WAIT: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(crate) struct LaunchQueue {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    budget: Budget,
    history: metrics::History,
    active: Vec<Request>,
    grants: u64,
    last_borrow: Option<(Resource, Instant)>,
    #[cfg(all(test, target_os = "macos"))]
    peak: usize,
    resume_keys: HashSet<String>,
    paused: usize,
    next: u64,
    preparing: HashSet<u64>,
    waiting: VecDeque<Request>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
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

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Resource {
    Local,
    Server,
    Cloud(Arc<str>),
}

impl Resource {
    pub(crate) fn of(agent: &AgentDefinition) -> Self {
        if uses_model_server(agent) {
            Self::Server
        } else if Network::of(agent) == Network::Local {
            Self::Local
        } else {
            Self::Cloud(agent.provider.trim().to_lowercase().into())
        }
    }
}

struct Request {
    since: Instant,
    last_grant: u64,
    ticket: u64,
    resource: Resource,
    origin: Origin,
}

pub(crate) struct Slot<'a> {
    queue: &'a LaunchQueue,
    ticket: u64,
    pub(crate) waited: bool,
    pending: Option<Pending>,
}

pub(super) struct Pause<'a>(&'a LaunchQueue);

impl State {
    fn borrow_delay(&self, resource: &Resource, now: Instant) -> Duration {
        match &self.last_borrow {
            Some((group, at)) if group == resource && now.duration_since(*at) < RECOVERY => {
                REPEAT_AFTER
            }
            _ => BORROW_AFTER,
        }
    }

    fn spare_delay(&self, now: Instant, starting: usize) -> Option<Duration> {
        if starting != MAX_STARTING || self.active.len() != MAX_STARTING / 2 {
            return None;
        }
        let resource = &self.waiting.front()?.resource;
        if !matches!(resource, Resource::Cloud(_))
            || self
                .active
                .iter()
                .chain(&self.waiting)
                .any(|r| r.resource != *resource)
        {
            return None;
        }
        Some(self.borrow_delay(resource, now))
    }

    fn can_start(
        &self,
        request: &Request,
        starting: usize,
        server_limit: usize,
        extra: bool,
    ) -> bool {
        if request.origin == Origin::Resume
            && self.active.iter().any(|r| r.origin == Origin::Resume)
        {
            return false;
        }
        let limit = match request.resource {
            Resource::Local => return true,
            Resource::Cloud(_) => starting.div_ceil(2) + usize::from(extra),
            Resource::Server => server_limit,
        };
        self.active
            .iter()
            .filter(|r| r.resource == request.resource)
            .count()
            < limit
    }

    fn select(&self, now: Instant, starting: usize, server_limit: usize) -> Option<usize> {
        let spare = self.spare_delay(now, starting);
        self.waiting
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                let age = now.duration_since(r.since);
                age < MAX_WAIT
                    && self.can_start(
                        r,
                        starting,
                        server_limit,
                        spare.is_some_and(|delay| age >= delay),
                    )
            })
            .min_by_key(|(_, r)| {
                if now.duration_since(r.since) >= PRIORITY_AGE {
                    0
                } else {
                    r.last_grant
                }
            })
            .map(|(index, _)| index)
    }

    fn grant(&mut self, mut request: Request, now: Instant) {
        let outcome = if matches!(request.resource, Resource::Cloud(_))
            && self.active.len() == MAX_STARTING / 2
            && self.active.iter().all(|r| r.resource == request.resource)
        {
            self.last_borrow = Some((request.resource.clone(), now));
            metrics::Outcome::Borrowed
        } else {
            metrics::Outcome::Granted
        };
        self.history.record(
            &request.resource,
            now.duration_since(request.since),
            outcome,
        );
        self.grants += 1;
        request.since = now;
        request.last_grant = self.grants;
        for peer in &mut self.waiting {
            if peer.resource == request.resource {
                peer.last_grant = self.grants;
            }
        }
        self.active.push(request);
    }

    fn timeout(&self, request: &Request) -> Error {
        let held = self
            .active
            .iter()
            .any(|active| active.resource == request.resource && active.since <= request.since);
        let reason = if held && matches!(request.resource, Resource::Cloud(_)) {
            "another startup for this provider has held a slot throughout the wait"
        } else if request.origin == Origin::Resume
            && self
                .active
                .iter()
                .any(|active| active.origin == Origin::Resume)
        {
            "another session is still resuming"
        } else {
            "no eligible startup slot became available"
        };
        Error::new(
            ErrorCode::InvalidArgument,
            format!(
                "agent startup queue timed out after {} seconds: {reason}, retry manually",
                MAX_WAIT.as_secs()
            ),
        )
    }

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

    #[cfg(target_os = "macos")]
    pub(super) fn observe(&self, cpu: Option<f32>, pressure: Option<Pressure>) {
        let mut state = self.lock();
        let before = state.budget.limits();
        state.budget.update(cpu, pressure);
        if before != state.budget.limits() {
            self.changed.notify_all();
        }
    }

    pub(super) fn busy(&self) -> bool {
        let state = self.lock();
        !state.active.is_empty() || !state.waiting.is_empty() || !state.preparing.is_empty()
    }

    pub(crate) fn prepare(self: &Arc<Self>) -> Result<Pending> {
        self.register(None)
    }

    pub(crate) fn prepare_resume(self: &Arc<Self>, id: &str) -> Result<Pending> {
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

    pub(crate) fn admit(
        &self,
        resource: Resource,
        origin: Origin,
        pending: Pending,
    ) -> Result<Slot<'_>> {
        let mut slot = self.acquire(resource, origin, Some(&pending), || true)?;
        slot.pending = Some(pending);
        Ok(slot)
    }

    pub(crate) fn enter(&self, resource: Resource, origin: Origin) -> Result<Slot<'_>> {
        self.acquire(resource, origin, None, || true)
    }

    pub(crate) fn acquire(
        &self,
        resource: Resource,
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
        let last_grant = state
            .waiting
            .iter()
            .chain(&state.active)
            .filter(|r| r.resource == resource)
            .map(|r| r.last_grant)
            .max()
            .unwrap_or_default();
        state.waiting.push_back(Request {
            since: Instant::now(),
            last_grant,
            ticket,
            resource,
            origin,
        });
        let mut waited = false;
        loop {
            let Some(request) = state.waiting.iter().find(|r| r.ticket == ticket) else {
                return Err(cancelled());
            };
            let now = Instant::now();
            let age = now.duration_since(request.since);
            if age >= MAX_WAIT {
                let error = state.timeout(request);
                let group = request.resource.clone();
                state
                    .history
                    .record(&group, age, metrics::Outcome::TimedOut);
                state.waiting.retain(|r| r.ticket != ticket);
                self.changed.notify_all();
                return Err(error);
            }
            let (starting, server_limit) = state.budget.limits();
            if state.active.len() < starting
                && let Some(index) = state.select(now, starting, server_limit)
                && state.waiting[index].ticket == ticket
                && let Some(request) = state.waiting.remove(index)
            {
                state.grant(request, now);
                #[cfg(all(test, target_os = "macos"))]
                {
                    state.peak = state.peak.max(state.active.len());
                }
                self.changed.notify_all();
                return Ok(Slot {
                    queue: self,
                    pending: None,
                    ticket,
                    waited,
                });
            }
            waited = true;
            let mut timeout = if age < PRIORITY_AGE {
                PRIORITY_AGE - age
            } else {
                MAX_WAIT - age
            };
            if let Some(delay) = state.spare_delay(now, starting)
                && age < delay
            {
                timeout = timeout.min(delay - age);
            }
            if starting < MAX_STARTING {
                timeout = timeout.min(state.budget.remaining().unwrap_or_default());
            }
            state = self
                .changed
                .wait_timeout(state, timeout)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub(crate) fn cancel(&self, id: u64) {
        let mut state = self.lock();
        let before = state.waiting.len();
        state.waiting.retain(|r| r.origin != Origin::Setup(id));
        state.history.cancelled += (before - state.waiting.len()) as u64;
        self.changed.notify_all();
    }

    pub(super) fn pause(&self) -> Pause<'_> {
        let mut state = self.lock();
        state.paused += 1;
        state.preparing.clear();
        state.history.cancelled += state.waiting.len() as u64;
        state.waiting.clear();
        self.changed.notify_all();
        while !state.active.is_empty() {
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
        state.active.retain(|request| request.ticket != self.ticket);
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

    fn cloud(provider: &str) -> Resource {
        Resource::of(&AgentDefinition::new(
            "alias",
            std::path::Path::new("codex"),
            provider,
        ))
    }

    #[test]
    fn tự_thức_để_mượn_một_suất_và_chừa_chỗ_cho_nhóm_khác() {
        let queue = LaunchQueue::default();
        let slots: Vec<_> = (0..4)
            .map(|_| queue.enter(cloud("A"), Origin::New).unwrap())
            .collect();
        thread::scope(|scope| {
            let start = Instant::now();
            let worker = scope.spawn(|| queue.enter(cloud("A"), Origin::Setup(99)));
            wait_for(|| !queue.lock().waiting.is_empty());
            let deadline = start + Duration::from_secs(3);
            while !worker.is_finished() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            queue.cancel(99);
            let fifth = worker.join().unwrap().expect("expected spare slot");
            assert!(start.elapsed() >= Duration::from_secs(1));
            assert!(fifth.waited);
            let other = queue.enter(cloud("B"), Origin::New).unwrap();
            assert!(!other.waited);
            assert_eq!(queue.metrics().groups[&cloud("A")].active, 5);
            let snapshot = queue.metrics();
            assert_eq!(snapshot.total.borrowed, 1);
            assert_eq!(snapshot.total.granted, 6);
            assert_eq!(snapshot.groups[&cloud("B")].borrowed, 0);
            assert_eq!(snapshot.total.timeout_rate(), Some(0.0));
            eprintln!(
                "provider A p95: {:?}",
                queue.metrics().groups[&cloud("A")].p95
            );
        });
        drop(slots);
    }

    #[test]
    fn mượn_suất_có_ngưỡng_phục_hồi_và_tôn_trọng_tải_máy() {
        let queue = LaunchQueue::default();
        let _slots: Vec<_> = (0..4)
            .map(|_| queue.enter(cloud("A"), Origin::New).unwrap())
            .collect();
        let mut state = queue.lock();
        let now = Instant::now();
        let request = |provider: &str, ticket| Request {
            resource: cloud(provider),
            ticket,
            origin: Origin::New,
            since: now,
            last_grant: 0,
        };
        state.waiting.push_back(request("A", 50));
        assert_eq!(state.select(now + Duration::from_millis(999), 8, 2), None);
        let later = now + Duration::from_secs(1);
        state.waiting.push_back(request("B", 51));
        assert_eq!(state.select(later, 8, 2), Some(1));
        state.waiting.pop_back();
        assert_eq!(state.select(later, 8, 2), Some(0));
        let first = state.waiting.pop_front().unwrap();
        state.grant(first, later);
        let mut next = request("A", 52);
        next.since = later;
        state.waiting.push_back(next);
        let warm = later + Duration::from_millis(250);
        assert_eq!(state.select(warm, 8, 2), None);
        state.active.pop();
        assert_eq!(state.select(warm, 8, 2), Some(0));
        state.waiting[0].since = later + Duration::from_secs(6);
        assert_eq!(state.select(warm + Duration::from_secs(6), 8, 2), None);
        state.active.truncate(2);
        assert_eq!(state.select(later + Duration::from_secs(8), 4, 1), None);
    }

    #[test]
    fn đo_đúng_suất_theo_nhóm_và_loại_lượt_hủy_khỏi_mẫu_chờ() {
        let queue = Arc::new(LaunchQueue::default());
        let pending = queue.prepare().unwrap();
        let slots: Vec<_> = (0..4)
            .map(|_| queue.enter(cloud("A"), Origin::New).unwrap())
            .collect();
        let other = queue.enter(cloud("B"), Origin::New).unwrap();
        thread::scope(|scope| {
            let job = scope.spawn(|| queue.enter(cloud(" a "), Origin::Setup(77)).is_err());
            wait_for(|| queue.lock().waiting.len() == 1);
            let snapshot = queue.metrics();
            queue.cancel(77);
            assert!(job.join().unwrap());
            assert_eq!(snapshot.preparing, 1);
            assert_eq!(snapshot.total.waiting, 1);
            assert_eq!(snapshot.total.active, 5);
            assert_eq!(snapshot.groups[&cloud("A")].waiting, 1);
            assert_eq!(snapshot.groups[&cloud("B")].active, 1);
            assert_eq!(snapshot.groups[&cloud("A")].active, 4);
        });
        drop((slots, other, pending));
        let snapshot = queue.metrics();
        assert_eq!(snapshot.total.active, 0);
        assert_eq!(snapshot.total.waiting, 0);
        assert_eq!(snapshot.total.granted, 5);
        assert_eq!(snapshot.total.timeout_rate(), Some(0.0));
        assert_eq!(snapshot.cancelled, 1);
    }

    #[test]
    fn luân_phiên_nhà_cung_cấp_và_giữ_thứ_tự_trong_từng_nhóm() {
        let queue = LaunchQueue::default();
        let first = queue.enter(cloud("A"), Origin::Resume).unwrap();
        let order = Mutex::new(Vec::new());
        thread::scope(|scope| {
            for (index, provider) in ["A", "A", "B", "B", "C"].into_iter().enumerate() {
                let (queue, order) = (&queue, &order);
                scope.spawn(move || {
                    let _slot = queue.enter(cloud(provider), Origin::Resume).unwrap();
                    order.lock().unwrap().push(index);
                });
                wait_for(|| queue.lock().waiting.len() == index + 1);
            }
            drop(first);
        });
        assert_eq!(*order.lock().unwrap(), [2, 4, 0, 3, 1]);
    }

    #[test]
    fn ưu_tiên_lượt_chờ_lâu_nhưng_không_vượt_giới_hạn() {
        let queue = LaunchQueue::default();
        let head = queue.enter(cloud("A"), Origin::Resume).unwrap();
        let order = Mutex::new(Vec::new());
        thread::scope(|scope| {
            for (index, provider) in ["A", "B"].into_iter().enumerate() {
                let (queue, order) = (&queue, &order);
                scope.spawn(move || {
                    let _slot = queue.enter(cloud(provider), Origin::Resume).unwrap();
                    order.lock().unwrap().push(index);
                });
                wait_for(|| queue.lock().waiting.len() == index + 1);
            }
            {
                let mut state = queue.lock();
                state.waiting[0].since -= PRIORITY_AGE;
                assert_eq!(
                    state.select(Instant::now(), MAX_STARTING, MAX_SERVER_STARTS),
                    None
                );
            }
            drop(head);
        });
        assert_eq!(*order.lock().unwrap(), [0, 1]);
    }

    #[test]
    fn hết_hạn_tự_thức_báo_suất_bị_giữ_và_trả_khóa_tiếp_tục() {
        let queue = Arc::new(LaunchQueue::default());
        let first = queue.enter(cloud("private-label"), Origin::Resume).unwrap();
        let pending = queue.prepare_resume("past").unwrap();
        thread::scope(|scope| {
            let worker = scope.spawn(|| {
                queue
                    .admit(cloud("private-label"), Origin::Resume, pending)
                    .err()
            });
            wait_for(|| queue.lock().waiting.len() == 1);
            {
                let mut state = queue.lock();
                state.active[0].since -= MAX_WAIT;
                state.waiting[0].since -= MAX_WAIT - Duration::from_millis(50);
                queue.changed.notify_all();
            }
            let error = worker.join().unwrap().unwrap().to_string();
            assert!(error.contains("timed out") && error.contains("provider"));
            assert!(!error.contains("private-label"));
            assert!(queue.lock().waiting.is_empty());
            assert!(queue.prepare_resume("past").is_ok());
            let metrics = queue.metrics();
            assert_eq!(metrics.total.timeout_rate(), Some(0.5));
            assert_eq!(metrics.groups[&cloud("private-label")].timed_out, 1);
            assert!(queue.busy());
        });
        drop(first);
        assert!(!queue.busy());
    }

    #[test]
    fn không_đổ_lỗi_cho_lượt_bắt_đầu_sau_khi_đã_xếp_hàng() {
        let queue = LaunchQueue::default();
        let _slot = queue.enter(cloud("A"), Origin::New).unwrap();
        let mut state = queue.lock();
        state.active[0].since -= MAX_WAIT;
        let waiting = Request {
            ticket: 10,
            resource: cloud("A"),
            origin: Origin::New,
            since: state.active[0].since - Duration::from_secs(1),
            last_grant: 0,
        };
        assert!(!state.timeout(&waiting).to_string().contains("provider"));
    }

    #[test]
    #[ignore = "waits for the full startup queue deadline"]
    fn đo_thời_hạn_khi_không_có_tín_hiệu_đánh_thức() {
        let queue = LaunchQueue::default();
        let _first = queue.enter(cloud("A"), Origin::Resume).unwrap();
        let start = Instant::now();
        let error = queue.enter(cloud("A"), Origin::Resume).err().unwrap();
        let elapsed = start.elapsed();
        assert!(error.to_string().contains("provider"));
        assert!(elapsed >= MAX_WAIT);
        assert!(queue.lock().waiting.is_empty());
        println!("queue timeout: {elapsed:?}");
    }

    #[test]
    fn giới_hạn_theo_nhà_cung_cấp_khi_mở_nhiều_phiên() {
        let queue = LaunchQueue::default();
        let slots: Vec<_> = (0..4)
            .map(|_| queue.enter(cloud("OpenAI"), Origin::New).unwrap())
            .collect();
        thread::scope(|scope| {
            let resume = scope.spawn(|| {
                queue
                    .enter(cloud(" openai "), Origin::Resume)
                    .unwrap()
                    .waited
            });
            let setup = scope.spawn(|| queue.enter(cloud("OPENAI"), Origin::Setup(17)).is_err());
            wait_for(|| queue.lock().waiting.len() == 2);
            let other = queue.enter(cloud("Anthropic"), Origin::New).unwrap();
            assert!(!other.waited);
            queue.cancel(17);
            assert!(setup.join().unwrap());
            drop(slots);
            assert!(resume.join().unwrap());
        });
        assert!(!queue.busy());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn giảm_suất_theo_tải_máy_vẫn_chừa_chỗ_cho_nhà_cung_cấp_khác() {
        let queue = LaunchQueue::default();
        queue.observe(Some(88.0), None);
        let first = queue.enter(cloud("OpenAI"), Origin::New).unwrap();
        let second = queue.enter(cloud("OpenAI"), Origin::New).unwrap();
        thread::scope(|scope| {
            let waiting = scope.spawn(|| queue.enter(cloud("OpenAI"), Origin::New).unwrap().waited);
            wait_for(|| !queue.lock().waiting.is_empty() || waiting.is_finished());
            let other = queue.enter(cloud("Anthropic"), Origin::New).unwrap();
            drop(first);
            assert!(waiting.join().unwrap());
            assert!(!other.waited);
        });
        drop(second);
        queue.observe(Some(98.0), None);
        assert!(queue.enter(cloud("OpenAI"), Origin::New).is_ok());
    }

    #[test]
    fn giữ_chỗ_trước_khi_tra_lịch_sử_và_nhả_khi_hủy_hoặc_hoàn_tất() {
        let queue = Arc::new(LaunchQueue::default());
        let request = || queue.prepare_resume("session");
        let lookup = request().unwrap();
        assert!(request().is_err());
        drop(lookup);
        let opening = queue
            .admit(Resource::Local, Origin::Resume, request().unwrap())
            .unwrap();
        assert!(request().is_err());
        drop(opening);
        assert!(request().is_ok());
    }

    #[test]
    fn đủ_suất_model_vẫn_mở_được_cli_khác_và_hủy_đúng_phiên() {
        let queue = LaunchQueue::default();
        let slots: Vec<_> = (0..2)
            .map(|_| queue.enter(Resource::Server, Origin::New).unwrap())
            .collect();
        thread::scope(|scope| {
            let waiting = scope.spawn(|| queue.enter(Resource::Server, Origin::Setup(42)).is_err());
            wait_for(|| queue.lock().waiting.len() == 1);
            let other = queue.enter(Resource::Local, Origin::New).unwrap();
            queue.cancel(42);
            assert!(waiting.join().unwrap());
            drop(other);
        });
        drop(slots);
        assert!(queue.enter(Resource::Server, Origin::New).is_ok());
    }

    #[test]
    fn từ_chối_lượt_thứ_65_đang_chờ_và_dừng_hết_không_mở_lại_lượt_cũ() {
        let queue = LaunchQueue::default();
        let slots: Vec<_> = (0..8)
            .map(|_| queue.enter(Resource::Local, Origin::New).unwrap())
            .collect();
        thread::scope(|scope| {
            let waiting: Vec<_> = (0..64)
                .map(|_| scope.spawn(|| queue.enter(Resource::Local, Origin::New).is_err()))
                .collect();
            wait_for(|| queue.lock().waiting.len() == 64);
            assert!(queue.enter(Resource::Local, Origin::New).is_err());
            let stopping = scope.spawn(|| queue.pause());
            wait_for(|| queue.lock().paused > 0);
            assert!(queue.enter(Resource::Local, Origin::New).is_err());
            drop(slots);
            drop(stopping.join().unwrap());
            for worker in waiting {
                assert!(worker.join().unwrap());
            }
        });
        assert!(queue.enter(Resource::Local, Origin::New).is_ok());
    }

    #[test]
    fn tiếp_tục_từng_phiên_theo_thứ_tự_mà_không_chặn_lượt_mới() {
        let queue = LaunchQueue::default();
        let first = queue.enter(Resource::Local, Origin::Resume).unwrap();
        thread::scope(|scope| {
            let second = scope.spawn(|| queue.enter(Resource::Local, Origin::Resume).unwrap());
            wait_for(|| queue.lock().waiting.len() == 1);
            let third = scope.spawn(|| queue.enter(Resource::Local, Origin::Resume).unwrap());
            wait_for(|| queue.lock().waiting.len() == 2);
            assert!(!queue.enter(Resource::Local, Origin::New).unwrap().waited);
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
        use crate::agent_launch::AgentDefinition;
        use crate::agents::AgentSupervisor;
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
            .map(|_| queue.enter(Resource::Local, Origin::New).unwrap())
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
        assert!(
            queue
                .admit(Resource::Local, Origin::Resume, pending)
                .is_err()
        );
        let fresh = queue.prepare().unwrap();
        assert!(queue.admit(Resource::Local, Origin::Resume, fresh).is_ok());
    }

    #[test]
    fn yêu_cầu_đang_chuẩn_bị_tính_vào_hạn_mức_và_trả_chỗ_khi_lỗi() {
        let queue = Arc::new(LaunchQueue::default());
        let mut pending: Vec<_> = (0..MAX_WAITING).map(|_| queue.prepare().unwrap()).collect();
        assert!(queue.prepare().is_err());
        drop(pending.pop());
        let replacement = queue.prepare().unwrap();
        let slot = queue
            .admit(Resource::Local, Origin::New, replacement)
            .unwrap();
        assert!(queue.prepare().is_ok());
        drop(slot);
        drop(pending);
        assert!(!queue.busy());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn giảm_ngay_khi_quá_tải_và_chỉ_tăng_sau_ba_mẫu_nhẹ_liên_tiếp() {
        use flow_local::monitor::Pressure::*;
        let queue = LaunchQueue::default();
        let limits = || queue.lock().budget.limits();
        queue.observe(Some(85.0), Some(Normal));
        assert_eq!(limits(), (4, 1));
        queue.observe(Some(96.0), Some(Normal));
        assert_eq!(limits(), (1, 1));
        for cpu in [20.0, 10.0, 78.0, 30.0, 40.0] {
            queue.observe(Some(cpu), Some(Normal));
            assert_eq!(limits(), (1, 1));
        }
        queue.observe(Some(30.0), Some(Normal));
        assert_eq!(limits(), (4, 1));
        for _ in 0..3 {
            queue.observe(Some(40.0), Some(Normal));
        }
        assert_eq!(limits(), (8, 2));
        queue.observe(None, Some(Warning));
        assert_eq!(limits(), (4, 1));
        queue.observe(Some(10.0), Some(Critical));
        assert_eq!(limits(), (1, 1));
        queue.observe(None, None);
        assert_eq!(limits(), (1, 1));
        queue.lock().budget.memory.updated = Some(Instant::now() - Duration::from_secs(20));
        assert_eq!(limits(), (8, 2));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn tăng_suất_đánh_thức_lượt_chờ_mà_không_dừng_phiên_cũ() {
        use flow_local::monitor::Pressure::*;
        let queue = LaunchQueue::default();
        let active = queue.enter(Resource::Server, Origin::New).unwrap();
        queue.observe(Some(15.0), Some(Critical));
        thread::scope(|scope| {
            let worker = scope.spawn(|| queue.enter(Resource::Local, Origin::New).unwrap());
            wait_for(|| queue.lock().waiting.len() == 1);
            for _ in 0..3 {
                queue.observe(Some(10.0), Some(Normal));
            }
            wait_for(|| worker.is_finished());
            assert!(worker.join().unwrap().waited);
        });
        assert!(queue.busy());
        drop(active);
        assert!(!queue.busy());
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "samples macOS load and rotates sandboxed CLI sessions for five minutes"]
    fn năm_phút_mở_lại_sau_lỗi_khi_theo_dõi_tải_máy() {
        use crate::agent_launch::AgentDefinition;
        use crate::agents::AgentSupervisor;
        use flow_local::monitor::{Sampler, pressure};
        use std::path::Path;

        let root = tempfile::tempdir().unwrap();
        let pty = Arc::new(flow_terminal::Supervisor::new(16384));
        let supervisor =
            AgentSupervisor::with_hook_state(pty.clone(), root.path().join("events.jsonl"));
        let mut broken = AgentDefinition::new("broken", &root.path().join("missing-cli"), "local");
        broken.enabled = true;
        let mut agent = AgentDefinition::new("fixture", Path::new("/bin/sh"), "local");
        agent.enabled = true;
        agent.arguments = vec!["-c".into(), "printf READY; read -r done".into()];
        let mut sampler = Sampler::new().unwrap();
        let start = Instant::now();
        let mut cpu_samples = 0;
        let mut pressure_samples = 0;
        for round in 0..30 {
            let level = pressure();
            let cpu = sampler.read(None).cpu.map(|cpu| cpu.user + cpu.system);
            cpu_samples += usize::from(cpu.is_some());
            supervisor.observe_load(cpu, level);
            let limit = {
                let mut state = supervisor.launches.lock();
                state.peak = 0;
                state.budget.limits().0
            };
            pressure_samples += usize::from(level.is_some());
            assert!(
                supervisor
                    .start(&broken, "main".into(), root.path())
                    .is_err()
            );
            assert!(!supervisor.has_running());
            let ids = thread::scope(|scope| {
                let workers = (0..8)
                    .map(|_| {
                        scope.spawn(|| {
                            let id = supervisor
                                .start(&agent, "main".into(), root.path())
                                .unwrap();
                            pty.terminal(id)
                                .unwrap()
                                .read_until(b"READY", Duration::from_secs(10))
                                .unwrap();
                            id
                        })
                    })
                    .collect::<Vec<_>>();
                workers
                    .into_iter()
                    .map(|worker| worker.join().unwrap())
                    .collect::<Vec<_>>()
            });
            let peak = supervisor.launches.lock().peak;
            assert!((1..=limit).contains(&peak));
            for tick in 0..5 {
                if tick > 0 {
                    let cpu = sampler.read(None).cpu.map(|cpu| cpu.user + cpu.system);
                    cpu_samples += usize::from(cpu.is_some());
                    supervisor.observe_load(cpu, None);
                }
                let sessions = supervisor.list();
                assert_eq!(sessions.len(), 8);
                assert!(sessions.iter().all(|session| session.is_active()));
                let deadline = Duration::from_secs(round * 10 + tick * 2 + 2);
                thread::sleep(deadline.saturating_sub(start.elapsed()));
            }
            supervisor.stop_all();
            for id in ids {
                supervisor.forget(id).unwrap();
                pty.close(id).unwrap();
                assert!(pty.terminal(id).is_err());
            }
            assert!(supervisor.list().is_empty());
            assert!(!supervisor.has_running());
            eprintln!(
                "round={} limit={limit} peak={peak} elapsed={:?} cpu_samples={cpu_samples} pressure_samples={pressure_samples}",
                round + 1,
                start.elapsed()
            );
        }
        assert!(cpu_samples > 0 && pressure_samples > 0);
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn mẫu_của_nguồn_khác_không_xác_nhận_phục_hồi() {
        use flow_local::monitor::Pressure::*;
        let queue = LaunchQueue::default();
        queue.observe(Some(96.0), Some(Normal));
        for _ in 0..6 {
            queue.observe(None, Some(Normal));
        }
        assert_eq!(queue.lock().budget.limits(), (1, 1));
        let queue = LaunchQueue::default();
        queue.observe(Some(10.0), Some(Critical));
        for _ in 0..6 {
            queue.observe(Some(10.0), None);
        }
        assert_eq!(queue.lock().budget.limits(), (1, 1));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn hạ_suất_không_thu_hồi_lượt_đã_cấp_và_giữ_giới_hạn_model() {
        use flow_local::monitor::Pressure::*;
        let queue = LaunchQueue::default();
        let first = queue.enter(Resource::Server, Origin::New).unwrap();
        let second = queue.enter(Resource::Server, Origin::New).unwrap();
        queue.observe(Some(88.0), Some(Normal));
        thread::scope(|scope| {
            let waiting = scope.spawn(|| queue.enter(Resource::Server, Origin::Setup(9)));
            wait_for(|| queue.lock().waiting.len() == 1);
            let other = queue.enter(Resource::Local, Origin::New).unwrap();
            drop(first);
            assert_eq!(
                queue
                    .lock()
                    .active
                    .iter()
                    .filter(|r| r.resource == Resource::Server)
                    .count(),
                1
            );
            assert!(!waiting.is_finished());
            queue.observe(None, Some(Critical));
            drop(second);
            assert_eq!(queue.lock().active.len(), 1);
            assert!(!waiting.is_finished());
            drop(other);
            assert!(waiting.join().unwrap().unwrap().waited);
        });
        assert!(!queue.busy());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn tải_cpu_cao_kéo_dài_không_tự_tăng_suất() {
        let queue = LaunchQueue::default();
        queue.observe(Some(99.0), None);
        for cpu in [88.0, 92.0, 94.0] {
            queue.observe(Some(cpu), None);
        }
        assert_eq!(queue.lock().budget.limits(), (1, 1));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn tự_mở_lượt_chờ_khi_mẫu_hết_hạn_dù_không_có_tín_hiệu_mới() {
        let queue = LaunchQueue::default();
        let first = queue.enter(Resource::Local, Origin::New).unwrap();
        queue.observe(Some(96.0), None);
        let (sent, received) = std::sync::mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                let slot = queue.enter(Resource::Local, Origin::New).unwrap();
                sent.send(slot.waited).unwrap();
            });
            wait_for(|| queue.lock().waiting.len() == 1);
            let expiry = Instant::now() + Duration::from_millis(150);
            queue.lock().budget.cpu.updated = Some(expiry - SAMPLE_LIFETIME);
            queue.changed.notify_all();
            let result = received.recv_timeout(Duration::from_secs(3));
            drop(first);
            assert!(result.unwrap());
            assert!(Instant::now() >= expiry);
        });
    }
}
