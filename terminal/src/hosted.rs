use crate::client::Slot;
use crate::session::Tail;
use crate::wire::{Activity, Ending, Request};
use crate::{OutputActivity, OutputCopy, TerminalError, TerminalExitStatus};
use serde::de::DeserializeOwned;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

pub(crate) struct HostedTerminal {
    id: u64,
    slot: Slot,
    heading: String,
    closed: OnceLock<Closed>,
}

struct Closed {
    at: Instant,
    status: Option<TerminalExitStatus>,
    copy: Tail,
    replay: Mutex<Replay>,
}

#[derive(Default)]
struct Replay {
    parts: VecDeque<Vec<u8>>,
    discarded: u64,
}

impl Closed {
    fn replay(&self) -> MutexGuard<'_, Replay> {
        self.replay.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn rewind(&self, heading: &str) -> bool {
        let lines = self.copy.whole_lines();
        let mut replay = self.replay();
        replay.discarded = lines.discarded;
        replay.parts = [heading.as_bytes().to_vec(), lines.bytes.into()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect();
        replay.discarded > 0
    }
}

impl HostedTerminal {
    pub(crate) fn new(id: u64, slot: Slot, heading: String) -> Self {
        Self {
            id,
            slot,
            heading,
            closed: OnceLock::new(),
        }
    }

    pub(crate) fn refuses_replaced_desk(&self) -> bool {
        self.slot.client.refuses_replaced_desk()
    }

    pub(crate) fn ask<T: DeserializeOwned>(&self, request: &Request) -> Result<T, TerminalError> {
        self.slot.client.ask(request)
    }

    pub(crate) fn exchange<T: DeserializeOwned>(
        &self,
        request: &Request,
        payload: &[u8],
    ) -> Result<(T, Vec<u8>), TerminalError> {
        self.slot.client.exchange(request, payload)
    }

    pub(crate) fn stop(&self) -> Result<(), TerminalError> {
        if self.closed.get().is_some() || self.slot.client.is_gone() {
            return Ok(());
        }
        self.ask::<()>(&Request::Stop { id: self.id })?;
        self.slot.free();
        Ok(())
    }

    pub(crate) fn close(&self) -> Result<(), TerminalError> {
        if self.closed.get().is_some() || self.slot.client.is_gone() {
            return Ok(());
        }
        self.stop()?;
        let (ending, bytes) = self.exchange::<Ending>(&Request::Ending { id: self.id }, &[])?;
        self.closed.get_or_init(|| Closed {
            at: Instant::now(),
            status: ending.status,
            copy: Tail {
                bytes: bytes.into(),
                discarded: ending.left_out_of_copy,
            },
            replay: Mutex::default(),
        });
        self.ask(&Request::Close { id: self.id })
    }

    fn unless_closed<T>(
        &self,
        ask: impl FnOnce() -> Result<T, TerminalError>,
        when_closed: impl Fn(&Closed) -> T,
    ) -> Result<T, TerminalError> {
        if let Some(closed) = self.closed.get() {
            return Ok(when_closed(closed));
        }
        ask().or_else(|error| self.closed.get().map(when_closed).ok_or(error))
    }

    pub(crate) fn next_output(&self, wait: Duration) -> Result<Option<Vec<u8>>, TerminalError> {
        let request = Request::NextOutput {
            id: self.id,
            wait_ms: wait.as_millis() as u64,
        };
        self.unless_closed(
            || {
                let (is_open, bytes) = self.exchange::<bool>(&request, &[])?;
                Ok(is_open.then_some(bytes))
            },
            |closed| closed.replay().parts.pop_front(),
        )
    }

    pub(crate) fn rewind(&self) -> Result<bool, TerminalError> {
        self.unless_closed(
            || self.ask(&Request::Rewind { id: self.id }),
            |closed| closed.rewind(&self.heading),
        )
    }

    pub(crate) fn ask_to_redraw(&self) -> Result<(), TerminalError> {
        self.unless_closed(|| self.ask(&Request::AskToRedraw { id: self.id }), |_| ())
    }

    pub(crate) fn try_exit_status(&self) -> Result<Option<TerminalExitStatus>, TerminalError> {
        self.unless_closed(
            || self.ask(&Request::ExitStatus { id: self.id }),
            |closed| closed.status.clone(),
        )
    }

    pub(crate) fn acknowledge_end(&self) -> Result<(), TerminalError> {
        self.unless_closed(
            || self.ask(&Request::AcknowledgeEnd { id: self.id }),
            |_| (),
        )
    }

    pub(crate) fn output_copy(&self) -> Result<OutputCopy, TerminalError> {
        self.unless_closed(
            || {
                self.exchange(&Request::OutputCopy { id: self.id }, &[])
                    .map(|(discarded, bytes)| OutputCopy { bytes, discarded })
            },
            |closed| OutputCopy {
                bytes: closed.copy.bytes.iter().copied().collect(),
                discarded: closed.copy.discarded,
            },
        )
    }

    pub(crate) fn discarded_bytes(&self) -> Result<u64, TerminalError> {
        self.unless_closed(
            || self.ask(&Request::DiscardedBytes { id: self.id }),
            |closed| closed.replay().discarded,
        )
    }

    pub(crate) fn output_activity(&self) -> Option<OutputActivity> {
        self.unless_closed(
            || {
                let activity =
                    self.ask::<Option<Activity>>(&Request::OutputActivity { id: self.id })?;
                Ok(activity.map(|activity| OutputActivity {
                    quiet_for: Duration::from_millis(activity.quiet_ms),
                    closed: activity.closed,
                }))
            },
            |closed| {
                Some(OutputActivity {
                    quiet_for: closed.at.elapsed(),
                    closed: true,
                })
            },
        )
        .ok()
        .flatten()
    }
}
