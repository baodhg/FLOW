use std::error::Error as StdError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flow_local::app_usage::{AppList, AppReader, Metric};
use flow_local::connection::{self, Checks, Connection};
use flow_local::device::{self, Device};
use flow_local::error::{Error, ErrorCode};
use flow_local::monitor::{
    CoreGroup, Counter, Cpu, DiskRates, Facts, Gpu, History, MemoryUse, Pressure, Rates, Sample,
    Sampler, Span, average, core_groups, pressure, pressure_percent,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::answer::{Answer, answer};
use crate::menu_bar::{self, MenuBar, OnClick};
use crate::settings::SettingsFile;

const INTERVAL: Duration = Duration::from_secs(2);
const OPEN_INTERVAL: Duration = Duration::from_secs(1);
const TICKS_PER_PRESSURE: usize = 5;
const TICKS_PER_FACTS: usize = 5;
const TICKS_PER_UNWATCHED_COUNTER: usize = 5;
const WATCHED_FOR: Duration = Duration::from_secs(3 * INTERVAL.as_secs());

#[derive(Default)]
pub struct Monitor {
    latest: Mutex<Latest>,
    reader: Mutex<AppReader>,
    read_at: Mutex<Option<Instant>>,
    running: AtomicBool,
    connection: Mutex<Checks>,
}

#[derive(Default)]
struct Latest {
    history: History,
    current: Option<Sample>,
    is_open: bool,
    pressure: Option<Pressure>,
    pressure_percent: Option<u8>,
    core_groups: Vec<CoreGroup>,
    facts: Facts,
}

#[derive(Debug, Serialize)]
pub struct Resources {
    pub interval_seconds: u64,
    pub refresh_seconds: u64,
    pub span_seconds: u64,
    pub step_seconds: u64,
    pub newest_at: Option<u64>,
    pub facts: Facts,
    pub samples: Vec<TimedSample>,
    pub current: Option<TimedSample>,
    pub pressure: Option<Pressure>,
    pub pressure_percent: Option<u8>,
    pub core_groups: Vec<CoreGroup>,
}

#[derive(Debug, Serialize)]
pub struct TimedSample {
    pub age_seconds: f64,
    pub cpu: Option<Cpu>,
    pub memory: Option<MemoryUse>,
    pub network: Option<Rates>,
    pub gpu: Option<Gpu>,
    pub disk: Option<DiskRates>,
}

impl TimedSample {
    fn new(sample: Sample, now: SystemTime) -> Self {
        Self {
            age_seconds: now
                .duration_since(sample.at)
                .unwrap_or_default()
                .as_secs_f64(),
            cpu: sample.cpu,
            memory: sample.memory,
            network: sample.network,
            gpu: sample.gpu,
            disk: sample.disk,
        }
    }
}

impl Monitor {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn forget_transfers(&self) {
        *held(&self.reader) = AppReader::default();
    }
}

#[tauri::command]
pub fn resources(span: Option<Span>, monitor: State<'_, Monitor>) -> Resources {
    let span = span.unwrap_or_default();
    let now = SystemTime::now();
    *held(&monitor.read_at) = Some(Instant::now());
    let latest = held(&monitor.latest);
    let samples = latest.history.samples(span);
    Resources {
        newest_at: samples
            .last()
            .and_then(|sample| sample.at.duration_since(UNIX_EPOCH).ok())
            .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok()),
        interval_seconds: INTERVAL.as_secs(),
        refresh_seconds: interval(latest.is_open).as_secs(),
        span_seconds: span.length().as_secs(),
        step_seconds: span.step().as_secs(),
        facts: latest.facts.clone(),
        samples: samples
            .into_iter()
            .map(|sample| TimedSample::new(sample, now))
            .collect(),
        current: latest
            .current
            .clone()
            .map(|sample| TimedSample::new(sample, now)),
        pressure: latest.pressure,
        pressure_percent: latest.pressure_percent,
        core_groups: latest.core_groups.clone(),
    }
}

#[tauri::command(async)]
pub fn resource_apps(metric: Metric, monitor: State<'_, Monitor>) -> Answer<AppList> {
    answer("resource_apps", |_| {
        held(&monitor.reader).read(metric).map_err(|error| {
            Error::new(
                ErrorCode::Internal,
                format!("cannot list applications: {error:#}"),
            )
        })
    })
}

#[tauri::command(async)]
pub fn resource_device(metric: Metric) -> Answer<Device> {
    answer("resource_device", |_| {
        device::read(metric).map_err(|error| {
            Error::new(
                ErrorCode::Internal,
                format!("cannot read the device: {error:#}"),
            )
        })
    })
}

#[tauri::command(async)]
pub fn read_connection(
    monitor: State<'_, Monitor>,
    settings: State<'_, SettingsFile>,
) -> Answer<Connection> {
    answer("read_connection", |_| connection_now(&monitor, &settings))
}

#[tauri::command(async)]
pub fn set_connection_checks(
    enabled: bool,
    monitor: State<'_, Monitor>,
    settings: State<'_, SettingsFile>,
) -> Answer<Connection> {
    answer("set_connection_checks", |_| {
        let mut checks = held(&monitor.connection);
        settings.set_connection_checks(enabled)?;
        checks.clear();
        drop(checks);
        connection_now(&monitor, &settings)
    })
}

fn connection_now(monitor: &Monitor, settings: &SettingsFile) -> Result<Connection, Error> {
    Ok(if settings.connection_checks()? {
        held(&monitor.connection).answer(SystemTime::now())
    } else {
        Connection {
            target: connection::TARGET,
            ..Connection::default()
        }
    })
}

fn check_connection(
    monitor: &Monitor,
    settings: &SettingsFile,
    check: impl FnOnce() -> Result<Option<f64>, String>,
) {
    if !settings.connection_checks().unwrap_or(false) {
        held(&monitor.connection).clear();
        return;
    }
    let outcome = check();
    let mut checks = held(&monitor.connection);
    if settings.connection_checks().unwrap_or(false) {
        checks.record(SystemTime::now(), outcome);
    }
}

fn watch_connection<R: Runtime>(app: &AppHandle<R>) -> std::io::Result<()> {
    let app = app.clone();
    std::thread::Builder::new()
        .name("connection-checks".into())
        .spawn(move || {
            loop {
                check_connection(
                    &app.state::<Monitor>(),
                    &app.state::<SettingsFile>(),
                    connection::check,
                );
                std::thread::sleep(connection::INTERVAL);
            }
        })
        .map(|_| ())
}

pub fn start<R: Runtime>(
    app: &AppHandle<R>,
    is_panel_open: fn(&AppHandle<R>) -> bool,
    on_click: Option<OnClick<R>>,
) -> Result<mpsc::Sender<()>, Box<dyn StdError>> {
    let mut sampler = Sampler::new()?;
    let mut bar = on_click
        .map(|on_click| MenuBar::build(app, on_click))
        .transpose()?;
    watch_connection(app)?;
    let (stop, waits) = mpsc::channel();
    let app = app.clone();
    std::thread::Builder::new()
        .name("resource-monitor".into())
        .spawn(move || {
            let monitor = app.state::<Monitor>();
            let agents = app.state::<crate::agent_runtime::AgentRuntime>();
            held(&monitor.latest).core_groups = core_groups();
            let mut resources = crate::agents::ResourceSampler::default();
            let mut models = crate::agents::ModelSync::default();
            let mut tick = 0;
            let mut is_open = false;
            let mut pending = Vec::new();
            while next_sample(&waits, interval(is_open)) {
                let is_watched = is_watched(*held(&monitor.read_at), Instant::now());
                let sample = sampler.read(counter_at(tick, is_watched));
                let facts = (tick % TICKS_PER_FACTS == 0).then(|| sampler.facts());
                is_open = is_panel_open(&app);
                let level = (is_open || tick % TICKS_PER_PRESSURE == 0)
                    .then(|| (pressure(), pressure_percent()));
                tick += 1;
                pending.push(sample.clone());
                let kept = is_step_over(pending.len(), is_open)
                    .then(|| average(&std::mem::take(&mut pending)))
                    .flatten();
                let faces = {
                    let mut latest = held(&monitor.latest);
                    latest.is_open = is_open;
                    if let Some((level, percent)) = level {
                        latest.pressure = level;
                        latest.pressure_percent = percent;
                    }
                    if let Some(facts) = facts {
                        latest.facts = facts;
                    }
                    let faces = menu_bar::read(&sample, latest.facts.volume, latest.pressure);
                    latest.current = Some(sample);
                    if let Some(kept) = &kept {
                        latest.history.push(kept.clone());
                    }
                    faces
                };
                if let Some(kept) = &kept {
                    let cpu = kept.cpu.as_ref().map(|cpu| cpu.user + cpu.system);
                    agents
                        .supervisor
                        .observe_load(cpu, level.and_then(|(level, _)| level));
                    resources.update(&agents.supervisor);
                    models.update(&agents.supervisor, &resources);
                }
                if let Some(bar) = &mut bar
                    && let Err(error) = bar.show(faces)
                {
                    eprintln!("Resource menu update failed: {error}");
                    break;
                }
            }
            monitor.running.store(false, Ordering::Relaxed);
        })?;
    Ok(stop)
}

pub fn mark_running<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Monitor>()
        .running
        .store(true, Ordering::Relaxed);
}

pub(crate) fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_watched(read_at: Option<Instant>, now: Instant) -> bool {
    read_at.is_some_and(|read_at| now.duration_since(read_at) <= WATCHED_FOR)
}

fn counter_at(tick: usize, is_watched: bool) -> Option<Counter> {
    let turn = if is_watched {
        tick % 2
    } else {
        tick % TICKS_PER_UNWATCHED_COUNTER
    };
    [Counter::Gpu, Counter::Disk].get(turn).copied()
}

fn interval(is_open: bool) -> Duration {
    if is_open { OPEN_INTERVAL } else { INTERVAL }
}

fn is_step_over(pending: usize, is_open: bool) -> bool {
    !is_open || pending as u64 * OPEN_INTERVAL.as_secs() >= INTERVAL.as_secs()
}

fn next_sample(waits: &mpsc::Receiver<()>, interval: Duration) -> bool {
    matches!(
        waits.recv_timeout(interval),
        Err(mpsc::RecvTimeoutError::Timeout)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counters(is_watched: bool) -> Vec<Option<Counter>> {
        (0..10).map(|tick| counter_at(tick, is_watched)).collect()
    }

    #[test]
    fn có_người_xem_thì_gpu_và_ổ_đĩa_được_đọc_xen_kẽ_mỗi_nhịp() {
        let turns = counters(true);
        assert!(
            turns
                .iter()
                .step_by(2)
                .all(|turn| *turn == Some(Counter::Gpu))
        );
        assert!(
            turns
                .iter()
                .skip(1)
                .step_by(2)
                .all(|turn| *turn == Some(Counter::Disk))
        );
    }

    #[test]
    fn không_ai_xem_thì_mỗi_mười_giây_vẫn_có_một_mẫu_gpu_và_một_mẫu_ổ_đĩa() {
        let step = Span::QuarterHour.step().as_secs() / INTERVAL.as_secs();
        let turns = counters(false);
        for turns in turns.chunks(step as usize) {
            for counter in [Counter::Gpu, Counter::Disk] {
                assert_eq!(
                    turns.iter().filter(|turn| **turn == Some(counter)).count(),
                    1
                );
            }
        }
    }

    #[test]
    fn bảng_mở_thì_đo_mỗi_giây_nhưng_lịch_sử_vẫn_hai_giây_một_điểm() {
        assert_eq!(interval(true), Duration::from_secs(1));
        assert_eq!(interval(false), INTERVAL);
        assert!(!is_step_over(1, true));
        assert!(is_step_over(2, true));
        assert!(is_step_over(1, false));
    }

    #[test]
    fn mặc_định_không_gọi_ra_ngoài_và_chỉ_đo_khi_công_tắc_bật() {
        let folder = tempfile::TempDir::new().unwrap();
        let path = folder.path().join("settings.json");
        let settings = SettingsFile::new(path.clone());
        let monitor = Monitor::default();
        let refuse = || -> Result<Option<f64>, String> { panic!("must not leave the machine") };
        check_connection(&monitor, &settings, refuse);
        assert!(!connection_now(&monitor, &settings).unwrap().enabled);

        settings.set_connection_checks(true).unwrap();
        check_connection(&monitor, &settings, || Ok(Some(12.0)));
        let answer = connection_now(&monitor, &settings).unwrap();
        assert_eq!((answer.enabled, answer.latency_ms), (true, Some(12.0)));

        settings.set_connection_checks(false).unwrap();
        check_connection(&monitor, &settings, refuse);
        assert!(
            connection_now(&monitor, &settings)
                .unwrap()
                .checks
                .is_empty()
        );

        std::fs::write(&path, r#"{"connection_checks": "yes"}"#).unwrap();
        check_connection(&monitor, &settings, refuse);
        assert!(connection_now(&monitor, &settings).is_err());
    }

    #[test]
    fn tắt_giữa_lúc_đang_đo_thì_bỏ_kết_quả() {
        let folder = tempfile::TempDir::new().unwrap();
        let settings = SettingsFile::new(folder.path().join("settings.json"));
        let monitor = Monitor::default();
        settings.set_connection_checks(true).unwrap();
        check_connection(&monitor, &settings, || {
            settings.set_connection_checks(false).unwrap();
            Ok(Some(12.0))
        });
        assert!(
            held(&monitor.connection)
                .answer(SystemTime::now())
                .checks
                .is_empty()
        );
    }

    #[test]
    fn chỉ_coi_là_đang_xem_khi_số_đo_vừa_được_đọc() {
        let now = Instant::now();
        assert!(!is_watched(None, now));
        assert!(is_watched(Some(now), now + INTERVAL * 2));
        assert!(!is_watched(Some(now), now + INTERVAL * 4));
    }

    #[test]
    fn ngừng_chờ_mẫu_ngay_khi_desk_thoát() {
        let (stop, waits) = mpsc::channel();
        stop.send(()).unwrap();
        assert!(!next_sample(&waits, Duration::from_secs(60)));
        drop(stop);
        assert!(!next_sample(&waits, Duration::from_secs(60)));
    }
}
