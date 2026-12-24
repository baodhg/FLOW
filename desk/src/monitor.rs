use std::error::Error as StdError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use flow_local::app_usage::{AppList, AppReader, Metric};
use flow_local::error::{Error, ErrorCode};
use flow_local::monitor::{
    CoreGroup, Cpu, History, MemoryUse, Pressure, Rates, Sampler, core_groups, pressure,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::commands::{Answer, answer};
use crate::menu_bar::{self, Reading};
use crate::panel;

const INTERVAL: Duration = Duration::from_secs(2);
const TICKS_PER_PRESSURE: usize = 5;

#[derive(Default)]
pub struct Monitor {
    latest: Mutex<Latest>,
    reader: Mutex<AppReader>,
    running: AtomicBool,
}

#[derive(Default)]
struct Latest {
    history: History,
    pressure: Option<Pressure>,
    core_groups: Vec<CoreGroup>,
}

#[derive(Debug, Serialize)]
pub struct Resources {
    pub interval_seconds: u64,
    pub samples: Vec<TimedSample>,
    pub pressure: Option<Pressure>,
    pub core_groups: Vec<CoreGroup>,
}

#[derive(Debug, Serialize)]
pub struct TimedSample {
    pub age_seconds: f64,
    pub cpu: Option<Cpu>,
    pub memory: Option<MemoryUse>,
    pub network: Option<Rates>,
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
pub fn resources(monitor: State<'_, Monitor>) -> Resources {
    let latest = held(&monitor.latest);
    Resources {
        interval_seconds: INTERVAL.as_secs(),
        samples: latest
            .history
            .samples()
            .map(|sample| TimedSample {
                age_seconds: sample.at.elapsed().as_secs_f64(),
                cpu: sample.cpu.clone(),
                memory: sample.memory.clone(),
                network: sample.network,
            })
            .collect(),
        pressure: latest.pressure,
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

#[tauri::command]
pub fn close_resources<R: Runtime>(app: AppHandle<R>) {
    panel::close(&app);
}

pub fn start<R: Runtime>(app: &AppHandle<R>) -> Result<mpsc::Sender<()>, Box<dyn StdError>> {
    let mut sampler = Sampler::new()?;
    let tray = menu_bar::build(app)?;
    let (stop, waits) = mpsc::channel();
    let app = app.clone();
    std::thread::Builder::new()
        .name("resource-monitor".into())
        .spawn(move || {
            let monitor = app.state::<Monitor>();
            held(&monitor.latest).core_groups = core_groups();
            let mut tick = 0;
            while next_sample(&waits, INTERVAL) {
                let sample = sampler.read();
                let is_open = panel::is_open(&app);
                let level = (is_open || tick % TICKS_PER_PRESSURE == 0).then(pressure);
                tick += 1;
                let reading = {
                    let mut latest = held(&monitor.latest);
                    if let Some(level) = level {
                        latest.pressure = level;
                    }
                    let reading = Reading::new(&sample, latest.pressure);
                    latest.history.push(sample);
                    reading
                };
                if let Err(error) = menu_bar::show(&tray, reading) {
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

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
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

    #[test]
    fn ngừng_chờ_mẫu_ngay_khi_desk_thoát() {
        let (stop, waits) = mpsc::channel();
        stop.send(()).unwrap();
        assert!(!next_sample(&waits, Duration::from_secs(60)));
        drop(stop);
        assert!(!next_sample(&waits, Duration::from_secs(60)));
    }
}
