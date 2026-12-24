use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use flow_local::monitor::{History, Reading, Sampler, largest_processes};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Runtime};

#[derive(Clone, Default)]
struct Details {
    memory: String,
    history: History,
}

fn speed(bytes: f64) -> String {
    if bytes < 1_000_000.0 {
        format!("{:.0} KB/s", bytes / 1000.0)
    } else {
        format!("{:.1} MB/s", bytes / 1_000_000.0)
    }
}

fn title(reading: &Reading) -> String {
    let rates = reading
        .rates
        .map(|(rx, tx)| format!("↑{} ↓{}", speed(tx), speed(rx)))
        .unwrap_or_else(|| "↑— ↓—".into());
    let ram = if reading.total > 0 {
        format!("{:.0}%", 100.0 * reading.used as f64 / reading.total as f64)
    } else {
        "—".into()
    };
    let cpu = reading
        .cpu
        .map(|value| format!("{value:.0}%"))
        .unwrap_or_else(|| "—".into());
    format!("CPU {cpu}  RAM {ram}  {rates}")
}

fn show<R: Runtime>(tray: &TrayIcon<R>, details: &Mutex<Details>) -> Result<(), Box<dyn Error>> {
    let snapshot = details
        .lock()
        .map_err(|_| "Monitor history unavailable")?
        .clone();
    let app = tray.app_handle();
    let menu = Menu::new(app)?;
    let line = |label: &str| -> tauri::Result<()> {
        menu.append(&MenuItem::new(app, label, true, None::<&str>)?)
    };
    line("FLOW · System resources")?;
    if snapshot.history.rows.is_empty() {
        line("Waiting for the first sample…")?;
    } else {
        line(&snapshot.memory)?;
        line("Recent samples · newest first · network on en* interfaces")?;
        for (time, row) in snapshot.history.rows.iter().rev() {
            line(&format!("{}s ago   {row}", time.elapsed().as_secs()))?;
        }
    }
    line("Largest processes by resident memory · at opening")?;
    match largest_processes() {
        Ok(rows) if rows.is_empty() => line("No process memory data available")?,
        Ok(rows) => {
            for (name, bytes) in rows {
                line(&format!("{name}   {:.0} MiB", bytes as f64 / 1048576.0))?;
            }
        }
        Err(error) => line(&format!("Process memory unavailable: {error}"))?,
    }
    tray.set_menu(Some(menu))?;
    tray.show_menu()?;
    Ok(())
}

fn next_sample(waits: &mpsc::Receiver<()>, interval: Duration) -> bool {
    matches!(
        waits.recv_timeout(interval),
        Err(mpsc::RecvTimeoutError::Timeout)
    )
}

fn memory_summary(reading: &Reading) -> String {
    let gib = 1024.0_f64.powi(3);
    let ram = if reading.total > 0 {
        format!(
            "RAM {:.1} / {:.1} GiB",
            reading.used as f64 / gib,
            reading.total as f64 / gib
        )
    } else {
        "RAM unavailable".into()
    };
    format!("{ram}   Swap {:.1} GiB", reading.swap as f64 / gib)
}

pub fn start<R: Runtime>(app: &AppHandle<R>) -> Result<mpsc::Sender<()>, Box<dyn Error>> {
    let mut sampler = Sampler::new()?;
    let details = Arc::new(Mutex::new(Details::default()));
    let view = Arc::clone(&details);
    let tray = TrayIconBuilder::new()
        .title("CPU —  RAM —")
        .show_menu_on_left_click(false)
        .show_menu_on_right_click(false)
        .on_tray_icon_event(move |tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) && let Err(error) = show(tray, &view)
            {
                eprintln!("Resource menu failed: {error}");
            }
        })
        .build(app)?;
    let (stop, waits) = mpsc::channel();
    std::thread::Builder::new()
        .name("resource-monitor".into())
        .spawn(move || {
            let pending = Arc::new(AtomicBool::new(false));
            while next_sample(&waits, Duration::from_secs(2)) {
                let reading = sampler.read();
                let label = title(&reading);
                {
                    let Ok(mut snapshot) = details.lock() else {
                        eprintln!("Resource monitor history lock failed");
                        break;
                    };
                    snapshot.memory = memory_summary(&reading);
                    snapshot.history.push(label.clone());
                }
                if pending.swap(true, Ordering::Relaxed) {
                    continue;
                }
                let queued = Arc::clone(&pending);
                let item = tray.clone();
                if let Err(error) = tray.app_handle().run_on_main_thread(move || {
                    if let Err(error) = item.set_title(Some(&label)) {
                        eprintln!("Resource menu update failed: {error}");
                    }
                    queued.store(false, Ordering::Relaxed);
                }) {
                    eprintln!("Resource menu dispatch failed: {error}");
                    break;
                }
            }
        })?;
    Ok(stop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ngừng_chờ_mẫu_ngay_khi_desk_thoát() {
        let (stop, waits) = mpsc::channel();
        drop(stop);
        assert!(!next_sample(&waits, Duration::from_secs(60)));
    }

    #[test]
    fn hiển_thị_rõ_khi_không_đọc_được_cpu_và_ram() {
        let reading = Reading {
            cpu: None,
            used: 0,
            total: 0,
            swap: 0,
            rates: None,
        };
        assert!(title(&reading).contains("CPU —  RAM —"));
        assert!(memory_summary(&reading).contains("RAM unavailable"));
    }
}
