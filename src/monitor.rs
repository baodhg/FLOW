use std::collections::{BTreeMap, VecDeque};
use std::time::Instant;
use sysinfo::{Networks, ProcessRefreshKind, ProcessesToUpdate, System};

type Counters = BTreeMap<String, (u64, u64)>;

#[derive(Default)]
struct Traffic {
    previous: Option<(Instant, Counters)>,
}

impl Traffic {
    fn update(&mut self, now: Instant, counters: Counters) -> Option<(f64, f64)> {
        let (before, previous) = self.previous.replace((now, counters.clone()))?;
        let seconds = now.checked_duration_since(before)?.as_secs_f64();
        if seconds == 0.0 || counters.is_empty() || previous.keys().ne(counters.keys()) {
            return None;
        }
        let mut received = 0.0;
        let mut sent = 0.0;
        for (name, (rx, tx)) in counters {
            let (last_rx, last_tx) = previous.get(&name)?;
            received += rx.checked_sub(*last_rx)? as f64;
            sent += tx.checked_sub(*last_tx)? as f64;
        }
        Some((received / seconds, sent / seconds))
    }
}

#[derive(Default, Clone)]
pub struct History {
    pub rows: VecDeque<(Instant, String)>,
}

impl History {
    pub fn push(&mut self, row: String) {
        if self.rows.len() == 12 {
            self.rows.pop_front();
        }
        self.rows.push_back((Instant::now(), row));
    }
}

pub struct Sampler {
    system: System,
    networks: Networks,
    traffic: Traffic,
}

pub struct Reading {
    pub cpu: Option<f32>,
    pub used: u64,
    pub total: u64,
    pub swap: u64,
    pub rates: Option<(f64, f64)>,
}

impl Sampler {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut sampler = Self {
            system: System::new()?,
            networks: Networks::new()?,
            traffic: Traffic::default(),
        };
        sampler.read();
        Ok(sampler)
    }

    pub fn read(&mut self) -> Reading {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.networks.refresh(true);
        let counters = self
            .networks
            .iter()
            .filter(|(name, _)| name.as_encoded_bytes().starts_with(b"en"))
            .map(|(name, data)| {
                (
                    name.to_string_lossy().into_owned(),
                    (data.total_received(), data.total_transmitted()),
                )
            })
            .collect();
        Reading {
            cpu: Some(self.system.global_cpu_usage())
                .filter(|value| !self.system.cpus().is_empty() && value.is_finite()),
            used: self.system.used_memory(),
            total: self.system.total_memory(),
            swap: self.system.used_swap(),
            rates: self.traffic.update(Instant::now(), counters),
        }
    }
}

pub fn largest_processes() -> Result<Vec<(String, u64)>, sysinfo::Error> {
    let mut system = System::new()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    let mut rows: Vec<_> = system
        .processes()
        .values()
        .map(|process| {
            (
                process.name().to_string_lossy().into_owned(),
                process.memory(),
            )
        })
        .collect();
    rows.sort_unstable_by_key(|row| std::cmp::Reverse(row.1));
    rows.truncate(5);
    Ok(rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn tốc_độ_cần_hai_mẫu_liên_tiếp_và_bỏ_qua_bộ_đếm_bị_đặt_lại() {
        let mut rate = Traffic::default();
        let start = Instant::now();
        let measure = |bytes| BTreeMap::from([("en0".to_owned(), (bytes, bytes * 2))]);
        assert_eq!(rate.update(start, measure(50)), None);
        assert_eq!(
            rate.update(start + Duration::from_secs(2), measure(150)),
            Some((50.0, 100.0))
        );
        assert_eq!(
            rate.update(start + Duration::from_secs(4), measure(5)),
            None
        );
    }

    #[test]
    fn lịch_sử_chỉ_giữ_các_mẫu_mới_nhất() {
        let mut history = History::default();
        for i in 0..80 {
            history.push(i.to_string());
        }
        assert_eq!(history.rows.len(), 12);
        assert_eq!(
            history.rows.front().map(|(_, row)| row.as_str()),
            Some("68")
        );
    }
}
