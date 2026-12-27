use std::error::Error as StdError;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use flow_local::error::{Error, ErrorCode, Result};
use flow_local::runtime::{LlamaServer, LoopbackEndpoint};

const DELAYS: &[u64] = &[5, 15, 45];
const OPEN_SECONDS: u64 = 300;
const MAX_ENDPOINTS: usize = 64;

#[derive(Debug)]
struct Failure {
    error: Error,
    remaining: &'static [u64],
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(f)
    }
}

impl StdError for Failure {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.error.source()
    }
}

pub(super) fn retry_delays(error: &Error) -> &'static [u64] {
    if !matches!(
        error.code,
        ErrorCode::ModelLoading | ErrorCode::ModelUnreachable
    ) {
        return &[];
    }
    error
        .source()
        .and_then(|cause| cause.downcast_ref::<Arc<Failure>>())
        .map_or(DELAYS, |failure| failure.remaining)
}

type Flight = Arc<OnceLock<std::result::Result<Vec<String>, Arc<Failure>>>>;

struct Endpoint {
    address: LoopbackEndpoint,
    attempts: usize,
    resume: Instant,
    flight: Option<Flight>,
}

#[derive(Clone, Default)]
pub(super) struct ModelCircuit(Arc<Mutex<Vec<Endpoint>>>);

impl ModelCircuit {
    pub(super) fn models(&self, address: LoopbackEndpoint) -> Result<Vec<String>> {
        self.discover(address, Instant::now, || LlamaServer::new(address).models())
    }

    fn discover(
        &self,
        address: LoopbackEndpoint,
        now: impl Fn() -> Instant,
        load: impl FnOnce() -> Result<Vec<String>>,
    ) -> Result<Vec<String>> {
        let flight = self.begin(address, &now)?;
        let outcome = flight.get_or_init(|| {
            let result = load();
            self.finish(address, now(), result)
        });
        outcome.clone().map_err(|failure| {
            let message =
                if failure.remaining.is_empty() && !retry_delays(&failure.error).is_empty() {
                    format!(
                        "model discovery retries exhausted at {address}; paused for {OPEN_SECONDS}s"
                    )
                } else {
                    format!("model discovery failed at {address}")
                };
            Error::new(failure.error.code, message).caused_by(failure)
        })
    }

    fn begin(&self, address: LoopbackEndpoint, now: impl FnOnce() -> Instant) -> Result<Flight> {
        let mut states = self.0.lock().unwrap_or_else(PoisonError::into_inner);

        let start = now();
        if let Some(state) = states.iter_mut().find(|s| s.address == address) {
            if let Some(flight) = &state.flight {
                return Ok(flight.clone());
            }
            if start < state.resume {
                let seconds = (state.resume - start).as_secs_f64().ceil();
                return Err(Error::new(
                    ErrorCode::ModelFailed,
                    format!(
                        "model discovery paused at {address} after temporary failures; try again in {seconds}s"
                    ),
                ));
            }
            Ok(state.flight.get_or_insert_with(Flight::default).clone())
        } else {
            if states.len() >= MAX_ENDPOINTS {
                let Some(index) = states
                    .iter()
                    .position(|s| s.flight.is_none() && s.resume <= start)
                else {
                    return Err(Error::new(
                        ErrorCode::ModelFailed,
                        "model discovery endpoint limit reached",
                    ));
                };
                states.swap_remove(index);
            }
            let flight = Flight::default();
            states.push(Endpoint {
                address,
                attempts: 0,
                resume: start,
                flight: Some(flight.clone()),
            });
            Ok(flight)
        }
    }

    fn finish(
        &self,
        address: LoopbackEndpoint,
        end: Instant,
        result: Result<Vec<String>>,
    ) -> std::result::Result<Vec<String>, Arc<Failure>> {
        let mut states = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut remaining = &DELAYS[..0];
        if let Err(error) = &result
            && !retry_delays(error).is_empty()
        {
            if let Some(state) = states.iter_mut().find(|s| s.address == address) {
                remaining = &DELAYS[state.attempts..];
                state.attempts = (state.attempts + 1).min(DELAYS.len());
                state.resume =
                    end + Duration::from_secs(remaining.first().copied().unwrap_or(OPEN_SECONDS));
                state.flight = None;
            }
        } else {
            states.retain(|s| s.address != address);
        }
        result.map_err(|error| Arc::new(Failure { error, remaining }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::AgentLaunchFailure;
    use flow_local::output::Request;

    fn loading() -> Result<Vec<String>> {
        Err(Error::new(ErrorCode::ModelLoading, "loading")
            .caused_by(std::io::Error::other("fixture")))
    }

    #[test]
    fn lượt_đến_trước_nhưng_lấy_khóa_sau_vẫn_dùng_chung_kết_quả() {
        let circuit = ModelCircuit::default();
        let address = "127.0.0.1:8080".parse().unwrap();
        let now = Instant::now();
        let first = circuit
            .begin(address, || now + Duration::from_millis(1))
            .unwrap();
        let late = circuit.begin(address, || now).unwrap();
        assert!(Arc::ptr_eq(&first, &late));
    }

    #[test]
    fn hết_ba_lượt_thì_chờ_năm_phút_và_thành_công_đặt_lại_lịch() {
        let circuit = ModelCircuit::default();
        let address = "127.0.0.1:8080".parse().unwrap();
        let mut now = Instant::now();
        for (index, delay) in [5, 15, 45, 300, 300].into_iter().enumerate() {
            let error = circuit.discover(address, || now, loading).unwrap_err();
            let failure = AgentLaunchFailure::new(&Request::start("create_agent_session"), error);
            assert_eq!(failure.error.code, ErrorCode::ModelLoading);
            assert_eq!(failure.error.causes, ["loading", "fixture"]);
            assert_eq!(
                failure.recovery.retry_delays_seconds,
                &DELAYS[index.min(3)..]
            );
            now += Duration::from_secs(delay);
            let early = circuit
                .discover(
                    address,
                    || now - Duration::from_millis(1),
                    || unreachable!(),
                )
                .unwrap_err();
            assert!(early.to_string().contains("in 1s"));
            assert!(retry_delays(&early).is_empty());
        }
        circuit
            .discover(address, || now, || Ok(vec!["model".into()]))
            .unwrap();
        assert_eq!(
            retry_delays(&circuit.discover(address, || now, loading).unwrap_err()),
            DELAYS
        );
    }

    #[test]
    fn cùng_địa_chỉ_gộp_lượt_thử_còn_máy_khác_vẫn_đọc_được() {
        let circuit = ModelCircuit::default();
        let address = "127.0.0.1:8080".parse().unwrap();
        let other = "127.0.0.1:8081".parse().unwrap();
        let now = Instant::now();
        circuit.discover(address, || now, loading).unwrap_err();
        let next = now + Duration::from_secs(5);
        let first = circuit.begin(address, || next).unwrap();
        let second = circuit.clone().begin(address, || next).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        circuit
            .discover(
                other,
                || next,
                || Err(Error::new(ErrorCode::ModelFailed, "bad response")),
            )
            .unwrap_err();
        circuit
            .discover(other, || next, || Ok(vec!["other".into()]))
            .unwrap();
        let error = circuit.discover(address, || next, loading).unwrap_err();
        assert_eq!(retry_delays(&error), [15, 45]);
        assert!(second.get().unwrap().is_err());
    }
}
