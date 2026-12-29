use crate::agents::circuit::retry_delays;
use flow_local::error::Error;
use flow_local::output::{ErrorBody, Meta, Request};
use serde::Serialize;

use super::{HealthStatus, Phase};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryAction {
    RetryLaunch,
    ReviewLaunch,
    InspectSession,
    ReviewFailure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct RecoveryAdvice {
    pub action: RecoveryAction,
    pub retry_delays_seconds: &'static [u64],
    pub requires_confirmation: bool,
}

impl RecoveryAdvice {
    fn new(action: RecoveryAction) -> Self {
        Self {
            action,
            retry_delays_seconds: &[],
            requires_confirmation: true,
        }
    }

    pub(super) fn for_session(phase: &Phase, health: Option<HealthStatus>) -> Option<Self> {
        match (phase, health) {
            (Phase::Failed, _) => Some(Self::new(RecoveryAction::ReviewFailure)),
            (
                Phase::Running | Phase::Waiting | Phase::Done | Phase::Interrupted,
                Some(HealthStatus::StallSuspected | HealthStatus::OutputClosed),
            ) => Some(Self::new(RecoveryAction::InspectSession)),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AgentLaunchFailure {
    pub error: ErrorBody,
    pub meta: Meta,
    pub recovery: RecoveryAdvice,
}

impl AgentLaunchFailure {
    pub(crate) fn new(request: &Request, error: Error) -> Self {
        let retry_delays_seconds = retry_delays(&error);
        let action = if retry_delays_seconds.is_empty() {
            RecoveryAction::ReviewLaunch
        } else {
            RecoveryAction::RetryLaunch
        };
        Self {
            error: (&error).into(),
            meta: request.meta(None, None),
            recovery: RecoveryAdvice {
                retry_delays_seconds,
                ..RecoveryAdvice::new(action)
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flow_local::error::ErrorCode;

    #[test]
    fn chỉ_lỗi_model_tạm_thời_khi_mở_mới_được_gợi_ý_thử_lại() {
        for command in ["create_agent_session", "resume_past_session"] {
            let request = Request::start(command);
            for code in [
                ErrorCode::ModelLoading,
                ErrorCode::ModelUnreachable,
                ErrorCode::ModelFailed,
                ErrorCode::ModelContextTooSmall,
                ErrorCode::PartlyDone,
                ErrorCode::OutcomeUnknown,
                ErrorCode::Internal,
                ErrorCode::WorkspaceUnreadable,
                ErrorCode::InvalidArgument,
            ] {
                let error =
                    Error::new(code, "model loading").caused_by(std::io::Error::other("fixture"));
                let failure = AgentLaunchFailure::new(&request, error);
                assert_eq!(failure.meta.command, command);
                assert_eq!(failure.error.code, code);
                assert_eq!(failure.error.causes, ["fixture"]);
                assert!(failure.recovery.requires_confirmation);
                if matches!(code, ErrorCode::ModelLoading | ErrorCode::ModelUnreachable) {
                    assert_eq!(failure.recovery.action, RecoveryAction::RetryLaunch);
                    assert_eq!(failure.recovery.retry_delays_seconds, [5, 15, 45]);
                } else {
                    assert_eq!(failure.recovery.action, RecoveryAction::ReviewLaunch);
                    assert!(failure.recovery.retry_delays_seconds.is_empty());
                }
            }
        }
    }

    #[test]
    fn phiên_đã_mở_không_được_đề_nghị_chạy_lại() {
        use HealthStatus::*;
        for (phase, health) in [
            (Phase::Setup, None),
            (Phase::Running, Some(Working)),
            (Phase::Running, Some(LongRunning)),
            (Phase::Running, Some(Active)),
            (Phase::Waiting, Some(WaitingForInput)),
            (Phase::Waiting, Some(Quiet)),
            (Phase::Done, Some(TurnDone)),
            (Phase::Interrupted, Some(TurnDone)),
            (Phase::Stopped, None),
            (Phase::Exited, None),
        ] {
            assert!(RecoveryAdvice::for_session(&phase, health).is_none());
        }
        for (phase, health, action) in [
            (
                Phase::Running,
                Some(StallSuspected),
                RecoveryAction::InspectSession,
            ),
            (
                Phase::Waiting,
                Some(OutputClosed),
                RecoveryAction::InspectSession,
            ),
            (
                Phase::Done,
                Some(OutputClosed),
                RecoveryAction::InspectSession,
            ),
            (Phase::Failed, None, RecoveryAction::ReviewFailure),
        ] {
            let advice = RecoveryAdvice::for_session(&phase, health).unwrap();
            assert_eq!(advice.action, action);
            assert!(advice.requires_confirmation && advice.retry_delays_seconds.is_empty());
        }
    }
}
