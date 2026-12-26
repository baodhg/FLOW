use std::time::Duration;

use flow_local::agent_protocol::ActivityUpdate;

pub(super) const IDLE_AFTER: Duration = Duration::from_secs(8);

#[derive(Clone, Copy)]
pub(super) enum ProcessState {
    Setup,
    Live(Duration),
    Exited(u32),
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Setup,
    Running,
    Waiting,
    Done,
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
            Self::Stopped => "stopped",
            Self::Exited => "exited",
            Self::Failed => "failed",
        }
    }

    pub fn ended(&self) -> bool {
        matches!(self, Self::Stopped | Self::Exited | Self::Failed)
    }

    pub fn active(name: &str) -> bool {
        [Self::Setup, Self::Running, Self::Waiting, Self::Done]
            .iter()
            .any(|phase| phase.name() == name)
    }
}

pub(super) struct Observation<'a> {
    pub phase: Phase,
    pub update: Option<&'a ActivityUpdate>,
}

impl ProcessState {
    pub fn observe(self, stop_requested: bool, update: Option<&ActivityUpdate>) -> Observation<'_> {
        use flow_local::agent_protocol::Activity;
        let update = update.filter(|_| matches!(self, Self::Live(_)) && !stop_requested);
        let phase = match self {
            Self::Failed => Phase::Failed,
            Self::Setup | Self::Exited(_) if stop_requested => Phase::Stopped,
            Self::Setup => Phase::Setup,
            Self::Exited(0) => Phase::Exited,
            Self::Exited(_) => Phase::Failed,
            Self::Live(quiet) => match update.map(|event| &event.activity) {
                Some(Activity::Working) => Phase::Running,
                Some(Activity::Waiting { .. }) => Phase::Waiting,
                Some(Activity::Done) => Phase::Done,
                None if quiet >= IDLE_AFTER => Phase::Waiting,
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
            (ProcessState::Live(Duration::ZERO), true, Phase::Running),
            (ProcessState::Exited(0), false, Phase::Exited),
            (ProcessState::Exited(1), false, Phase::Failed),
            (ProcessState::Exited(1), true, Phase::Stopped),
            (ProcessState::Failed, false, Phase::Failed),
        ] {
            let observed = process.observe(stop, Some(&event));
            assert_eq!(observed.phase, phase);
            assert!(observed.update.is_none());
            assert_ne!(phase.ended(), Phase::active(phase.name()));
        }
    }

    #[test]
    fn hoàn_tất_lượt_không_kết_thúc_phiên_và_hook_thắng_ước_lượng() {
        let mut event = ActivityUpdate {
            activity: Activity::Done,
            session: "s".into(),
            agent_session_id: None,
            at_ms: 1,
        };
        let live = ProcessState::Live(IDLE_AFTER);
        assert_eq!(live.observe(false, None).phase, Phase::Waiting);
        assert_eq!(live.observe(false, Some(&event)).phase, Phase::Done);
        assert!(Phase::active("done"));
        event.activity = Activity::Working;
        assert_eq!(live.observe(false, Some(&event)).phase, Phase::Running);
    }
}
