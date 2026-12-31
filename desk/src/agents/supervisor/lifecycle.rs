use std::time::{Duration, Instant};

use flow_local::agent_protocol::{Activity, ActivityUpdate};
use flow_terminal::OutputActivity;
use serde::Serialize;

use super::history::{LONG_AFTER, Policy};

#[derive(Clone, Debug, Serialize)]
pub struct AgentHealth {
    #[cfg(target_os = "macos")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<super::RuntimeDiagnosis>,
    pub status: HealthStatus,
    pub sample_count: usize,
    pub stall_after_seconds: u64,
    pub quiet_seconds: Option<u64>,
    pub hook_age_seconds: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Active,
    Quiet,
    Working,
    LongRunning,
    WaitingForInput,
    TurnDone,
    StallSuspected,
    OutputClosed,
    Unknown,
}

impl AgentHealth {
    fn measure(
        output: Option<OutputActivity>,
        update: Option<&ActivityUpdate>,
        now_ms: impl FnOnce() -> u64,
        policy: Policy,
    ) -> Self {
        let quiet = output.map(|o| o.quiet_for);
        let age = update
            .and_then(|event| now_ms().checked_sub(event.at_ms))
            .map(Duration::from_millis);
        let status = match update.map(|event| &event.activity) {
            _ if output.is_some_and(|o| o.closed) => HealthStatus::OutputClosed,
            Some(Activity::Waiting { .. } | Activity::TurnFailed { .. }) => {
                HealthStatus::WaitingForInput
            }
            Some(Activity::Done | Activity::Interrupted) => HealthStatus::TurnDone,
            Some(Activity::Working | Activity::ToolProgress { .. })
                if age.is_some_and(|time| time >= LONG_AFTER) =>
            {
                match quiet {
                    Some(time)
                        if time >= policy.stall_after
                            && age.is_some_and(|a| a >= policy.stall_after) =>
                    {
                        HealthStatus::StallSuspected
                    }
                    Some(_) => HealthStatus::LongRunning,
                    None => HealthStatus::Unknown,
                }
            }
            Some(Activity::Working | Activity::ToolProgress { .. }) => HealthStatus::Working,
            None => match quiet {
                Some(time) if time >= IDLE_AFTER => HealthStatus::Quiet,
                Some(_) => HealthStatus::Active,
                None => HealthStatus::Unknown,
            },
        };
        Self {
            #[cfg(target_os = "macos")]
            runtime: None,
            status,
            sample_count: policy.sample_count,
            stall_after_seconds: policy.stall_after.as_secs(),
            quiet_seconds: quiet.map(|time| time.as_secs()),
            hook_age_seconds: age.map(|time| time.as_secs()),
        }
    }
}

pub(super) const IDLE_AFTER: Duration = Duration::from_secs(8);

const SUSTAINED_AFTER: Duration = Duration::from_secs(1);

pub(super) struct OutputBurst {
    since: Option<Instant>,
    last: Instant,
}

impl OutputBurst {
    pub fn at_start(now: Instant) -> Self {
        Self {
            since: None,
            last: now,
        }
    }

    pub fn hear(&mut self, now: Instant, quiet_for: Duration) -> bool {
        let last = now.checked_sub(quiet_for).unwrap_or(self.last);
        if last.saturating_duration_since(self.last) >= IDLE_AFTER {
            self.since = Some(last);
        }
        self.last = self.last.max(last);
        self.since
            .is_none_or(|since| self.last.duration_since(since) >= SUSTAINED_AFTER)
    }
}

#[derive(Clone, Copy)]
pub(super) enum ProcessState {
    Setup,
    Live(Option<OutputActivity>),
    Exited(u32),
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Setup,
    Running,
    Waiting,
    Done,
    Interrupted,
    Stopped,
    Exited,
    Failed,
}

impl Phase {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Setup => "setup",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Done => "done",
            Self::Interrupted => "interrupted",
            Self::Stopped => "stopped",
            Self::Exited => "exited",
            Self::Failed => "failed",
        }
    }

    pub fn ended(&self) -> bool {
        matches!(self, Self::Stopped | Self::Exited | Self::Failed)
    }

    pub fn active(name: &str) -> bool {
        [
            Self::Setup,
            Self::Running,
            Self::Waiting,
            Self::Done,
            Self::Interrupted,
        ]
        .iter()
        .any(|phase| phase.name() == name)
    }
}

pub(super) struct Observation<'a> {
    pub phase: Phase,
    pub update: Option<&'a ActivityUpdate>,
}

impl ProcessState {
    pub fn health(
        self,
        stop_requested: bool,
        update: Option<&ActivityUpdate>,
        now_ms: impl FnOnce() -> u64,
        policy: Policy,
    ) -> Option<AgentHealth> {
        match self {
            Self::Live(output) if !stop_requested => {
                Some(AgentHealth::measure(output, update, now_ms, policy))
            }
            _ => None,
        }
    }

    pub fn observe(
        self,
        stop_requested: bool,
        is_sustained: bool,
        update: Option<&ActivityUpdate>,
    ) -> Observation<'_> {
        let update = update.filter(|_| matches!(self, Self::Live(_)) && !stop_requested);
        let phase = match self {
            Self::Failed => Phase::Failed,
            Self::Setup | Self::Exited(_) if stop_requested => Phase::Stopped,
            Self::Setup => Phase::Setup,
            Self::Exited(0) => Phase::Exited,
            Self::Exited(_) => Phase::Failed,
            Self::Live(output) => match update.map(|event| &event.activity) {
                Some(Activity::Working | Activity::ToolProgress { .. }) => Phase::Running,
                Some(Activity::Waiting { .. } | Activity::TurnFailed { .. }) => Phase::Waiting,
                Some(Activity::Done) => Phase::Done,
                Some(Activity::Interrupted) => Phase::Interrupted,
                None if !is_sustained => Phase::Waiting,
                None if output.is_some_and(|o| o.quiet_for >= IDLE_AFTER) => Phase::Waiting,
                None => Phase::Running,
            },
        };
        Observation { phase, update }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flow_local::agent_protocol::Activity;

    #[test]
    fn chờ_dừng_vẫn_giữ_tiến_trình_và_không_nhận_câu_hỏi_muộn() {
        let event = ActivityUpdate {
            activity: Activity::Waiting {
                question: Some("Allow?".into()),
            },
            session: "s".into(),
            agent_session_id: None,
            at_ms: 1,
        };
        for (process, stop, phase) in [
            (ProcessState::Setup, false, Phase::Setup),
            (ProcessState::Setup, true, Phase::Stopped),
            (ProcessState::Live(None), true, Phase::Running),
            (ProcessState::Exited(0), false, Phase::Exited),
            (ProcessState::Exited(1), false, Phase::Failed),
            (ProcessState::Exited(1), true, Phase::Stopped),
            (ProcessState::Failed, false, Phase::Failed),
        ] {
            let observed = process.observe(stop, true, Some(&event));
            assert!(
                process
                    .health(stop, Some(&event), || 1, Policy::default())
                    .is_none()
            );
            assert_eq!(observed.phase, phase);
            assert!(observed.update.is_none());
            assert_ne!(phase.ended(), Phase::active(phase.name()));
        }
    }

    #[test]
    fn agent_rảnh_vẽ_lại_một_lần_thì_vẫn_là_đang_chờ_còn_in_liên_tục_thì_là_đang_chạy() {
        let start = Instant::now();
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        let mut burst = OutputBurst::at_start(start);
        let mut phase = |now: f64, last: f64| {
            let quiet_for = Duration::from_secs_f64(now - last);
            let output = OutputActivity {
                quiet_for,
                closed: false,
            };
            let is_sustained = burst.hear(at(now), quiet_for);
            let live = ProcessState::Live(Some(output));
            live.observe(false, is_sustained, None).phase
        };
        assert_eq!(phase(0.5, 0.1), Phase::Running);
        assert_eq!(phase(5.0, 0.1), Phase::Running);
        assert_eq!(phase(9.0, 0.1), Phase::Waiting);
        for redraw in [60.0, 120.5, 181.0] {
            for later in [0.0, 0.9, 1.9, 7.9, 8.1, 30.0] {
                assert_eq!(phase(redraw + later, redraw), Phase::Waiting, "{later}");
            }
        }
        assert_eq!(phase(300.2, 300.0), Phase::Waiting);
        assert_eq!(phase(301.2, 301.1), Phase::Running);
        assert_eq!(phase(308.0, 301.1), Phase::Running);
        assert_eq!(phase(309.2, 301.1), Phase::Waiting);
    }

    #[test]
    fn hoàn_tất_lượt_không_kết_thúc_phiên_và_hook_thắng_ước_lượng() {
        let mut event = ActivityUpdate {
            activity: Activity::Done,
            session: "s".into(),
            agent_session_id: None,
            at_ms: 1,
        };
        let live = ProcessState::Live(Some(OutputActivity {
            quiet_for: IDLE_AFTER,
            closed: false,
        }));
        assert_eq!(live.observe(false, true, None).phase, Phase::Waiting);
        assert_eq!(live.observe(false, true, Some(&event)).phase, Phase::Done);
        assert!(Phase::active("done"));
        event.activity = Activity::Interrupted;
        assert_eq!(
            live.observe(false, true, Some(&event)).phase,
            Phase::Interrupted
        );
        assert!(Phase::active("interrupted") && !Phase::Interrupted.ended());
        event.activity = Activity::Working;
        assert_eq!(
            live.observe(false, true, Some(&event)).phase,
            Phase::Running
        );
    }

    #[test]
    fn chỉ_nghi_treo_khi_hook_làm_việc_và_pty_đều_im_lâu() {
        use HealthStatus::*;
        let mut event = ActivityUpdate {
            activity: Activity::Working,
            session: "s".into(),
            agent_session_id: None,
            at_ms: 1000,
        };
        let measure = |seconds, update: Option<&ActivityUpdate>, now| {
            AgentHealth::measure(
                Some(OutputActivity {
                    quiet_for: Duration::from_secs(seconds),
                    closed: false,
                }),
                update,
                || now,
                Policy::default(),
            )
        };
        assert_eq!(measure(7, None, 121000).status, Active);
        assert_eq!(measure(8, None, 121000).status, Quiet);
        assert_eq!(measure(300, None, 301000).status, Quiet);
        assert_eq!(measure(120, Some(&event), 120999).status, Working);
        for (quiet_for, expected) in [(LONG_AFTER, StallSuspected), (Duration::ZERO, LongRunning)] {
            let live = ProcessState::Live(Some(OutputActivity {
                quiet_for,
                closed: false,
            }));
            let observed = live.observe(false, true, Some(&event));
            assert_eq!(observed.phase, Phase::Running);
            let health = live
                .health(false, observed.update, || 121000, Policy::default())
                .unwrap();
            assert_eq!(health.status, expected);
            assert_eq!(health.hook_age_seconds, Some(120));
        }
        assert_eq!(measure(120, Some(&event), 999).hook_age_seconds, None);
        event.at_ms = 121000;
        assert_eq!(measure(120, Some(&event), 121000).status, Working);
        event.activity = Activity::Waiting { question: None };
        assert_eq!(measure(300, Some(&event), 421000).status, WaitingForInput);
        for ended in [Activity::Interrupted, Activity::Done] {
            event.activity = ended;
            assert_eq!(measure(300, Some(&event), 421000).status, TurnDone);
        }
        let closed = OutputActivity {
            quiet_for: Duration::ZERO,
            closed: true,
        };
        assert_eq!(
            AgentHealth::measure(Some(closed), Some(&event), || 421000, Policy::default()).status,
            OutputClosed
        );
        assert_eq!(
            AgentHealth::measure(None, None, || unreachable!(), Policy::default()).status,
            Unknown
        );
    }

    #[test]
    fn ngưỡng_học_áp_dụng_cho_cả_hook_và_pty() {
        let event = ActivityUpdate {
            activity: Activity::Working,
            session: "s".into(),
            agent_session_id: None,
            at_ms: 1,
        };
        let policy = Policy {
            stall_after: Duration::from_secs(200),
            sample_count: 5,
        };
        for (quiet, age, expected) in [
            (199, 200, HealthStatus::LongRunning),
            (200, 199, HealthStatus::LongRunning),
            (200, 200, HealthStatus::StallSuspected),
        ] {
            let output = OutputActivity {
                quiet_for: Duration::from_secs(quiet),
                closed: false,
            };
            let health =
                AgentHealth::measure(Some(output), Some(&event), || age * 1000 + 1, policy);
            assert_eq!(health.status, expected);
        }
    }
}
