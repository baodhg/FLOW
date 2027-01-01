use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use sysinfo::Networks;
use systemstat::platform::common::Platform;
use systemstat::{CPULoad, DelayedMeasurement, System};

use crate::machine::sysctl;
use crate::process;

const DATA_VOLUME: &str = "/System/Volumes/Data";
const TIME_LIMIT: Duration = Duration::from_secs(5);

type Counters = BTreeMap<String, (u64, u64)>;

pub fn booted_at() -> Option<i64> {
    let booted = System::new().boot_time().ok()?;
    Some(booted.unix_timestamp())
}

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
    pub swap: Option<SwapUse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SwapUse {
    pub total: u64,
    pub used: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Gpu {
    pub load: f32,
    pub memory: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DiskRates {
    pub read: f64,
    pub written: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Volume {
    pub total: u64,
    pub free: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Facts {
    pub load: Option<[f32; 3]>,
    pub booted_at: Option<i64>,
    pub volume: Option<Volume>,
}

#[derive(Debug, Clone)]
pub struct Sample {
    pub at: SystemTime,
    pub cpu: Option<Cpu>,
    pub memory: Option<MemoryUse>,
    pub network: Option<Rates>,
    pub gpu: Option<Gpu>,
    pub disk: Option<DiskRates>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Span {
    #[default]
    TwoMinutes,
    QuarterHour,
    Hour,
    Day,
}

impl Span {
    const LONG: [Self; 3] = [Self::QuarterHour, Self::Hour, Self::Day];

    pub fn length(self) -> Duration {
        Duration::from_secs(match self {
            Self::TwoMinutes => 120,
            Self::QuarterHour => 900,
            Self::Hour => 3600,
            Self::Day => 86_400,
        })
    }

    pub fn step(self) -> Duration {
        Duration::from_secs(match self {
            Self::TwoMinutes => 2,
            Self::QuarterHour => 10,
            Self::Hour => 30,
            Self::Day => 300,
        })
    }

    fn points(self) -> usize {
        (self.length().as_secs() / self.step().as_secs()) as usize + 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    Gpu,
    Disk,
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

#[derive(Debug, Clone)]
pub struct History {
    recent: VecDeque<Sample>,
    long: Vec<Averages>,
}

#[derive(Debug, Clone)]
struct Averages {
    span: Span,
    kept: VecDeque<Sample>,
    open: Vec<Sample>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            recent: VecDeque::new(),
            long: Span::LONG
                .into_iter()
                .map(|span| Averages {
                    span,
                    kept: VecDeque::new(),
                    open: Vec::new(),
                })
                .collect(),
        }
    }
}

impl History {
    pub fn push(&mut self, sample: Sample) {
        for averages in &mut self.long {
            averages.push(sample.clone());
        }
        keep(&mut self.recent, sample, Span::TwoMinutes.points());
    }

    pub fn samples(&self, span: Span) -> Vec<Sample> {
        match self.long.iter().find(|averages| averages.span == span) {
            Some(averages) => averages
                .kept
                .iter()
                .cloned()
                .chain(average(&averages.open))
                .collect(),
            None => self.recent.iter().cloned().collect(),
        }
    }
}

impl Averages {
    fn push(&mut self, sample: Sample) {
        let is_over = self.open.first().is_some_and(|first| {
            sample
                .at
                .duration_since(first.at)
                .map_or(true, |age| age >= self.span.step())
        });
        if is_over && let Some(done) = average(&std::mem::take(&mut self.open)) {
            keep(&mut self.kept, done, self.span.points());
        }
        self.open.push(sample);
    }
}

fn keep(samples: &mut VecDeque<Sample>, sample: Sample, limit: usize) {
    if samples.len() == limit {
        samples.pop_front();
    }
    samples.push_back(sample);
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), value| (sum + value, count + 1.0));
    (count > 0.0).then_some(sum / count)
}

pub fn average(samples: &[Sample]) -> Option<Sample> {
    let at = samples.last()?.at;
    let cpus: Vec<&Cpu> = samples.iter().filter_map(|s| s.cpu.as_ref()).collect();
    let memory: Vec<&MemoryUse> = samples.iter().filter_map(|s| s.memory.as_ref()).collect();
    let bytes = |part: fn(&MemoryUse) -> u64| {
        mean(memory.iter().map(|m| part(m) as f64)).unwrap_or_default() as u64
    };
    let swaps = || memory.iter().filter_map(|m| m.swap);
    let networks = || samples.iter().filter_map(|s| s.network);
    let gpus = || samples.iter().filter_map(|s| s.gpu);
    let disks = || samples.iter().filter_map(|s| s.disk);
    Some(Sample {
        at,
        cpu: cpus.last().and_then(|last| {
            Some(Cpu {
                user: mean(cpus.iter().map(|cpu| f64::from(cpu.user)))? as f32,
                system: mean(cpus.iter().map(|cpu| f64::from(cpu.system)))? as f32,
                cores: (0..last.cores.len())
                    .filter_map(|core| {
                        mean(
                            cpus.iter()
                                .filter_map(|cpu| cpu.cores.get(core).copied().map(f64::from)),
                        )
                    })
                    .map(|load| load as f32)
                    .collect(),
            })
        }),
        memory: memory.last().map(|last| {
            let (app, wired, compressed) = (
                bytes(|m| m.app),
                bytes(|m| m.wired),
                bytes(|m| m.compressed),
            );
            MemoryUse {
                total: last.total,
                used: app + wired + compressed,
                app,
                wired,
                compressed,
                swap: swaps().next_back().and_then(|last| {
                    Some(SwapUse {
                        total: last.total,
                        used: mean(swaps().map(|swap| swap.used as f64))? as u64,
                    })
                }),
            }
        }),
        network: mean(networks().map(|r| r.received))
            .zip(mean(networks().map(|r| r.sent)))
            .map(|(received, sent)| Rates { received, sent }),
        gpu: mean(gpus().map(|g| f64::from(g.load)))
            .zip(mean(gpus().map(|g| g.memory as f64)))
            .map(|(load, memory)| Gpu {
                load: load as f32,
                memory: memory as u64,
            }),
        disk: mean(disks().map(|d| d.read))
            .zip(mean(disks().map(|d| d.written)))
            .map(|(read, written)| DiskRates { read, written }),
    })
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
    disks: Traffic,
    load: Option<DelayedMeasurement<Vec<CPULoad>>>,
}

impl Sampler {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut sampler = Self {
            system: System::new(),
            networks: Networks::new()?,
            traffic: Traffic::default(),
            disks: Traffic::default(),
            load: None,
        };
        sampler.read(None);
        Ok(sampler)
    }

    pub fn read(&mut self, counter: Option<Counter>) -> Sample {
        let measured = self.load.take().and_then(|load| load.done().ok());
        self.load = self.system.cpu_load().ok();
        Sample {
            at: SystemTime::now(),
            cpu: measured.and_then(|loads| summarise(&loads)),
            memory: self.memory(),
            network: self.network(),
            gpu: (counter == Some(Counter::Gpu))
                .then(|| parse_gpu(&registry("IOAccelerator")?))
                .flatten(),
            disk: (counter == Some(Counter::Disk))
                .then(|| self.disk())
                .flatten(),
        }
    }

    pub fn facts(&self) -> Facts {
        Facts {
            load: self
                .system
                .load_average()
                .ok()
                .map(|load| [load.one, load.five, load.fifteen]),
            booted_at: booted_at(),
            volume: self.system.mount_at(DATA_VOLUME).ok().map(|volume| Volume {
                total: volume.total.as_u64(),
                free: volume.avail.as_u64(),
            }),
        }
    }

    fn disk(&mut self) -> Option<DiskRates> {
        let counters = parse_disks(&registry("IOBlockStorageDriver")?);
        let rates = self.disks.update(Instant::now(), counters)?;
        Some(DiskRates {
            read: rates.received,
            written: rates.sent,
        })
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
            swap: self.system.swap().ok().map(|swap| SwapUse {
                total: swap.platform_swap.total.as_u64(),
                used: swap.platform_swap.used.as_u64(),
            }),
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

pub fn pressure_percent() -> Option<u8> {
    let free: u8 = sysctl("kern.memorystatus_level")?.parse().ok()?;
    100_u8.checked_sub(free)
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

fn registry(class: &str) -> Option<String> {
    process::run(
        Path::new("/usr/sbin/ioreg"),
        &["-r", "-c", class, "-d1", "-w0"],
        Path::new("/"),
        TIME_LIMIT,
    )
    .ok()
    .filter(|finished| finished.success)
    .map(|finished| finished.stdout)
}

fn registry_number(node: &str, name: &str) -> Option<u64> {
    let (_, rest) = node.split_once(&format!("\"{name}\"="))?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn parse_gpu(tree: &str) -> Option<Gpu> {
    tree.split("+-o ")
        .filter_map(|node| {
            Some(Gpu {
                load: registry_number(node, "Device Utilization %")? as f32,
                memory: registry_number(node, "In use system memory")?,
            })
        })
        .max_by(|one, other| one.load.total_cmp(&other.load))
}

fn parse_disks(tree: &str) -> Counters {
    tree.split("+-o ")
        .filter_map(|node| {
            let (_, id) = node.split_once("id ")?;
            Some((
                id.split(',').next()?.to_owned(),
                (
                    registry_number(node, "Bytes (Read)")?,
                    registry_number(node, "Bytes (Write)")?,
                ),
            ))
        })
        .collect()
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

    fn sample(at: SystemTime, load: Option<f32>) -> Sample {
        Sample {
            at,
            cpu: load.map(|user| Cpu {
                user,
                system: 0.0,
                cores: vec![user],
            }),
            memory: None,
            network: None,
            gpu: load.map(|load| Gpu { load, memory: 10 }),
            disk: None,
        }
    }

    #[test]
    fn mỗi_khoảng_xem_giữ_đủ_độ_dài_và_bỏ_mẫu_cũ_nhất() {
        let start = SystemTime::UNIX_EPOCH;
        let mut history = History::default();
        for tick in 0..2000 {
            history.push(sample(start + Duration::from_secs(2 * tick), Some(1.0)));
        }
        let last = start + Duration::from_secs(3998);
        for (span, kept) in [
            (Span::TwoMinutes, 62),
            (Span::QuarterHour, 92),
            (Span::Hour, 122),
        ] {
            let samples = history.samples(span);
            assert!(
                (kept..=kept + 1).contains(&samples.len()),
                "{span:?} {}",
                samples.len()
            );
            assert_eq!(samples.last().unwrap().at, last);
            let covered = last.duration_since(samples[0].at).unwrap();
            assert!(
                covered >= span.length() + span.step(),
                "{span:?} {covered:?}"
            );
        }
        assert_eq!(history.samples(Span::Day).len(), 14);
    }

    #[test]
    fn khoảng_dài_lấy_trung_bình_và_để_trống_khi_máy_ngủ() {
        let start = SystemTime::UNIX_EPOCH;
        let mut history = History::default();
        for (second, load) in [
            (0, Some(10.0)),
            (2, None),
            (4, Some(30.0)),
            (3600, Some(50.0)),
        ] {
            history.push(sample(start + Duration::from_secs(second), load));
        }
        let samples = history.samples(Span::QuarterHour);
        let loads: Vec<f32> = samples
            .iter()
            .map(|s| s.cpu.as_ref().unwrap().user)
            .collect();
        assert_eq!(loads, [20.0, 50.0]);
        assert_eq!(
            samples[0].gpu,
            Some(Gpu {
                load: 20.0,
                memory: 10
            })
        );
        assert_eq!(samples[0].at, start + Duration::from_secs(4));
    }

    #[test]
    fn đọc_gpu_bận_nhất_và_bộ_đếm_từng_ổ_đĩa() {
        let gpu = "+-o A  <class X, id 0x1, registered>\n {\n \"PerformanceStatistics\" = {\"In use system memory\"=5,\"Device Utilization %\"=7}\n+-o B  <class X, id 0x2>\n \"PerformanceStatistics\" = {\"Device Utilization %\"=42,\"In use system memory\"=900}\n";
        assert_eq!(
            parse_gpu(gpu),
            Some(Gpu {
                load: 42.0,
                memory: 900
            })
        );
        assert_eq!(parse_gpu("+-o A  <class X>\n"), None);
        let disks = "+-o IOBlockStorageDriver  <class IOBlockStorageDriver, id 0x10, registered>\n \"Statistics\" = {\"Bytes (Read)\"=11,\"Bytes (Write)\"=22}\n+-o IOBlockStorageDriver  <class IOBlockStorageDriver, id 0x20, registered>\n \"Statistics\" = {\"Bytes (Write)\"=4,\"Bytes (Read)\"=3}\n";
        assert_eq!(
            parse_disks(disks),
            BTreeMap::from([("0x10".to_owned(), (11, 22)), ("0x20".to_owned(), (3, 4))])
        );
    }

    fn check_gpu(tree: &str, sample: Option<Gpu>) {
        let available = tree.split("+-o ").any(|node| {
            node.contains(r#""Device Utilization %""#) && node.contains(r#""In use system memory""#)
        });
        assert_eq!(sample.is_some(), available);
        if let Some(gpu) = sample {
            assert!((0.0..=100.0).contains(&gpu.load));
        }
    }

    #[test]
    fn máy_không_có_bộ_đếm_gpu_để_trống_mẫu() {
        check_gpu("", parse_gpu(""));
        check_gpu("+-o GPU", parse_gpu("+-o GPU"));
    }

    #[test]
    fn đọc_được_gpu_ổ_đĩa_và_thông_tin_máy_thật() {
        let mut sampler = Sampler::new().unwrap();
        let gpu = registry("IOAccelerator").expect("cannot query GPU counters");
        check_gpu(&gpu, sampler.read(Some(Counter::Gpu)).gpu);
        let disks = registry("IOBlockStorageDriver").expect("cannot query disk counters");
        let available = disks
            .split("+-o ")
            .any(|node| node.contains(r#""Bytes (Read)""#) && node.contains(r#""Bytes (Write)""#));
        assert_eq!(sampler.read(Some(Counter::Disk)).disk, None);
        std::thread::sleep(Duration::from_millis(50));
        let disk = sampler.read(Some(Counter::Disk)).disk;
        assert_eq!(disk.is_some(), available);
        if let Some(disk) = disk {
            assert!(disk.read >= 0.0 && disk.written >= 0.0);
        }
        let facts = sampler.facts();
        let volume = facts.volume.unwrap();
        assert!(volume.free > 0 && volume.free < volume.total);
        assert!(facts.load.is_some() && facts.booted_at.is_some());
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
    fn phần_trăm_áp_lực_bộ_nhớ_đọc_được_trên_máy_thật() {
        assert!(pressure_percent().unwrap() <= 100);
    }

    #[test]
    fn các_phần_bộ_nhớ_đọc_từ_máy_cộng_lại_bằng_phần_đang_dùng() {
        let mut sampler = Sampler::new().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let sample = sampler.read(None);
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
