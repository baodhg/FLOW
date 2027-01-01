use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, SystemTime};

use anyhow::{Result, bail};
use serde::Serialize;

use crate::process;

pub const TARGET: &str = "1.1.1.1";
pub const INTERVAL: Duration = Duration::from_secs(10);
const PING: &str = "/sbin/ping";
const KEPT: usize = 90;
const TIME_LIMIT: Duration = Duration::from_secs(4);
const NO_REPLY: &str = " 0 packets received";

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Check {
    pub age_seconds: f64,
    pub latency_ms: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Connection {
    pub enabled: bool,
    pub target: &'static str,
    pub checks: Vec<Check>,
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub problem: Option<String>,
}

#[derive(Debug, Default)]
pub struct Checks {
    kept: VecDeque<(SystemTime, Option<f64>)>,
    problem: Option<String>,
}

impl Checks {
    pub fn record(&mut self, at: SystemTime, outcome: Result<Option<f64>, String>) {
        match outcome {
            Ok(latency) => {
                if self.kept.len() == KEPT {
                    self.kept.pop_front();
                }
                self.kept.push_back((at, latency));
                self.problem = None;
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn answer(&self, now: SystemTime) -> Connection {
        let replies: Vec<f64> = self
            .kept
            .iter()
            .filter_map(|(_, latency)| *latency)
            .collect();
        let gaps: Vec<f64> = replies
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .collect();
        Connection {
            enabled: true,
            target: TARGET,
            checks: self
                .kept
                .iter()
                .map(|(at, latency_ms)| Check {
                    age_seconds: now.duration_since(*at).unwrap_or_default().as_secs_f64(),
                    latency_ms: *latency_ms,
                })
                .collect(),
            latency_ms: self
                .kept
                .back()
                .filter(|_| self.problem.is_none())
                .and_then(|(_, latency)| *latency),
            jitter_ms: (!gaps.is_empty()).then(|| gaps.iter().sum::<f64>() / gaps.len() as f64),
            problem: self.problem.clone(),
        }
    }
}

pub fn check() -> Result<Option<f64>, String> {
    ping().map_err(|error| format!("{error:#}"))
}

fn ping() -> Result<Option<f64>> {
    let finished = process::run(
        Path::new(PING),
        &["-n", "-q", "-c", "1", "-t", "2", TARGET],
        Path::new("/"),
        TIME_LIMIT,
    )?;
    if finished.success {
        return match parse_latency(&finished.stdout) {
            Some(latency) => Ok(Some(latency)),
            None => bail!("{PING} gave no round-trip time"),
        };
    }
    if finished.stdout.contains(NO_REPLY) {
        return Ok(None);
    }
    bail!("{PING} failed: {}", finished.stderr.trim())
}

fn parse_latency(text: &str) -> Option<f64> {
    let (_, values) = text.split_once("min/avg/max/stddev = ")?;
    values.split('/').nth(1)?.replace(',', ".").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(latencies: &[Option<f64>]) -> Checks {
        let mut checks = Checks::default();
        for (index, latency) in latencies.iter().enumerate() {
            let at = SystemTime::UNIX_EPOCH + INTERVAL * index as u32;
            checks.record(at, Ok(*latency));
        }
        checks
    }

    #[test]
    fn đọc_độ_trễ_từ_đầu_ra_của_ping() {
        let text = "1 packets transmitted, 1 packets received, 0.0% packet loss\nround-trip min/avg/max/stddev = 39.861/39.863/39.865/0.001 ms\n";
        assert_eq!(parse_latency(text), Some(39.863));
        assert_eq!(parse_latency("1 packets transmitted, 0 received"), None);
    }

    #[test]
    fn độ_biến_thiên_là_chênh_lệch_trung_bình_giữa_hai_lần_liền_nhau() {
        let answer =
            recorded(&[Some(40.0), Some(46.0), None, Some(44.0)]).answer(SystemTime::now());
        assert_eq!(
            (answer.latency_ms, answer.jitter_ms),
            (Some(44.0), Some(4.0))
        );
        assert_eq!(
            recorded(&[Some(40.0)]).answer(SystemTime::now()).jitter_ms,
            None
        );
    }

    #[test]
    fn mất_kết_nối_vẫn_là_một_lần_đo_còn_lỗi_lệnh_thì_nêu_nguyên_nhân() {
        let mut checks = recorded(&[Some(40.0), None]);
        assert_eq!(checks.answer(SystemTime::now()).latency_ms, None);
        checks.record(SystemTime::now(), Err("no ping".into()));
        let answer = checks.answer(SystemTime::now());
        assert_eq!(
            (answer.checks.len(), answer.problem.as_deref()),
            (2, Some("no ping"))
        );
        let mut broken = recorded(&[Some(40.0)]);
        broken.record(SystemTime::now(), Err("no ping".into()));
        assert_eq!(broken.answer(SystemTime::now()).latency_ms, None);
    }

    #[test]
    fn chỉ_giữ_chín_mươi_lần_gần_nhất_và_xoá_sạch_khi_tắt() {
        let mut checks = recorded(&vec![Some(1.0); KEPT + 5]);
        assert_eq!(checks.answer(SystemTime::now()).checks.len(), KEPT);
        checks.clear();
        assert!(checks.answer(SystemTime::now()).checks.is_empty());
    }
}
