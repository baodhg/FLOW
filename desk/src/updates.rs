use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use flow_local::error::{Error, ErrorCode, Result, require};
use serde::Serialize;

use crate::inbox::{Inbox, now};
use crate::probe::{self, ProbeLimits, Probed};
use crate::settings::SettingsFile;

const LATEST: &str = "https://github.com/baodhg/FLOW/releases/latest";
const NO_RELEASE: &str = "https://github.com/baodhg/FLOW/releases";
const TAG: &str = "https://github.com/baodhg/FLOW/releases/tag/v";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Serialize)]
pub struct UpdateStatus {
    pub enabled: bool,
    pub current: &'static str,
    pub checked_at_ms: Option<u64>,
    pub latest: Option<String>,
    pub available: bool,
    pub reason: Option<String>,
}

impl UpdateStatus {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            current: CURRENT,
            checked_at_ms: None,
            latest: None,
            available: false,
            reason: None,
        }
    }
}

#[derive(Default)]
struct State {
    running: Option<Arc<AtomicBool>>,
    available: Option<String>,
}

pub struct Updates {
    curl: PathBuf,
    open: PathBuf,
    limits: ProbeLimits,
    state: Mutex<State>,
}

impl Default for Updates {
    fn default() -> Self {
        Self::with_programs(
            "/usr/bin/curl".into(),
            "/usr/bin/open".into(),
            Duration::from_secs(10),
        )
    }
}

impl Updates {
    pub fn with_programs(curl: PathBuf, open: PathBuf, time: Duration) -> Self {
        Self {
            curl,
            open,
            limits: ProbeLimits {
                time,
                bytes: 64 * 1024,
                grace: Duration::from_millis(100),
            },
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_enabled(
        &self,
        settings: &SettingsFile,
        inbox: &Inbox,
        enabled: bool,
    ) -> Result<UpdateStatus> {
        let mut state = self.state();
        settings.set_update_checks(enabled)?;
        if !enabled {
            state.clear(inbox);
        }
        Ok(UpdateStatus::new(enabled))
    }

    pub fn stop(&self, inbox: &Inbox) {
        self.state().clear(inbox);
    }

    pub fn check(&self, settings: &SettingsFile, inbox: &Inbox) -> Result<UpdateStatus> {
        let mut state = self.state();
        if !settings
            .update_checks()
            .inspect_err(|_| state.clear(inbox))?
        {
            state.clear(inbox);
            return Ok(UpdateStatus::new(false));
        }
        require(state.running.is_none(), ErrorCode::InvalidArgument, || {
            "an update check is already running".into()
        })?;
        let cancelled = Arc::new(AtomicBool::new(false));
        state.running = Some(cancelled.clone());
        let mut command = Command::new(&self.curl);
        command.env_clear().current_dir("/tmp").args([
            "--disable",
            "--silent",
            "--show-error",
            "--head",
            "--proto",
            "=https",
            "--noproxy",
            "*",
            "--max-redirs",
            "0",
            "--max-time",
            &self.limits.time.as_secs().to_string(),
            "--user-agent",
            "FLOW-Desk",
            "--header",
            "Accept:",
            LATEST,
        ]);
        let probe = probe::run(&mut command, self.limits, |exchange| {
            drop(state);
            exchange.read_to_end(|| cancelled.load(Ordering::Relaxed))
        });
        let mut state = self.state();
        if cancelled.load(Ordering::Relaxed) {
            return Ok(UpdateStatus::new(false));
        }
        state.running = None;
        let mut status = UpdateStatus::new(true);
        status.checked_at_ms = Some(now());
        match output(probe).and_then(|bytes| release(&bytes)) {
            Ok(Some((version, available))) => {
                status.latest = Some(version);
                status.available = available;
            }
            Ok(None) => {}
            Err(reason) => status.reason = Some(reason),
        }
        state.available = status.latest.clone().filter(|_| status.available);
        inbox.show_release(state.available.as_deref());
        Ok(status)
    }

    pub fn open_release(&self) -> Result<()> {
        let version = self.state().available.clone().ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                "no verified update is available",
            )
        })?;
        let mut command = Command::new(&self.open);
        command.current_dir("/tmp").arg(format!("{TAG}{version}"));
        let probe = probe::run(&mut command, self.limits, |exchange| {
            exchange.read_to_end(|| false)
        });
        output(probe).map(|_| ()).map_err(|reason| {
            Error::new(
                ErrorCode::Internal,
                format!("cannot open the release: {reason}"),
            )
        })
    }
}

impl State {
    fn clear(&mut self, inbox: &Inbox) {
        if let Some(cancelled) = self.running.take() {
            cancelled.store(true, Ordering::Relaxed);
        }
        self.available = None;
        inbox.show_release(None);
    }
}

fn output(probe: Probed<Vec<u8>>) -> std::result::Result<Vec<u8>, String> {
    let bytes = probe.result.map_err(|error| error.to_string())?;
    let status = probe
        .status
        .ok_or("process did not exit after closing stdout")?;
    if !status.success() {
        let reason = probe.diagnostics.trim();
        return Err(if reason.is_empty() {
            status.to_string()
        } else {
            format!("{status}: {reason}")
        });
    }
    Ok(bytes)
}

fn release(bytes: &[u8]) -> std::result::Result<Option<(String, bool)>, String> {
    let raw = std::str::from_utf8(bytes).map_err(|_| "invalid HTTP response encoding")?;
    let mut lines = raw.lines();
    let mut first = lines.next().unwrap_or_default().split_ascii_whitespace();
    if !matches!(first.next(), Some("HTTP/1.1" | "HTTP/2" | "HTTP/3")) {
        return Err("invalid HTTP status line".into());
    }
    match first.next() {
        Some("404") => return Ok(None),
        Some("301" | "302" | "303" | "307" | "308") => {}
        Some(code) => return Err(format!("unexpected HTTP status {code}")),
        None => return Err("missing HTTP status".into()),
    }
    let mut location = None;
    for line in lines {
        if line.is_empty() {
            if location == Some(NO_RELEASE) {
                return Ok(None);
            }
            let version = location
                .and_then(|url: &str| url.strip_prefix(TAG))
                .ok_or("missing or unexpected release Location")?;
            let available = is_newer(CURRENT, version)?;
            return Ok(Some((version.to_owned(), available)));
        }
        let (name, value) = line.split_once(':').ok_or("malformed HTTP header")?;
        if name.eq_ignore_ascii_case("location")
            && location.replace(value.trim_matches([' ', '\t'])).is_some()
        {
            return Err("multiple Location headers".into());
        }
    }
    Err("incomplete HTTP headers".into())
}

fn version(text: &str) -> Option<([u64; 3], bool)> {
    fn number(part: &str) -> Option<u64> {
        if (part.starts_with('0') && part.len() > 1) || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    }
    let (base, stable) = match text.split_once("-rc.") {
        Some((base, rc)) => {
            number(rc)?;
            (base, false)
        }
        None => (text, true),
    };
    let mut parts = base.split('.');
    let values = [
        number(parts.next()?)?,
        number(parts.next()?)?,
        number(parts.next()?)?,
    ];
    parts.next().is_none().then_some((values, stable))
}

pub fn is_newer(current: &str, latest: &str) -> std::result::Result<bool, &'static str> {
    let installed = version(current).ok_or("invalid installed version")?;
    let candidate = version(latest).ok_or("invalid release version")?;
    Ok(candidate.1 && candidate > installed)
}
