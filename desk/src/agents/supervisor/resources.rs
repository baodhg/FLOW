use super::AgentSupervisor;
use libproc::bsd_info::BSDInfo;
use libproc::pid_rusage::{RUsageInfoV0, pidrusage};
use libproc::proc_pid::pidinfo;
use libproc::processes::{ProcFilter, pids_by_type};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use sysctl::{Ctl, Sysctl};

const MAX_PROCESSES: usize = 128;
const FRESH: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy)]
pub struct AgentResources {
    pub sampled_at: Instant,
    pub processes: usize,
    pub incomplete: usize,
    pub footprint_bytes: u64,
    pub cpu_percent: Option<f64>,
    pub sustained_cpu: bool,
    pub sustained_memory: bool,
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeActivity {
    Computing,
    BusyWithoutProgress,
    RecentActivity,
    Quiet,
    WaitingForInput,
    TurnDone,
    StallSuspected,
    OutputClosed,
    Unknown,
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct RuntimeDiagnosis {
    pub activity: RuntimeActivity,
    pub sustained_cpu: Option<bool>,
    pub sustained_memory: bool,
}

impl AgentResources {
    fn fresh(self) -> bool {
        self.sampled_at.elapsed() <= FRESH
    }

    pub(super) fn diagnose(self, health: &super::AgentHealth) -> Option<RuntimeDiagnosis> {
        use super::{HealthStatus, IDLE_AFTER};
        if !self.fresh() || self.incomplete != 0 || self.processes == 0 {
            return None;
        }
        let cpu = self.cpu_percent.map(|_| self.sustained_cpu);
        let recent = [health.quiet_seconds, health.hook_age_seconds]
            .into_iter()
            .flatten()
            .any(|age| age < IDLE_AFTER.as_secs());
        let activity = match health.status {
            HealthStatus::WaitingForInput => RuntimeActivity::WaitingForInput,
            HealthStatus::TurnDone => RuntimeActivity::TurnDone,
            HealthStatus::StallSuspected => RuntimeActivity::StallSuspected,
            HealthStatus::OutputClosed => RuntimeActivity::OutputClosed,
            HealthStatus::Unknown => RuntimeActivity::Unknown,
            _ if recent && cpu == Some(true) => RuntimeActivity::Computing,
            _ if recent => RuntimeActivity::RecentActivity,
            _ if health.quiet_seconds.is_none()
                || (health.status == HealthStatus::Working
                    && health.hook_age_seconds.is_none()) =>
            {
                RuntimeActivity::Unknown
            }
            _ if cpu == Some(true) => RuntimeActivity::BusyWithoutProgress,
            _ => RuntimeActivity::Quiet,
        };
        Some(RuntimeDiagnosis {
            activity,
            sustained_cpu: cpu,
            sustained_memory: self.sustained_memory,
        })
    }
}

#[derive(Default)]
struct Tree {
    ticks: HashMap<(u32, u64), u64>,
    bytes: u64,
    incomplete: usize,
}

fn tree(root: u32) -> Tree {
    sample_tree(
        root,
        |pid| {
            let info = pidrusage::<RUsageInfoV0>(pid as i32).ok()?;
            Some((
                info.ri_proc_start_abstime,
                info.ri_user_time.saturating_add(info.ri_system_time),
                info.ri_phys_footprint,
            ))
        },
        |pid| pidinfo::<BSDInfo>(pid as i32, 0).ok().map(|b| b.pbi_ppid),
        |pid| {
            nix::errno::Errno::clear();
            pids_by_type(ProcFilter::ByParentProcess { ppid: pid }).ok()
        },
    )
}

fn sample_tree(
    root: u32,
    mut usage: impl FnMut(u32) -> Option<(u64, u64, u64)>,
    parent_pid: impl Fn(u32) -> Option<u32>,
    children_of: impl Fn(u32) -> Option<Vec<u32>>,
) -> Tree {
    let mut tree = Tree::default();
    let mut seen = HashSet::from([root]);
    let mut pending = vec![(root, None)];
    while let Some((pid, parent)) = pending.pop() {
        let Some((started, ticks, bytes)) = usage(pid) else {
            tree.incomplete += 1;
            continue;
        };
        if let Some((ppid, start)) = parent
            && (started < start
                || parent_pid(pid) != Some(ppid)
                || usage(pid).map(|reading| reading.0) != Some(started)
                || usage(ppid).map(|reading| reading.0) != Some(start))
        {
            tree.incomplete += 1;
            continue;
        }
        let key = (pid, started);
        tree.ticks.insert(key, ticks);
        tree.bytes = tree.bytes.saturating_add(bytes);
        let Some(children) = children_of(pid) else {
            tree.incomplete += 1;
            continue;
        };
        for child in children {
            if seen.len() >= MAX_PROCESSES || !seen.insert(child) {
                tree.incomplete += 1;
            } else {
                pending.push((child, Some(key)));
            }
        }
    }
    tree
}

#[derive(Default)]
struct History {
    previous: Option<(Instant, Tree)>,
    cpu: u8,
    memory: u8,
}

impl History {
    fn record(&mut self, now: Instant, current: Tree, hz: Option<f64>) -> AgentResources {
        let previous = self
            .previous
            .take()
            .filter(|(at, _)| now.duration_since(*at) <= FRESH);
        if previous.is_none() {
            self.cpu = 0;
            self.memory = 0;
        }
        let cpu_percent = previous.and_then(|(at, last)| {
            let seconds = now.duration_since(at).as_secs_f64();
            if seconds == 0.0
                || current.incomplete != 0
                || last.incomplete != 0
                || current.ticks.is_empty()
                || current.ticks.len() != last.ticks.len()
            {
                return None;
            }
            let elapsed = current.ticks.iter().try_fold(0u64, |sum, (key, ticks)| {
                sum.checked_add(ticks.checked_sub(*last.ticks.get(key)?)?)
            })?;
            Some(100.0 * elapsed as f64 / hz? / seconds)
        });
        self.cpu = if cpu_percent.is_some_and(|cpu| cpu >= 90.0) {
            self.cpu.saturating_add(1)
        } else {
            0
        };
        self.memory = if current.incomplete == 0 && current.bytes >= 1 << 30 {
            self.memory.saturating_add(1)
        } else {
            0
        };
        let result = AgentResources {
            sampled_at: now,
            processes: current.ticks.len(),
            incomplete: current.incomplete,
            footprint_bytes: current.bytes,
            cpu_percent,
            sustained_cpu: self.cpu >= 3,
            sustained_memory: self.memory >= 3,
        };
        self.previous = Some((now, current));
        result
    }
}

#[derive(Default)]
pub(crate) struct ResourceSampler {
    histories: HashMap<u64, History>,
    frequency: Option<f64>,
}

impl ResourceSampler {
    pub(crate) fn update(&mut self, supervisor: &AgentSupervisor) {
        let terminals: Vec<_> = supervisor
            .sessions()
            .iter()
            .filter_map(|(&id, s)| Some((id, s.terminal.clone()?)))
            .collect();
        let mut previous = std::mem::take(&mut self.histories);
        for (id, terminal) in terminals {
            if !matches!(terminal.try_exit_status(), Ok(None)) {
                continue;
            }
            let Ok(pid) = terminal.process_id() else {
                continue;
            };
            if self.frequency.is_none() {
                self.frequency = Ctl::new("hw.tbfrequency")
                    .and_then(|ctl| ctl.value_string())
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|hz| *hz > 0)
                    .map(|hz| hz as f64);
            }
            let current = tree(pid);
            if !matches!(terminal.try_exit_status(), Ok(None)) {
                continue;
            }
            let mut history = previous.remove(&id).unwrap_or_default();
            let sample = history.record(Instant::now(), current, self.frequency);
            if let Some(session) = supervisor.sessions().get_mut(&id) {
                session.resources = Some(sample);
                self.histories.insert(id, history);
            }
        }
    }

    pub(super) fn processes(&self, id: u64) -> Vec<u32> {
        let last = self.histories.get(&id).and_then(|h| h.previous.as_ref());
        let mut found: Vec<_> = last
            .into_iter()
            .flat_map(|(_, tree)| tree.ticks.keys())
            .map(|(pid, started)| (*started, *pid))
            .collect();
        found.sort_unstable();
        found.into_iter().map(|(_, pid)| pid).collect()
    }
}

impl AgentSupervisor {
    pub fn resources(&self, id: u64) -> Option<AgentResources> {
        let (sample, terminal) = {
            let sessions = self.sessions();
            let session = sessions.get(&id)?;
            (session.resources?, session.terminal.clone()?)
        };
        (sample.fresh() && matches!(terminal.try_exit_status(), Ok(None))).then_some(sample)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_launch::AgentDefinition;
    use std::path::Path;

    fn sample(start: u64, ticks: u64) -> Tree {
        Tree {
            ticks: HashMap::from([((10, start), ticks)]),
            bytes: 1 << 30,
            incomplete: 0,
        }
    }

    #[test]
    fn bỏ_nhánh_khi_pid_cha_hoặc_con_đổi_trong_lúc_đo() {
        use std::cell::Cell;
        for changed in [2, 3] {
            let replaced = Cell::new(false);
            let tree = sample_tree(
                1,
                |pid| {
                    let start = if pid == changed && replaced.get() {
                        9
                    } else {
                        pid as u64
                    };
                    Some((start, 10, 100))
                },
                |pid| {
                    if pid == 3 {
                        replaced.set(true);
                    }
                    Some(pid - 1)
                },
                |pid| Some(if pid < 3 { vec![pid + 1] } else { vec![] }),
            );
            assert_eq!(tree.incomplete, 1);
            assert_eq!(tree.bytes, 200);
            assert_eq!(tree.ticks.len(), 2);
        }
    }

    #[test]
    fn chưa_đủ_mẫu_cpu_và_mốc_tám_giây_không_suy_diễn_tiến_độ() {
        let mut health = super::super::AgentHealth {
            runtime: None,
            status: super::super::HealthStatus::Working,
            sample_count: 0,
            stall_after_seconds: 120,
            quiet_seconds: Some(8),
            hook_age_seconds: Some(7),
        };
        let mut sample = AgentResources {
            sampled_at: Instant::now(),
            processes: 1,
            incomplete: 0,
            cpu_percent: None,
            footprint_bytes: 1 << 30,
            sustained_memory: true,
            sustained_cpu: false,
        };
        let result = sample.diagnose(&health).unwrap();
        assert_eq!(result.sustained_cpu, None);
        assert!(result.sustained_memory);
        assert!(matches!(result.activity, RuntimeActivity::RecentActivity));
        sample.sustained_cpu = true;
        sample.cpu_percent = Some(100.0);
        health.hook_age_seconds = Some(8);
        assert!(matches!(
            sample.diagnose(&health).unwrap().activity,
            RuntimeActivity::BusyWithoutProgress
        ));
        health.hook_age_seconds = None;
        assert!(matches!(
            sample.diagnose(&health).unwrap().activity,
            RuntimeActivity::Unknown
        ));
    }

    #[test]
    fn thay_đổi_cây_hoặc_dùng_lại_pid_thì_chờ_mẫu_cpu_mới() {
        let mut history = History::default();
        let now = Instant::now();
        let mut initial = sample(1, 100);
        initial.ticks.insert((11, 2), 80);
        history.record(now, initial, Some(100.0));
        for (second, start) in [(1, 1), (2, 3)] {
            let result = history.record(
                now + Duration::from_secs(second),
                sample(start, 100 + 100 * second),
                Some(100.0),
            );
            assert_eq!(result.cpu_percent, None);
        }
    }

    #[test]
    fn cảnh_báo_cần_ba_mẫu_liên_tiếp_và_xóa_khi_mẫu_thiếu_hoặc_cũ() {
        let mut history = History::default();
        let now = Instant::now();
        for second in 0..4 {
            let result = history.record(
                now + Duration::from_secs(second),
                sample(1, 100 * second),
                Some(100.0),
            );
            assert_eq!(result.sustained_cpu, second >= 3);
            assert_eq!(result.sustained_memory, second >= 2);
        }
        let mut partial = sample(1, 400);
        partial.incomplete = 1;
        let result = history.record(now + Duration::from_secs(4), partial, Some(100.0));
        assert!(!result.sustained_cpu && !result.sustained_memory);
        assert_eq!(result.cpu_percent, None);
        history.record(now + Duration::from_secs(5), sample(1, 500), Some(100.0));
        history.record(now + Duration::from_secs(6), sample(1, 600), Some(100.0));
        let stale = history.record(now + Duration::from_secs(15), sample(1, 1500), Some(100.0));
        assert_eq!(stale.cpu_percent, None);
        assert!(!stale.sustained_memory);
    }
    #[test]
    #[ignore = "measures eight independent PTY process trees on macOS"]
    fn đo_chi_phí_tám_cây_và_kiểm_tra_cách_ly_khi_dừng() {
        let root = tempfile::tempdir().unwrap();
        let pty = std::sync::Arc::new(flow_terminal::Supervisor::new(16384));
        let supervisor = AgentSupervisor::with_hook_state(pty.clone(), root.path().join("events"));
        let mut ids = Vec::new();
        for i in 0..8 {
            let agent = AgentDefinition {
                arguments: vec!["-c".into(), "sleep 30 & echo READY; wait".into()],
                enabled: true,
                ..AgentDefinition::new("fixture", Path::new("/bin/sh"), "local")
            };
            let id = supervisor
                .start(&agent, format!("test/{i}"), root.path())
                .unwrap();
            pty.terminal(id)
                .unwrap()
                .read_until(b"READY", Duration::from_secs(5))
                .unwrap();
            ids.push(id);
        }
        let mut sampler = ResourceSampler::default();
        let mut times = Vec::new();
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(100));
            let start = Instant::now();
            sampler.update(&supervisor);
            times.push(start.elapsed());
            for id in &ids {
                let usage = supervisor.resources(*id).unwrap();
                assert_eq!(usage.processes, 2);
                assert_eq!(usage.incomplete, 0);
            }
        }
        times.sort_unstable();
        eprintln!("eight trees p50={:?} p95={:?}", times[9], times[18]);
        supervisor.stop(ids[0]).unwrap();
        sampler.update(&supervisor);
        assert_eq!(sampler.histories.len(), 7);
        assert!(supervisor.resources(ids[0]).is_none());
        assert!(
            ids[1..]
                .iter()
                .all(|id| supervisor.resources(*id).is_some())
        );
        supervisor.stop_all();
        sampler.update(&supervisor);
        assert!(sampler.histories.is_empty());
        for id in ids {
            supervisor.forget(id).unwrap();
        }
    }

    #[test]
    fn đo_cả_tiến_trình_con_và_dừng_báo_khi_đóng_phiên() {
        let root = tempfile::tempdir().unwrap();
        let pty = std::sync::Arc::new(flow_terminal::Supervisor::new(16384));
        let supervisor = AgentSupervisor::with_hook_state(pty.clone(), root.path().join("events"));
        let agent = AgentDefinition {
            arguments: vec![
                "-c".into(),
                "sleep 30 & echo READY; while :; do :; done".into(),
            ],
            enabled: true,
            ..AgentDefinition::new("fixture", Path::new("/bin/sh"), "local")
        };
        let id = supervisor
            .start(&agent, "test".into(), root.path())
            .unwrap();
        pty.terminal(id)
            .unwrap()
            .read_until(b"READY", Duration::from_secs(5))
            .unwrap();
        let mut sampler = ResourceSampler::default();
        let mut samples = Vec::new();
        for _ in 0..4 {
            std::thread::sleep(Duration::from_millis(200));
            let start = Instant::now();
            sampler.update(&supervisor);
            samples.push(supervisor.resources(id).unwrap());
            eprintln!("elapsed={:?} usage={:?}", start.elapsed(), samples.last());
        }
        supervisor.stop(id).unwrap();
        assert!(supervisor.resources(id).is_none());
        supervisor.forget(id).unwrap();
        assert!(supervisor.resources(id).is_none());
        let last = samples.last().unwrap();
        assert!(last.processes >= 2);
        assert!(last.footprint_bytes > 0);
        assert_eq!(last.incomplete, 0);
        assert!(samples[0].cpu_percent.is_none());
        assert!(last.cpu_percent.is_some_and(|cpu| cpu > 0.0 && cpu < 150.0));
    }
}
