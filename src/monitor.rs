use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::Networks;
use systemstat::platform::common::Platform;
use systemstat::{CPULoad, DelayedMeasurement, System};

use crate::machine::sysctl;
use crate::process;

const MAX_SAMPLES: usize = 60;
const TIME_LIMIT: Duration = Duration::from_secs(5);

type Counters = BTreeMap<String, (u64, u64)>;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rates {
    pub received: f64,
    pub sent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cpu {
    pub user: f32,
    pub system: f32,
    pub cores: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MemoryUse {
    pub total: u64,
    pub used: u64,
    pub app: u64,
    pub wired: u64,
    pub compressed: u64,
    pub swap: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Sample {
    pub at: Instant,
    pub cpu: Option<Cpu>,
    pub memory: Option<MemoryUse>,
    pub network: Option<Rates>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pressure {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreKind {
    Efficiency,
    Performance,
    Super,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoreGroup {
    pub kind: CoreKind,
    pub cores: Vec<usize>,
}

#[derive(Debug, Default, Clone)]
pub struct History {
    samples: VecDeque<Sample>,
}

impl History {
    pub fn push(&mut self, sample: Sample) {
        if self.samples.len() == MAX_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn samples(&self) -> impl Iterator<Item = &Sample> {
        self.samples.iter()
    }
}

#[derive(Default)]
struct Traffic {
    previous: Option<(Instant, Counters)>,
}

impl Traffic {
    fn update(&mut self, now: Instant, counters: Counters) -> Option<Rates> {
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
        Some(Rates {
            received: received / seconds,
            sent: sent / seconds,
        })
    }
}

pub struct Sampler {
    system: System,
    networks: Networks,
    traffic: Traffic,
    load: Option<DelayedMeasurement<Vec<CPULoad>>>,
}

impl Sampler {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut sampler = Self {
            system: System::new(),
            networks: Networks::new()?,
            traffic: Traffic::default(),
            load: None,
        };
        sampler.read();
        Ok(sampler)
    }

    pub fn read(&mut self) -> Sample {
        let measured = self.load.take().and_then(|load| load.done().ok());
        self.load = self.system.cpu_load().ok();
        Sample {
            at: Instant::now(),
            cpu: measured.and_then(|loads| summarise(&loads)),
            memory: self.memory(),
            network: self.network(),
        }
    }

    fn memory(&self) -> Option<MemoryUse> {
        let pages = self.system.memory().ok()?.platform_memory;
        let wired = pages.wired.as_u64();
        let compressed = pages.compressor.as_u64();
        let app = (pages.active.as_u64() + pages.inactive.as_u64() + pages.speculative.as_u64())
            .saturating_sub(pages.purgeable.as_u64() + pages.external.as_u64());
        Some(MemoryUse {
            total: pages.total.as_u64(),
            used: app + wired + compressed,
            app,
            wired,
            compressed,
            swap: self
                .system
                .swap()
                .ok()
                .map(|swap| swap.platform_swap.used.as_u64()),
        })
    }

    fn network(&mut self) -> Option<Rates> {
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
        self.traffic.update(Instant::now(), counters)
    }
}

pub fn pressure() -> Option<Pressure> {
    parse_pressure(&sysctl("kern.memorystatus_vm_pressure_level")?)
}

pub fn core_groups() -> Vec<CoreGroup> {
    process::run(
        Path::new("/usr/sbin/ioreg"),
        &["-p", "IODeviceTree", "-rn", "cpus", "-l", "-w0"],
        Path::new("/"),
        TIME_LIMIT,
    )
    .map(|finished| parse_core_groups(&finished.stdout))
    .unwrap_or_default()
}

fn summarise(loads: &[CPULoad]) -> Option<Cpu> {
    let count = loads.len() as f32;
    let average = |part: fn(&CPULoad) -> f32| {
        Some(100.0 * loads.iter().map(part).sum::<f32>() / count).filter(|value| value.is_finite())
    };
    Some(Cpu {
        user: average(|load| load.user + load.nice)?,
        system: average(|load| load.system)?,
        cores: loads
            .iter()
            .map(|load| 100.0 * (load.user + load.nice + load.system))
            .collect(),
    })
}

fn parse_pressure(level: &str) -> Option<Pressure> {
    match level {
        "1" => Some(Pressure::Normal),
        "2" => Some(Pressure::Warning),
        "4" => Some(Pressure::Critical),
        _ => None,
    }
}

fn parse_core_groups(tree: &str) -> Vec<CoreGroup> {
    let mut clusters = BTreeMap::new();
    for node in tree.split("+-o ") {
        let property = |name: &str| {
            node.lines()
                .find_map(|line| line.split_once(&format!("\"{name}\" = ")))
                .map(|(_, value)| value.trim_matches(|c: char| !c.is_ascii_alphanumeric()))
        };
        if let (Some(cluster), Some(Ok(index))) = (
            property("cluster-type"),
            property("logical-cpu-id").map(str::parse::<usize>),
        ) {
            clusters.insert(index, cluster);
        }
    }
    let has_middle = clusters.values().any(|cluster| *cluster == "M");
    let mut groups: Vec<CoreGroup> = Vec::new();
    for (index, cluster) in clusters {
        let kind = match cluster {
            "E" => CoreKind::Efficiency,
            "P" if has_middle => CoreKind::Super,
            "P" | "M" => CoreKind::Performance,
            _ => return Vec::new(),
        };
        match groups.iter_mut().find(|group| group.kind == kind) {
            Some(group) => group.cores.push(index),
            None => groups.push(CoreGroup {
                kind,
                cores: vec![index],
            }),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tốc_độ_cần_hai_mẫu_liên_tiếp_và_bỏ_qua_bộ_đếm_bị_đặt_lại() {
        let mut rate = Traffic::default();
        let start = Instant::now();
        let measure = |bytes| BTreeMap::from([("en0".to_owned(), (bytes, bytes * 2))]);
        assert_eq!(rate.update(start, measure(50)), None);
        assert_eq!(
            rate.update(start + Duration::from_secs(2), measure(150)),
            Some(Rates {
                received: 50.0,
                sent: 100.0
            })
        );
        assert_eq!(
            rate.update(start + Duration::from_secs(4), measure(5)),
            None
        );
    }

    #[test]
    fn lịch_sử_chỉ_giữ_các_mẫu_mới_nhất() {
        let start = Instant::now();
        let mut history = History::default();
        for second in 0..80 {
            history.push(Sample {
                at: start + Duration::from_secs(second),
                cpu: None,
                memory: None,
                network: None,
            });
        }
        assert_eq!(history.samples().count(), 60);
        assert_eq!(
            history.samples().next().map(|sample| sample.at),
            Some(start + Duration::from_secs(20))
        );
    }

    #[test]
    fn mức_áp_lực_lạ_không_bị_coi_là_bình_thường() {
        assert_eq!(parse_pressure("1"), Some(Pressure::Normal));
        assert_eq!(parse_pressure("2"), Some(Pressure::Warning));
        assert_eq!(parse_pressure("4"), Some(Pressure::Critical));
        assert_eq!(parse_pressure("7"), None);
    }

    fn core(index: usize, cluster: &str) -> String {
        format!(
            "+-o cpu{index}  <class IOPlatformDevice>\n  \"logical-cpu-id\" = {index}\n  \"cluster-type\" = <\"{cluster}\">\n"
        )
    }

    #[test]
    fn nhân_p_là_siêu_nhân_chỉ_khi_chip_có_nhóm_m() {
        let kinds = |clusters: &[&str]| {
            let tree: String = clusters
                .iter()
                .enumerate()
                .map(|(index, cluster)| core(index, cluster))
                .collect();
            parse_core_groups(&tree)
                .into_iter()
                .map(|group| (group.kind, group.cores))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds(&["E", "E", "P", "M"]),
            [
                (CoreKind::Efficiency, vec![0, 1]),
                (CoreKind::Super, vec![2]),
                (CoreKind::Performance, vec![3])
            ]
        );
        assert_eq!(
            kinds(&["E", "P"]),
            [
                (CoreKind::Efficiency, vec![0]),
                (CoreKind::Performance, vec![1])
            ]
        );
        assert_eq!(kinds(&["E", "X"]), []);
    }

    #[test]
    fn các_phần_bộ_nhớ_đọc_từ_máy_cộng_lại_bằng_phần_đang_dùng() {
        let mut sampler = Sampler::new().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let sample = sampler.read();
        let memory = sample.memory.unwrap();
        assert_eq!(memory.used, memory.app + memory.wired + memory.compressed);
        assert!(memory.used > 0 && memory.used <= memory.total);
        let cpu = sample.cpu.unwrap();
        assert!((0.0..=100.1).contains(&(cpu.user + cpu.system)));
        assert_eq!(
            cpu.cores.len(),
            std::thread::available_parallelism().unwrap().get()
        );
    }
}
