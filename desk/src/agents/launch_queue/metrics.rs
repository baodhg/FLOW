use super::{LaunchQueue, Resource};
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

const WINDOW: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Granted,
    Borrowed,
    TimedOut,
}

#[derive(Clone)]
struct Sample {
    resource: Resource,
    wait: Duration,
    outcome: Outcome,
}

#[derive(Default)]
pub(super) struct History {
    samples: VecDeque<Sample>,
    replaced: u64,
    pub(super) cancelled: u64,
}

impl History {
    pub(super) fn record(&mut self, resource: &Resource, wait: Duration, outcome: Outcome) {
        if self.samples.len() == WINDOW {
            self.samples.pop_front();
            self.replaced = self.replaced.saturating_add(1);
        }
        self.samples.push_back(Sample {
            resource: resource.clone(),
            wait,
            outcome,
        });
    }
}

#[derive(Default)]
pub struct StartupMetrics {
    pub active: usize,
    pub waiting: usize,
    pub granted: usize,
    pub borrowed: usize,
    pub timed_out: usize,
    pub p50: Option<Duration>,
    pub p95: Option<Duration>,
}

impl StartupMetrics {
    pub fn timeout_rate(&self) -> Option<f64> {
        let count = self.granted + self.timed_out;
        if count == 0 {
            return None;
        }
        Some(self.timed_out as f64 / count as f64)
    }
}

#[derive(Default)]
struct Counts {
    metrics: StartupMetrics,
    waits: Vec<Duration>,
}

impl Counts {
    fn add(&mut self, sample: &Sample) {
        self.waits.push(sample.wait);
        if sample.outcome == Outcome::TimedOut {
            self.metrics.timed_out += 1;
        } else {
            self.metrics.granted += 1;
            self.metrics.borrowed += usize::from(sample.outcome == Outcome::Borrowed);
        }
    }

    fn finish(mut self) -> StartupMetrics {
        let n = self.waits.len();
        if n > 0 {
            self.waits.sort_unstable();
            self.metrics.p50 = Some(self.waits[n.div_ceil(2) - 1]);
            self.metrics.p95 = Some(self.waits[(95 * n).div_ceil(100) - 1]);
        }
        self.metrics
    }
}

pub struct SchedulerMetrics {
    pub preparing: usize,
    pub capacity: usize,
    pub cancelled: u64,
    pub replaced: u64,
    pub total: StartupMetrics,
    pub groups: BTreeMap<Resource, StartupMetrics>,
}

impl LaunchQueue {
    pub(in crate::agents) fn metrics(&self) -> SchedulerMetrics {
        let state = self.lock();
        let preparing = state.preparing.len();
        let capacity = state.budget.limits().0;
        let cancelled = state.history.cancelled;
        let replaced = state.history.replaced;
        let samples = state.history.samples.clone();
        let active: Vec<_> = state.active.iter().map(|r| r.resource.clone()).collect();
        let waiting: Vec<_> = state.waiting.iter().map(|r| r.resource.clone()).collect();
        drop(state);

        let mut groups = BTreeMap::<Resource, Counts>::new();
        let mut total = Counts::default();
        total.metrics.active = active.len();
        total.metrics.waiting = waiting.len();
        for resource in active {
            groups.entry(resource).or_default().metrics.active += 1;
        }
        for resource in waiting {
            groups.entry(resource).or_default().metrics.waiting += 1;
        }
        for sample in samples {
            total.add(&sample);
            groups
                .entry(sample.resource.clone())
                .or_default()
                .add(&sample);
        }
        SchedulerMetrics {
            preparing,
            capacity,
            cancelled,
            replaced,
            total: total.finish(),
            groups: groups
                .into_iter()
                .map(|(key, counts)| (key, counts.finish()))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cửa_sổ_giới_hạn_đếm_mẫu_thay_thế_và_chọn_phân_vị_theo_hạng() {
        let queue = LaunchQueue::default();
        assert_eq!(queue.metrics().total.timeout_rate(), None);
        let mut state = queue.lock();
        state
            .history
            .record(&Resource::Server, Duration::ZERO, Outcome::TimedOut);
        for ms in (1..=256).rev() {
            state.history.record(
                &Resource::Local,
                Duration::from_millis(ms),
                if ms == 256 {
                    Outcome::TimedOut
                } else {
                    Outcome::Granted
                },
            );
        }
        drop(state);
        let result = queue.metrics();
        assert_eq!(result.replaced, 1);
        assert_eq!(result.groups.len(), 1);
        assert_eq!(result.total.p50, Some(Duration::from_millis(128)));
        assert_eq!(result.total.p95, Some(Duration::from_millis(244)));
        assert_eq!(result.total.timeout_rate(), Some(1.0 / 256.0));
    }
}
