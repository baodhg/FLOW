use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use libproc::pid_rusage::{RUsageInfoV2, pidrusage};
use rustix::io::Errno;
use rustix::process::{Pid, test_kill_process};
use serde::{Deserialize, Serialize};

use crate::monitor::Rates;
use crate::process;

const MAX_APPS: usize = 20;
const MAX_MEMBERS: usize = 6;
const TIME_LIMIT: Duration = Duration::from_secs(10);
const OWN_PROGRAMS: [&str; 2] = ["flow-local", "flow-desk"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    Cpu,
    Memory,
    Disk,
    Network,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppUsage {
    pub name: String,
    pub processes: usize,
    pub value: f64,
    pub rates: Option<Rates>,
    pub members: Vec<AppProcess>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppProcess {
    pub name: String,
    pub pid: u32,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppList {
    pub apps: Vec<AppUsage>,
    pub total: usize,
    pub unreadable: usize,
    pub measuring: bool,
}

struct Process {
    parent: u32,
    cpu: f64,
    command: String,
}

type Processes = BTreeMap<u32, Process>;
type Transfers = HashMap<u32, (u64, u64)>;

#[derive(Default)]
pub struct AppReader {
    network: Option<(Instant, Transfers)>,
    disk: Option<(Instant, Transfers)>,
}

impl AppReader {
    pub fn read(&mut self, metric: Metric) -> Result<AppList> {
        let processes = parse_processes(&output("/bin/ps", &["-axo", "pid=,ppid=,pcpu=,comm="])?);
        if processes.is_empty() {
            bail!("ps returned no processes");
        }
        match metric {
            Metric::Cpu => {
                let values = processes.iter().map(|(pid, row)| (*pid, row.cpu)).collect();
                Ok(group(&processes, &values))
            }
            Metric::Memory => {
                let values =
                    parse_memory(&output("/usr/bin/top", &["-l", "1", "-stats", "pid,mem"])?);
                if values.is_empty() {
                    bail!("top returned no process memory");
                }
                Ok(group(&processes, &values))
            }
            Metric::Disk => {
                let transfers: Transfers = processes
                    .keys()
                    .filter_map(|pid| {
                        let used = pidrusage::<RUsageInfoV2>(i32::try_from(*pid).ok()?).ok()?;
                        Some((
                            *pid,
                            (used.ri_diskio_bytesread, used.ri_diskio_byteswritten),
                        ))
                    })
                    .collect();
                let unreadable = processes
                    .keys()
                    .filter(|pid| !transfers.contains_key(pid) && is_running(**pid))
                    .count();
                Ok(AppList {
                    unreadable,
                    ..rates(&mut self.disk, &processes, Instant::now(), transfers)
                })
            }
            Metric::Network => {
                let transfers = parse_transfers(&output(
                    "/usr/bin/nettop",
                    &[
                        "-P",
                        "-L",
                        "1",
                        "-n",
                        "-x",
                        "-t",
                        "external",
                        "-J",
                        "bytes_in,bytes_out",
                    ],
                )?);
                Ok(rates(
                    &mut self.network,
                    &processes,
                    Instant::now(),
                    transfers,
                ))
            }
        }
    }
}

fn is_running(pid: u32) -> bool {
    let pid = i32::try_from(pid).ok().and_then(Pid::from_raw);
    pid.is_some_and(|pid| test_kill_process(pid) != Err(Errno::SRCH))
}

fn rates(
    last: &mut Option<(Instant, Transfers)>,
    processes: &Processes,
    now: Instant,
    transfers: Transfers,
) -> AppList {
    let Some((before, previous)) = last.replace((now, transfers.clone())) else {
        return AppList {
            apps: Vec::new(),
            total: 0,
            unreadable: 0,
            measuring: true,
        };
    };
    let seconds = now.duration_since(before).as_secs_f64();
    let mut rates: HashMap<String, Rates> = HashMap::new();
    let mut values = HashMap::new();
    for (pid, (received, sent)) in transfers {
        let Some(last) = previous.get(&pid) else {
            continue;
        };
        let (Some(received), Some(sent)) = (received.checked_sub(last.0), sent.checked_sub(last.1))
        else {
            continue;
        };
        if received + sent == 0 || seconds == 0.0 {
            continue;
        }
        let (received, sent) = (received as f64 / seconds, sent as f64 / seconds);
        if let Some(name) = app_name(processes, pid) {
            let total = rates.entry(name).or_insert(Rates {
                received: 0.0,
                sent: 0.0,
            });
            total.received += received;
            total.sent += sent;
            values.insert(pid, received + sent);
        }
    }
    let mut list = group(processes, &values);
    for app in &mut list.apps {
        app.rates = rates.get(&app.name).copied();
    }
    list
}

fn output(program: &str, args: &[&str]) -> Result<String> {
    let finished = process::run(Path::new(program), args, Path::new("/"), TIME_LIMIT)?;
    if !finished.success {
        bail!("{program} failed: {}", finished.stderr.trim());
    }
    Ok(finished.stdout)
}

fn group(processes: &Processes, values: &HashMap<u32, f64>) -> AppList {
    let mut apps: BTreeMap<String, AppUsage> = BTreeMap::new();
    for (pid, value) in values {
        let (Some(name), Some(process)) = (app_name(processes, *pid), processes.get(pid)) else {
            continue;
        };
        let app = apps.entry(name.clone()).or_insert_with(|| AppUsage {
            name,
            processes: 0,
            value: 0.0,
            rates: None,
            members: Vec::new(),
        });
        app.processes += 1;
        app.value += value;
        app.members.push(AppProcess {
            name: program_name(&process.command).to_owned(),
            pid: *pid,
            value: *value,
        });
    }
    let mut apps: Vec<AppUsage> = apps.into_values().collect();
    let total = apps.len();
    apps.sort_by(|a, b| b.value.total_cmp(&a.value));
    apps.truncate(MAX_APPS);
    for app in &mut apps {
        app.members
            .sort_by(|a, b| b.value.total_cmp(&a.value).then(a.pid.cmp(&b.pid)));
        app.members.truncate(MAX_MEMBERS);
    }
    AppList {
        apps,
        total,
        unreadable: 0,
        measuring: false,
    }
}

fn app_name(processes: &Processes, pid: u32) -> Option<String> {
    let process = processes.get(&pid)?;
    let program = program_name(&process.command);
    let parent = processes
        .get(&process.parent)
        .map(|parent| program_name(&parent.command));
    let is_own = OWN_PROGRAMS.contains(&program)
        || (program == "llama-server" && parent.is_some_and(|name| OWN_PROGRAMS.contains(&name)));
    if is_own {
        return Some("FLOW".into());
    }
    let bundle = process
        .command
        .split('/')
        .find_map(|part| part.strip_suffix(".app"));
    Some(bundle.unwrap_or(program).to_owned())
}

fn program_name(command: &str) -> &str {
    let mut parts = command.rsplit('/');
    let program = parts.next().unwrap_or(command);
    let program = program
        .strip_prefix('(')
        .and_then(|name| name.strip_suffix(')'))
        .unwrap_or(program);
    let is_version = program.starts_with(|c: char| c.is_ascii_digit())
        && program.chars().all(|c| c.is_ascii_digit() || c == '.');
    if is_version && parts.next() == Some("versions") {
        return parts.next().unwrap_or(program);
    }
    program
}

fn parse_processes(listing: &str) -> Processes {
    listing
        .lines()
        .filter_map(|line| {
            let (pid, rest) = line.trim_start().split_once(' ')?;
            let (parent, rest) = rest.trim_start().split_once(' ')?;
            let (cpu, command) = rest.trim_start().split_once(' ')?;
            Some((
                pid.parse().ok()?,
                Process {
                    parent: parent.parse().ok()?,
                    cpu: cpu.replace(',', ".").parse().ok()?,
                    command: command.trim().to_owned(),
                },
            ))
        })
        .collect()
}

fn parse_memory(listing: &str) -> HashMap<u32, f64> {
    listing
        .lines()
        .skip_while(|line| !line.starts_with("PID"))
        .skip(1)
        .filter_map(|line| {
            let mut columns = line.split_whitespace();
            let pid = columns.next()?.trim_end_matches('*').parse().ok()?;
            Some((pid, parse_size(columns.next()?)?))
        })
        .collect()
}

fn parse_size(text: &str) -> Option<f64> {
    let text = text.trim_end_matches(['+', '-']);
    let unit = match text.chars().last()? {
        'B' => 1.0,
        'K' => 1024.0,
        'M' => 1024.0_f64.powi(2),
        'G' => 1024.0_f64.powi(3),
        _ => return None,
    };
    let number: f64 = text[..text.len() - 1].parse().ok()?;
    Some(number * unit)
}

fn parse_transfers(listing: &str) -> Transfers {
    listing
        .lines()
        .filter_map(|line| {
            let mut columns = line.rsplitn(4, ',');
            columns.next()?;
            let sent = columns.next()?.parse().ok()?;
            let received = columns.next()?.parse().ok()?;
            let (_, pid) = columns.next()?.rsplit_once('.')?;
            Some((pid.parse().ok()?, (received, sent)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "    1     0   0.5 /sbin/launchd\n\
        10     1  12,5 /Applications/Orca.app/Contents/MacOS/Orca\n\
        11    10   2.0 /Applications/Orca.app/Contents/Frameworks/Orca Helper (Renderer).app/Contents/MacOS/Orca Helper (Renderer)\n\
        20     1  40.0 /opt/homebrew/bin/flow-local\n\
        21    20  10.0 /opt/homebrew/bin/llama-server\n\
        22     1   5.0 /opt/homebrew/bin/llama-server\n\
        23     1   3.0 (llama-server)\n\
        30     1   1.0 /Users/me/.local/share/claude/versions/2.1.355\n";

    fn named(list: &AppList) -> Vec<(&str, usize, f64)> {
        list.apps
            .iter()
            .map(|app| (app.name.as_str(), app.processes, app.value))
            .collect()
    }

    #[test]
    fn gộp_tiến_trình_theo_ứng_dụng_ngoài_cùng_và_đếm_tổng() {
        let processes = parse_processes(LISTING);
        let values = processes.iter().map(|(pid, row)| (*pid, row.cpu)).collect();
        let list = group(&processes, &values);
        assert_eq!(
            named(&list),
            [
                ("FLOW", 2, 50.0),
                ("Orca", 2, 14.5),
                ("llama-server", 2, 8.0),
                ("claude", 1, 1.0),
                ("launchd", 1, 0.5),
            ]
        );
        assert_eq!(list.total, 5);
        assert_eq!(list.apps[1].members[1].name, "Orca Helper (Renderer)");
    }

    #[test]
    fn danh_sách_bị_cắt_vẫn_nêu_tổng_số_ứng_dụng() {
        let listing: String = (1..=30)
            .map(|pid| format!("{pid} 0 1.0 /bin/tool{pid}\n"))
            .collect();
        let processes = parse_processes(&listing);
        let values = processes.iter().map(|(pid, row)| (*pid, row.cpu)).collect();
        let list = group(&processes, &values);
        assert_eq!((list.apps.len(), list.total), (MAX_APPS, 30));
    }

    #[test]
    fn đọc_bộ_nhớ_của_top_với_mọi_đơn_vị() {
        let listing = "Processes: 3 total\n\nPID    MEM\n20*    9241M-\n21     5472K+\n22     2G\n23     N/A\n";
        let memory = parse_memory(listing);
        assert_eq!(memory[&20], 9241.0 * 1024.0 * 1024.0);
        assert_eq!(memory[&21], 5472.0 * 1024.0);
        assert_eq!(memory[&22], 2.0 * 1024.0_f64.powi(3));
        assert!(!memory.contains_key(&23));
    }

    #[test]
    fn mạng_theo_ứng_dụng_cần_hai_lần_đọc_và_bỏ_bộ_đếm_bị_đặt_lại() {
        let processes = parse_processes(LISTING);
        let start = Instant::now();
        let mut last = None;
        let first = parse_transfers(
            ",bytes_in,bytes_out,\nOrca.10,100,50,\nOrca Helper.11,0,0,\n2.1.355.30,900,900,\n",
        );
        assert!(rates(&mut last, &processes, start, first).measuring);
        let second = parse_transfers(
            ",bytes_in,bytes_out,\nOrca.10,300,50,\nOrca Helper.11,0,20,\n2.1.355.30,5,5,\n",
        );
        let list = rates(
            &mut last,
            &processes,
            start + Duration::from_secs(2),
            second,
        );
        assert_eq!(named(&list), [("Orca", 2, 110.0)]);
        assert_eq!(
            list.apps[0].rates,
            Some(Rates {
                received: 100.0,
                sent: 10.0
            })
        );
    }

    #[test]
    fn đọc_được_cả_bốn_chỉ_số_trên_máy_thật() {
        let mut reader = AppReader::default();
        for metric in [Metric::Cpu, Metric::Memory] {
            assert!(!reader.read(metric).unwrap().apps.is_empty());
        }
        for metric in [Metric::Disk, Metric::Network] {
            assert!(reader.read(metric).unwrap().measuring);
        }
        assert!(!reader.read(Metric::Disk).unwrap().measuring);
    }

    #[test]
    fn tiến_trình_đã_thoát_không_bị_tính_là_macos_không_cho_đọc() {
        let mut child = std::process::Command::new("/usr/bin/true").spawn().unwrap();
        let ended = child.id();
        child.wait().unwrap();
        assert!(!is_running(ended));
        assert!(is_running(std::process::id()));
        assert!(is_running(1));
    }
}
