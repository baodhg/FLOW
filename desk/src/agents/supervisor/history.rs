use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use flow_local::agent_protocol::{Activity, ActivityUpdate};

use super::Start;
use crate::agent_launch::Speed;

pub(super) const LONG_AFTER: Duration = Duration::from_secs(120);
const MAX_PROFILES: usize = 64;
const WINDOW: usize = 16;
const MIN_SAMPLES: usize = 5;

#[derive(PartialEq, Eq, Clone, serde::Deserialize, serde::Serialize)]
pub(crate) struct Profile {
    agent: String,
    provider: String,
    program: PathBuf,
    model: Option<String>,
    effort: Option<String>,
    speed: Speed,
}

impl Profile {
    pub fn new(start: &Start<'_>) -> Self {
        let selection = &start.launch.selection;
        Self {
            agent: start.definition.name.clone(),
            provider: start.definition.provider.clone(),
            program: start.definition.program.clone(),
            model: selection.model.clone(),
            effort: selection.effort.clone(),
            speed: selection.speed,
        }
    }

    pub fn running(&self, model: Option<&str>, effort: Option<&str>) -> Self {
        Self {
            model: model.map(str::to_owned),
            effort: effort.map(str::to_owned),
            ..self.clone()
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Policy {
    pub stall_after: Duration,
    pub sample_count: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            stall_after: LONG_AFTER,
            sample_count: 0,
        }
    }
}

#[derive(Default)]
pub(super) struct CachedPolicy {
    snapshot: std::sync::Weak<History>,
    policy: Policy,
}

impl CachedPolicy {
    pub fn resolve<'a>(
        &mut self,
        history: &Arc<History>,
        lookup: impl FnOnce() -> Option<&'a Arc<Profile>>,
    ) -> Policy {
        if self.snapshot.as_ptr() != Arc::as_ptr(history) {
            let Some(profile) = lookup() else {
                return Policy::default();
            };
            self.policy = history.policy(profile);
            self.snapshot = Arc::downgrade(history);
        }
        self.policy
    }
}

#[derive(Clone, Default)]
struct Samples {
    times: VecDeque<u64>,
    policy: Policy,
}

impl Samples {
    fn push(&mut self, elapsed_ms: u64) {
        if self.times.len() == WINDOW {
            self.times.pop_front();
        }
        self.times.push_back(elapsed_ms);
        let n = self.times.len();
        self.policy.sample_count = n;
        if n >= MIN_SAMPLES {
            let mut sorted = [0; WINDOW];
            for (dest, time) in sorted.iter_mut().zip(&self.times) {
                *dest = *time;
            }
            sorted[..n].sort_unstable();
            let twice_median = sorted[(n - 1) / 2].saturating_add(sorted[n / 2]);
            self.policy.stall_after =
                Duration::from_secs(twice_median.div_ceil(1000).clamp(LONG_AFTER.as_secs(), 600));
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct History(VecDeque<(Arc<Profile>, Arc<Samples>)>);

impl History {
    pub fn policy(&self, profile: &Profile) -> Policy {
        self.0
            .iter()
            .find(|(key, _)| key.as_ref() == profile)
            .map(|(_, samples)| samples.policy)
            .unwrap_or_default()
    }

    pub fn observe(
        history: &mut Arc<Self>,
        profile: &Arc<Profile>,
        previous: Option<&ActivityUpdate>,
        event: &ActivityUpdate,
    ) {
        let Some(last) = previous else { return };
        let Some(start) = last.turn_start() else {
            return;
        };
        if !matches!(event.activity, Activity::Done)
            || event.at_ms <= start
            || event.at_ms < last.at_ms
            || last
                .agent_session_id
                .as_ref()
                .zip(event.agent_session_id.as_ref())
                .is_some_and(|(a, b)| a != b)
        {
            return;
        }
        let entries = &mut Arc::make_mut(history).0;
        let mut samples = entries
            .iter()
            .position(|(key, _)| key == profile)
            .and_then(|index| entries.remove(index))
            .map(|(_, samples)| samples)
            .unwrap_or_default();
        Arc::make_mut(&mut samples).push(event.at_ms - start);
        entries.push_front((profile.clone(), samples));
        entries.truncate(MAX_PROFILES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(agent: &str, model: &str, effort: &str, speed: Speed) -> Arc<Profile> {
        Arc::new(Profile {
            agent: agent.into(),
            provider: "local".into(),
            program: "cli".into(),
            model: Some(model.into()),
            effort: Some(effort.into()),
            speed,
        })
    }

    fn event(activity: Activity, at_ms: u64) -> ActivityUpdate {
        ActivityUpdate {
            activity,
            at_ms,
            session: "s".into(),
            agent_session_id: None,
        }
    }

    #[test]
    fn trung_vị_chống_ngoại_lệ_và_cửa_sổ_trượt_có_giới_hạn() {
        let mut samples = Samples::default();
        for ms in [100000, 100000, 150000, u64::MAX] {
            samples.push(ms);
            assert_eq!(samples.policy.stall_after, LONG_AFTER);
        }
        samples.push(150000);
        assert_eq!(samples.policy.stall_after.as_secs(), 300);
        samples.push(50000);
        assert_eq!(samples.policy.stall_after.as_secs(), 250);
        for _ in 0..WINDOW {
            samples.push(u64::MAX);
        }
        assert_eq!(samples.policy.stall_after.as_secs(), 600);
        for _ in 0..WINDOW {
            samples.push(1);
        }
        assert_eq!(samples.policy.stall_after, LONG_AFTER);
        assert_eq!(samples.policy.sample_count, WINDOW);
    }

    #[test]
    fn tách_cấu_hình_và_loại_mẫu_chờ_quyền_sai_phiên_hoặc_lùi_giờ() {
        let key = profile("a", "m", "high", Speed::Fast);
        let mut history = Arc::new(History::default());
        let start = event(Activity::Working, 10);
        let mut end = event(Activity::Done, 100010);
        for last in [
            event(Activity::Waiting { question: None }, 10),
            event(Activity::Working, 100010),
            event(Activity::Working, 100011),
            end.clone(),
        ] {
            History::observe(&mut history, &key, Some(&last), &end);
        }
        end.agent_session_id = Some("new".into());
        let mut other = start.clone();
        other.agent_session_id = Some("old".into());
        History::observe(&mut history, &key, Some(&other), &end);
        assert_eq!(history.policy(&key).sample_count, 0);
        let before = history.clone();
        History::observe(&mut history, &key, Some(&start), &end);
        assert_eq!(before.policy(&key).sample_count, 0);
        assert_eq!(
            history
                .policy(&profile("a", "m", "high", Speed::Fast))
                .sample_count,
            1
        );
        for different in [
            profile("b", "m", "high", Speed::Fast),
            profile("a", "n", "high", Speed::Fast),
            profile("a", "m", "low", Speed::Fast),
            profile("a", "m", "high", Speed::Standard),
        ] {
            assert_eq!(history.policy(&different).sample_count, 0);
        }
        for i in 0..MAX_PROFILES {
            let next = profile("a", &i.to_string(), "high", Speed::Fast);
            History::observe(&mut history, &next, Some(&start), &end);
        }
        assert_eq!(history.0.len(), MAX_PROFILES);
        assert_eq!(history.policy(&key).sample_count, 0);
    }

    #[test]
    fn chỉ_tra_lại_khi_lịch_sử_đổi_và_không_nhớ_lần_thiếu_cấu_hình() {
        let key = profile("a", "m", "high", Speed::Fast);
        let mut cache = CachedPolicy::default();
        let mut history = Arc::new(History::default());
        assert_eq!(cache.resolve(&history, || None).sample_count, 0);
        assert_eq!(cache.resolve(&history, || Some(&key)).sample_count, 0);
        assert_eq!(cache.resolve(&history, || unreachable!()).sample_count, 0);
        let previous = history.clone();
        History::observe(
            &mut history,
            &key,
            Some(&event(Activity::Working, 5)),
            &event(Activity::Done, 100005),
        );
        assert_eq!(cache.resolve(&history, || Some(&key)).sample_count, 1);
        assert_eq!(cache.resolve(&previous, || Some(&key)).sample_count, 0);
    }
}
