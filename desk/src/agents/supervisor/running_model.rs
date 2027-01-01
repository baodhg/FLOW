use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use flow_local::agent_protocol::is_session_id;
use flow_local::running_model::{
    ChosenEffort, MAX_LINE_BYTES, ModelRecord, RecordKind, RunningModel,
};
use flow_local::transcripts::{Source, TranscriptFile, read_start};
use libproc::bsd_info::BSDInfo;
use libproc::file_info::{ListFDs, PIDFDInfo, PIDFDInfoFlavor, ProcFDType, pidfdinfo};
use libproc::proc_pid::{listpidinfo, pidinfo};
use serde_json::Value;

use super::history::CachedPolicy;
use super::{AgentSupervisor, Profile, ResourceSampler};
use crate::agent_launch::{Family, Origin, Selection};

const TICK_BYTES: u64 = 8 * 1024 * 1024;
const TURN_BYTES: u64 = 2 * MAX_LINE_BYTES;
const MAX_SESSION_FILE: u64 = 64 * 1024;
const PROJECT_ENTRIES_PER_TURN: usize = 256;
const DISCOVERY_LIMIT: usize = 1_280;
const MAX_PROJECT_SCANS: usize = DISCOVERY_LIMIT / PROJECT_ENTRIES_PER_TURN;
const SPARE_FILES: usize = 32;
const VNODE_BYTES: usize = 176;
const PATH_BYTES: usize = 1024;

type Reading<T> = Result<T, String>;

#[derive(Default)]
pub(crate) struct ModelSync {
    followed: HashMap<u64, Followed>,
    tick: u64,
    #[cfg(test)]
    discovery_used: (usize, usize, usize),
}

enum Observed {
    InUse(RunningModel),
    Unconfirmed,
}

enum Found {
    Same,
    Moved(PathBuf),
    Other(PathBuf),
    Unknown,
}

#[derive(Default)]
struct Followed {
    record: Option<ModelRecord>,
    is_named_by_process: bool,
    is_subagent: HashMap<PathBuf, bool>,
    taken: u64,
    last_turn: u64,
    last_discovery_turn: u64,
    project_scan: Option<ProjectScan>,
}

struct ProjectScan {
    projects: PathBuf,
    name: String,
    entries: fs::ReadDir,
}

struct DiscoveryBudget {
    entries: usize,
    probes: usize,
    opens: usize,
    active: usize,
    settled: usize,
}

impl DiscoveryBudget {
    fn used(&self) -> (usize, usize, usize) {
        (
            DISCOVERY_LIMIT - self.entries,
            DISCOVERY_LIMIT - self.probes,
            DISCOVERY_LIMIT - self.opens,
        )
    }

    fn spare_probes(&self) -> usize {
        self.probes.saturating_sub(self.settled)
    }
}

struct Subject {
    kind: RecordKind,
    config_folder: Option<PathBuf>,
    known_id: Option<String>,
    started: SystemTime,
    launch_effort: Option<String>,
}

fn kind_of(family: Family) -> Option<RecordKind> {
    match family {
        Family::Claude => Some(RecordKind::Claude),
        Family::Codex => Some(RecordKind::Codex),
        Family::Agy => Some(RecordKind::Antigravity),
        _ => None,
    }
}

impl ModelSync {
    pub(crate) fn update(&mut self, supervisor: &AgentSupervisor, resources: &ResourceSampler) {
        let subjects: Vec<_> = supervisor
            .sessions()
            .iter()
            .filter_map(|(&id, session)| {
                let subject = Subject {
                    kind: kind_of(session.family?)?,
                    config_folder: session.config_folder.clone(),
                    known_id: session.last_live_id.clone(),
                    started: session.started,
                    launch_effort: session
                        .selection
                        .effort
                        .clone()
                        .filter(|_| session.selection.effort_origin == Origin::Requested),
                };
                Some((id, subject))
            })
            .collect();
        let subjects: Vec<_> = subjects
            .into_iter()
            .map(|(id, subject)| (id, subject, resources.processes(id)))
            .filter(|(_, _, processes)| !processes.is_empty())
            .collect();
        for (id, reading) in self.read(subjects) {
            supervisor.set_running_model(id, reading);
        }
    }

    fn read(&mut self, subjects: Vec<(u64, Subject, Vec<u32>)>) -> Vec<(u64, Reading<Observed>)> {
        let mut previous = std::mem::take(&mut self.followed);
        let mut waiting: Vec<_> = subjects
            .into_iter()
            .map(|(id, subject, processes)| {
                let followed = previous.remove(&id).unwrap_or_default();
                (id, subject, processes, followed)
            })
            .collect();
        drop(previous);
        self.tick += 1;
        let mut discovery = DiscoveryBudget {
            entries: DISCOVERY_LIMIT,
            probes: DISCOVERY_LIMIT,
            opens: DISCOVERY_LIMIT,
            active: waiting
                .iter()
                .filter(|(_, _, _, state)| state.project_scan.is_some())
                .count(),
            settled: waiting
                .iter()
                .filter(|(_, _, _, state)| state.record.is_some())
                .count(),
        };
        waiting.sort_by_key(|(id, _, _, followed)| (followed.last_discovery_turn, *id));
        let mut located: Vec<_> = waiting
            .into_iter()
            .map(|(id, subject, processes, mut followed)| {
                let before = discovery.used();
                let found = followed.find_record(&subject, &processes, &mut discovery);
                if discovery.used() != before {
                    followed.last_discovery_turn = self.tick;
                }
                (id, subject, followed, found)
            })
            .collect();
        #[cfg(test)]
        {
            self.discovery_used = discovery.used();
        }
        located.sort_by_key(|(id, _, followed, _)| (followed.last_turn, *id));
        let mut left = TICK_BYTES;
        let mut readings = Vec::new();
        for (sessions, (id, subject, mut followed, found)) in
            (1..=located.len() as u64).rev().zip(located)
        {
            let limit = (left / sessions).max(TURN_BYTES).min(left);
            readings.push((id, followed.read(&subject, found, limit)));
            left -= followed.taken;
            if followed.taken > 0 && (limit >= TURN_BYTES || !followed.is_behind()) {
                followed.last_turn = self.tick;
            }
            self.followed.insert(id, followed);
        }
        readings
    }
}

impl Followed {
    fn find_record(
        &mut self,
        subject: &Subject,
        processes: &[u32],
        budget: &mut DiscoveryBudget,
    ) -> Reading<Found> {
        budget.active -= usize::from(self.project_scan.is_some());
        budget.settled -= usize::from(self.record.is_some());
        let found = match subject.kind {
            RecordKind::Claude => self.claude_record(subject, processes, budget),
            RecordKind::Codex => {
                self.project_scan = None;
                let open = self.codex_record(processes);
                Ok(self.found(open))
            }
            RecordKind::Antigravity => {
                self.project_scan = None;
                Ok(self.found(
                    processes
                        .iter()
                        .find_map(|pid| newest(open_files(*pid, is_antigravity_log))),
                ))
            }
        };
        budget.active += usize::from(self.project_scan.is_some());
        found
    }

    fn read(&mut self, subject: &Subject, found: Reading<Found>, limit: u64) -> Reading<Observed> {
        self.taken = 0;
        let found = found?;
        let chosen_effort = || match &self.record {
            Some(record) => record.chosen_effort().cloned(),
            None => subject.launch_effort.clone().map(ChosenEffort::requested),
        };
        let next = match found {
            Found::Same => None,
            Found::Moved(path) => Some((path, chosen_effort())),
            Found::Other(path) => Some((path, chosen_effort().filter(|_| self.record.is_none()))),
            Found::Unknown => return Ok(Observed::Unconfirmed),
        };
        if let Some((path, chosen_effort)) = next {
            self.record = Some(ModelRecord::new(
                subject.kind,
                path,
                subject.started,
                chosen_effort,
            ));
        }
        let Some(record) = &mut self.record else {
            return Ok(Observed::Unconfirmed);
        };
        let path = record.path().to_owned();
        let running = record.read(limit).map(Option::<&RunningModel>::cloned);
        self.taken = record.taken();
        match running {
            Ok(Some(running)) if !record.is_behind() => Ok(Observed::InUse(running)),
            Ok(_) => Ok(Observed::Unconfirmed),
            Err(error) => Err(format!(
                "cannot read the model from {}: {error}",
                path.display()
            )),
        }
    }

    fn is_behind(&self) -> bool {
        self.record.as_ref().is_some_and(ModelRecord::is_behind)
    }

    fn found(&self, open: Option<PathBuf>) -> Found {
        match open {
            Some(path) if self.path() == Some(&path) => Found::Same,
            Some(path) => Found::Other(path),
            None => Found::Unknown,
        }
    }

    fn path(&self) -> Option<&Path> {
        self.record.as_ref().map(ModelRecord::path)
    }

    fn claude_record(
        &mut self,
        subject: &Subject,
        processes: &[u32],
        budget: &mut DiscoveryBudget,
    ) -> Reading<Found> {
        let mut scan = self.project_scan.take();
        let Some(folder) = &subject.config_folder else {
            return Ok(Found::Unknown);
        };
        let mut id = None;
        for pid in processes {
            id = claude_session(folder, *pid)?;
            if id.is_some() {
                self.is_named_by_process = true;
                break;
            }
        }
        let reported = subject.known_id.as_ref();
        let id = id.or_else(|| reported.filter(|_| !self.is_named_by_process).cloned());
        let Some(id) = id else {
            return Ok(Found::Unknown);
        };
        let found = claude_record_of(folder, &id, self.path(), &mut scan, budget)?;
        self.project_scan = scan;
        Ok(found)
    }

    fn codex_record(&mut self, processes: &[u32]) -> Option<PathBuf> {
        processes.iter().find_map(|pid| {
            let mut files = open_files(*pid, is_codex_rollout);
            files.retain(|path| {
                !*self
                    .is_subagent
                    .entry(path.clone())
                    .or_insert_with(|| is_subagent(path))
            });
            newest(files)
        })
    }
}

fn is_codex_rollout(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("jsonl"))
        && Source::of_transcript(path) == Some(Source::Codex)
}

fn is_antigravity_log(path: &Path) -> bool {
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
    name.starts_with("cli-")
        && name.ends_with(".log")
        && path
            .parent()
            .is_some_and(|folder| folder.ends_with("antigravity-cli/log"))
}

fn is_subagent(path: &Path) -> bool {
    read_start(&TranscriptFile {
        source: Source::Codex,
        path: path.to_owned(),
        bytes: 0,
        modified: None,
    })
    .is_ok_and(|start| start.is_subagent)
}

fn newest(files: Vec<PathBuf>) -> Option<PathBuf> {
    files
        .into_iter()
        .max_by_key(|path| fs::metadata(path).and_then(|data| data.modified()).ok())
}

fn claude_record_of(
    folder: &Path,
    id: &str,
    current: Option<&Path>,
    scan: &mut Option<ProjectScan>,
    budget: &mut DiscoveryBudget,
) -> Reading<Found> {
    let name = format!("{id}.jsonl");
    let projects = folder.join("projects");
    let is_same = current.and_then(Path::file_name) == Some(OsStr::new(&name));
    if scan
        .as_ref()
        .is_some_and(|scan| scan.projects != projects || scan.name != name)
    {
        *scan = None;
    }
    let missing = if is_same { Found::Same } else { Found::Unknown };
    if is_same && scan.is_none() && budget.probes > 0 {
        budget.probes -= 1;
        if current.is_some_and(Path::is_file) {
            return Ok(Found::Same);
        }
    }
    if budget.entries == 0 || budget.spare_probes() == 0 {
        return Ok(missing);
    }
    if scan.is_none() {
        if budget.active >= MAX_PROJECT_SCANS || budget.opens == 0 {
            return Ok(missing);
        }
        budget.opens -= 1;
        let entries = match fs::read_dir(&projects) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(missing),
            Err(error) => return Err(format!("cannot read {}: {error}", projects.display())),
        };
        *scan = Some(ProjectScan {
            projects,
            name,
            entries,
        });
    }

    let Some(active) = scan.as_mut() else {
        return Ok(missing);
    };
    let limit = PROJECT_ENTRIES_PER_TURN
        .min(budget.entries)
        .min(budget.spare_probes());
    for _ in 0..limit {
        let Some(entry) = active.entries.next() else {
            *scan = None;
            return Ok(missing);
        };
        budget.entries -= 1;
        let entry =
            entry.map_err(|error| format!("cannot read {}: {error}", active.projects.display()))?;
        budget.probes -= 1;
        let path = entry.path().join(&active.name);
        if path.is_file() {
            *scan = None;
            return Ok(if is_same {
                Found::Moved(path)
            } else {
                Found::Other(path)
            });
        }
    }
    Ok(missing)
}

fn claude_session(folder: &Path, pid: u32) -> Reading<Option<String>> {
    let path = folder.join("sessions").join(format!("{pid}.json"));
    let mut text = String::new();
    match File::open(&path) {
        Ok(file) => file.take(MAX_SESSION_FILE).read_to_string(&mut text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => Err(error),
    }
    .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let Ok(session) = serde_json::from_str::<Value>(&text) else {
        return Ok(None);
    };
    Ok(session["sessionId"]
        .as_str()
        .filter(|id| session["pid"] == pid && is_session_id(id))
        .map(str::to_owned))
}

#[repr(C)]
struct OpenFile {
    vnode: [u8; VNODE_BYTES],
    path: [u8; PATH_BYTES],
}

impl Default for OpenFile {
    fn default() -> Self {
        Self {
            vnode: [0; VNODE_BYTES],
            path: [0; PATH_BYTES],
        }
    }
}

impl PIDFDInfo for OpenFile {
    fn flavor() -> PIDFDInfoFlavor {
        PIDFDInfoFlavor::VNodePathInfo
    }
}

fn open_files(pid: u32, wanted: fn(&Path) -> bool) -> Vec<PathBuf> {
    let pid = pid as i32;
    let Ok(process) = pidinfo::<BSDInfo>(pid, 0) else {
        return Vec::new();
    };
    let limit = process.pbi_nfiles as usize + SPARE_FILES;
    let mut files: Vec<_> = listpidinfo::<ListFDs>(pid, limit)
        .unwrap_or_default()
        .into_iter()
        .filter(|file| matches!(file.proc_fdtype.into(), ProcFDType::VNode))
        .filter_map(|file| pidfdinfo::<OpenFile>(pid, file.proc_fd).ok())
        .filter_map(|file| {
            let name = file.path.split(|byte| *byte == 0).next()?;
            let path = Path::new(OsStr::from_bytes(name));
            wanted(path).then(|| path.to_owned())
        })
        .collect();
    files.sort_unstable();
    files.dedup();
    files
}

fn take(selection: &mut Selection, running: RunningModel) -> bool {
    let (model, model_origin) = match running.model {
        Some(model) => (Some(model), Origin::InUse),
        None => (
            selection.model.clone(),
            selection.model_origin.no_longer_in_use(),
        ),
    };
    let effort_origin = if running.is_effort_read {
        Origin::InUse
    } else {
        Origin::Requested
    };
    let has_changed = (selection.model_origin, selection.effort_origin)
        != (model_origin, effort_origin)
        || selection.model != model
        || selection.effort != running.effort;
    selection.model = model;
    selection.model_origin = model_origin;
    selection.effort = running.effort;
    selection.effort_origin = effort_origin;
    has_changed
}

impl AgentSupervisor {
    fn set_running_model(&self, id: u64, reading: Reading<Observed>) {
        let (key, model, effort) = {
            let mut sessions = self.sessions();
            let Some(session) = sessions.get_mut(&id) else {
                return;
            };
            let selection = &mut session.selection;
            let observed = match reading {
                Ok(observed) => {
                    session.selection_error = None;
                    observed
                }
                Err(error) => {
                    session.selection_error = Some(error);
                    selection.lose_sight();
                    return;
                }
            };
            match observed {
                Observed::InUse(running) => {
                    if !take(selection, running) && !selection.has_last_read() {
                        return;
                    }
                }
                Observed::Unconfirmed => {
                    selection.lose_sight();
                    if !selection.has_last_read() {
                        return;
                    }
                }
            }
            let known = |value: &Option<String>, origin| {
                value.clone().filter(|_| origin != Origin::LastRead)
            };
            let model = known(&selection.model, selection.model_origin);
            let effort = known(&selection.effort, selection.effort_origin);
            session.cached_policy = CachedPolicy::default();
            (session.hook_session.clone(), model, effort)
        };
        let mut hooks = self.hooks();
        let Some(profile) = hooks.profiles.get(&key) else {
            return;
        };
        let running = Profile::running(profile, model.as_deref(), effort.as_deref());
        if running != **profile {
            std::sync::Arc::make_mut(&mut hooks.profiles).insert(key, std::sync::Arc::new(running));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;
    use crate::agent_launch::AgentDefinition;

    const ID: &str = "097a4f42-df42-452e-a09a-172a25985580";
    const OTHER: &str = "3e0f2cd8-95de-40d5-a338-3965895a15eb";

    struct Running {
        _root: tempfile::TempDir,
        record: PathBuf,
        id: u64,
        desk: AgentSupervisor,
        sampler: ResourceSampler,
        sync: ModelSync,
    }

    impl Running {
        fn start(family: &str, variable: &str, record: &str, script: &str) -> Self {
            let root = tempfile::tempdir().unwrap();
            let folder = root.path().canonicalize().unwrap();
            let state = folder.join("state");
            let record = state.join(record);
            fs::create_dir_all(record.parent().unwrap()).unwrap();
            fs::create_dir_all(state.join("sessions")).unwrap();
            fs::write(&record, "").unwrap();
            let program = folder.join(family);
            fs::write(
                &program,
                format!("#!/bin/sh\n{script}\necho READY\nread -r _\n"),
            )
            .unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
            let mut agent = AgentDefinition::new("alias", &program, "local");
            agent.enabled = true;
            agent
                .environment
                .insert(variable.to_owned(), state.to_string_lossy().into_owned());
            agent
                .environment
                .insert("RECORD".to_owned(), record.to_string_lossy().into_owned());
            let pty = Arc::new(flow_terminal::Supervisor::new(16384));
            let desk = AgentSupervisor::with_hook_state(pty.clone(), folder.join("events"));
            let repository = folder.join("repository");
            fs::create_dir(&repository).unwrap();
            let id = desk.start(&agent, "main".into(), &repository).unwrap();
            pty.terminal(id)
                .unwrap()
                .read_until(b"READY", Duration::from_secs(10))
                .unwrap();
            Self {
                _root: root,
                record,
                id,
                desk,
                sampler: ResourceSampler::default(),
                sync: ModelSync::default(),
            }
        }

        fn after(&mut self, line: &str) -> (Option<String>, Option<String>, bool) {
            let mut file = File::options().append(true).open(&self.record).unwrap();
            writeln!(file, "{line}").unwrap();
            self.shown()
        }

        fn shown(&mut self) -> (Option<String>, Option<String>, bool) {
            let session = self.seen();
            assert_eq!(session.selection_error, None);
            let selection = session.selection;
            let is_in_use = selection.model_origin == Origin::InUse;
            (selection.model, selection.effort, is_in_use)
        }

        fn seen(&mut self) -> crate::agents::AgentSessionInfo {
            self.sampler.update(&self.desk);
            self.sync.update(&self.desk, &self.sampler);
            self.desk.session(self.id).unwrap()
        }

        fn last_known(&mut self) -> (Option<String>, Option<String>) {
            let selection = self.seen().selection;
            assert_eq!(
                (selection.model_origin, selection.effort_origin),
                (Origin::LastRead, Origin::LastRead)
            );
            (selection.model, selection.effort)
        }

        fn origins(&mut self) -> (Origin, Origin) {
            let selection = self.seen().selection;
            (selection.model_origin, selection.effort_origin)
        }

        fn counted_as(&self) -> (Option<String>, Option<String>) {
            let key = self.desk.sessions()[&self.id].hook_session.clone();
            let profile = serde_json::to_value(&*self.desk.hooks().profiles[&key]).unwrap();
            let text = |name: &str| profile[name].as_str().map(str::to_owned);
            (text("model"), text("effort"))
        }

        fn claude() -> Self {
            Self::start(
                "claude",
                "CLAUDE_CONFIG_DIR",
                &format!("projects/-repo/{ID}.jsonl"),
                &format!(
                    r#"printf '{{"pid":%s,"sessionId":"{ID}"}}' $$ > "$CLAUDE_CONFIG_DIR/sessions/$$.json""#
                ),
            )
        }

        fn requested(&mut self, model: &str, effort: &str) {
            let mut sessions = self.desk.sessions();
            let session = sessions.get_mut(&self.id).unwrap();
            session.selection.model = Some(model.to_owned());
            session.selection.effort = Some(effort.to_owned());
            let key = session.hook_session.clone();
            drop(sessions);
            let mut hooks = self.desk.hooks();
            let profile = hooks.profiles[&key].running(Some(model), Some(effort));
            Arc::make_mut(&mut hooks.profiles).insert(key, Arc::new(profile));
        }

        fn session_file(&self) -> PathBuf {
            let sessions = self.record.ancestors().nth(3).unwrap().join("sessions");
            fs::read_dir(sessions)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path()
        }

        fn switch_to(&mut self, id: &str) {
            let file = self.session_file();
            let mut session: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            session["sessionId"] = id.into();
            fs::write(file, session.to_string()).unwrap();
            self.record.set_file_name(format!("{id}.jsonl"));
        }
    }

    fn answer(model: &str, effort: &str) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"2099-01-01T00:00:00.000Z","requestedModel":"{model}","effort":"{effort}","message":{{}}}}"#
        )
    }

    fn known(model: &str, effort: &str) -> (Option<String>, Option<String>) {
        (Some(model.to_owned()), Some(effort.to_owned()))
    }

    impl Drop for Running {
        fn drop(&mut self) {
            self.desk.stop_all();
        }
    }

    fn in_use(model: &str, effort: &str) -> (Option<String>, Option<String>, bool) {
        (Some(model.to_owned()), Some(effort.to_owned()), true)
    }

    #[test]
    fn claude_đổi_model_trong_terminal_thì_phiên_theo_kịp_dù_chưa_cài_hook() {
        let mut claude = Running::claude();
        assert_eq!(claude.shown(), (None, None, false));
        assert_eq!(
            claude.after(r#"{"type":"assistant","timestamp":"2099-01-01T00:00:00.000Z","requestedModel":"claude-haiku-5-5","effort":"low","message":{}}"#),
            in_use("Haiku 5.5", "low")
        );
        assert_eq!(
            claude.after(r#"{"type":"user","timestamp":"2099-01-01T00:00:01.000Z","message":{"content":"<local-command-stdout>Set model to `Sonnet 5.6` for this session only with `medium` effort</local-command-stdout>"}}"#),
            in_use("Sonnet 5.6", "medium")
        );
        assert_eq!(claude.counted_as(), known("Sonnet 5.6", "medium"));
    }

    #[test]
    fn claude_sang_cuộc_trò_chuyện_chưa_có_bản_ghi_thì_model_cũ_không_còn_là_đã_xác_nhận() {
        let mut claude = Running::claude();
        let first = claude.record.clone();
        claude.after(&answer("claude-haiku-5-5", "low"));
        assert_eq!(claude.counted_as(), known("Haiku 5.5", "low"));

        claude.switch_to(OTHER);
        assert_eq!(claude.last_known(), known("Haiku 5.5", "low"));
        assert_eq!(claude.counted_as(), (None, None));

        fs::write(&claude.record, "{}\n").unwrap();
        assert_eq!(claude.last_known(), known("Haiku 5.5", "low"));
        assert_eq!(claude.counted_as(), (None, None));

        assert_eq!(
            claude.after(&answer("claude-sonnet-5-6", "high")),
            in_use("Sonnet 5.6", "high")
        );
        assert_eq!(claude.counted_as(), known("Sonnet 5.6", "high"));

        claude.switch_to(ID);
        assert_eq!(claude.record, first);
        assert_eq!(claude.shown(), in_use("Haiku 5.5", "low"));
    }

    fn command(text: &str) -> String {
        format!(
            r#"{{"type":"user","timestamp":"2099-01-01T00:00:01.000Z","message":{{"content":"<local-command-stdout>{text}</local-command-stdout>"}}}}"#
        )
    }

    #[test]
    fn mới_đọc_được_effort_thì_model_yêu_cầu_lúc_mở_chưa_phải_model_đang_dùng() {
        let mut claude = Running::claude();
        claude.requested("haiku", "low");
        assert_eq!(claude.origins(), (Origin::Requested, Origin::Requested));
        claude.after(&command("Set effort level to high (saved"));
        assert_eq!(claude.origins(), (Origin::Requested, Origin::InUse));
        assert_eq!(claude.shown().0.as_deref(), Some("haiku"));
        assert_eq!(claude.counted_as(), known("haiku", "high"));
        claude.after(&answer("claude-haiku-5-5", "high"));
        assert_eq!(claude.origins(), (Origin::InUse, Origin::InUse));
    }

    #[test]
    fn đổi_model_mà_agent_chưa_báo_effort_thì_effort_vẫn_là_yêu_cầu_lúc_mở() {
        let mut claude = Running::claude();
        claude.requested("haiku", "low");
        claude.after(&command("Set model to `Sonnet 5.6` for this session only"));
        assert_eq!(claude.origins(), (Origin::InUse, Origin::Requested));
        assert_eq!(claude.shown(), in_use("Sonnet 5.6", "low"));
        claude.after(&answer("claude-sonnet-5-6", "medium"));
        assert_eq!(claude.origins(), (Origin::InUse, Origin::InUse));
        assert_eq!(claude.shown(), in_use("Sonnet 5.6", "medium"));
    }

    #[test]
    fn cuộc_trò_chuyện_mới_chỉ_báo_effort_thì_không_xác_nhận_lại_model_của_cuộc_trước() {
        let mut claude = Running::claude();
        claude.after(&answer("claude-haiku-5-5", "low"));
        claude.switch_to(OTHER);
        fs::write(&claude.record, "").unwrap();
        claude.after(&command("Set effort level to high (saved"));
        assert_eq!(claude.origins(), (Origin::LastRead, Origin::InUse));
        assert_eq!(claude.shown().0.as_deref(), Some("Haiku 5.5"));
        assert_eq!(claude.counted_as(), (None, Some("high".to_owned())));
    }

    #[test]
    fn claude_không_mang_effort_đã_chọn_sang_cuộc_trò_chuyện_khác() {
        let mut claude = Running::claude();
        claude.after(&answer("claude-haiku-5-5", "low"));
        claude.after(&command("Set effort level to high (saved"));
        claude.switch_to(OTHER);
        fs::write(&claude.record, "").unwrap();
        assert_eq!(
            claude.after(&command("Set model to `Sonnet 5.6` for this session only")),
            (Some("Sonnet 5.6".to_owned()), None, true)
        );
    }

    #[test]
    fn bản_ghi_tạm_mất_trong_cùng_cuộc_trò_chuyện_thì_giữ_giá_trị_cuối_và_tự_hồi_khi_có_lại() {
        let mut claude = Running::claude();
        let mut other = Running::claude();
        claude.after(&answer("claude-haiku-5-5", "low"));
        other.after(&answer("claude-opus-5-6", "max"));

        let hidden = claude.record.with_extension("hidden");
        fs::rename(&claude.record, &hidden).unwrap();
        let session = claude.seen();
        assert!(session.selection_error.unwrap().contains(ID));
        assert_eq!(claude.last_known(), known("Haiku 5.5", "low"));
        assert_eq!(claude.counted_as(), known("Haiku 5.5", "low"));
        assert_eq!(other.shown(), in_use("Opus 5.6", "max"));

        fs::rename(&hidden, &claude.record).unwrap();
        assert_eq!(claude.shown(), in_use("Haiku 5.5", "low"));
        assert_eq!(
            claude.after(&answer("claude-sonnet-5-6", "medium")),
            in_use("Sonnet 5.6", "medium")
        );

        let moved = claude.record.ancestors().nth(2).unwrap().join("-moved");
        fs::create_dir(&moved).unwrap();
        let moved = moved.join(claude.record.file_name().unwrap());
        fs::rename(&claude.record, &moved).unwrap();
        claude.record = moved;
        assert_eq!(claude.shown(), in_use("Sonnet 5.6", "medium"));
    }

    #[test]
    fn không_rõ_tiến_trình_claude_đang_ở_cuộc_trò_chuyện_nào_thì_không_xác_nhận() {
        let mut claude = Running::claude();
        claude.after(&answer("claude-haiku-5-5", "low"));
        let file = claude.session_file();
        let text = fs::read(&file).unwrap();
        fs::write(&file, "{").unwrap();
        assert_eq!(claude.last_known(), known("Haiku 5.5", "low"));
        fs::write(&file, text).unwrap();
        assert_eq!(claude.shown(), in_use("Haiku 5.5", "low"));

        claude.switch_to(OTHER);
        fs::write(&claude.record, "").unwrap();
        claude.after(&answer("claude-sonnet-5-6", "high"));
        let id = claude.id;
        claude.desk.sessions().get_mut(&id).unwrap().last_live_id = Some(ID.to_owned());
        fs::write(&file, "{").unwrap();
        assert_eq!(claude.last_known(), known("Sonnet 5.6", "high"));
    }

    #[test]
    fn nhật_ký_tăng_quá_nhanh_thì_chưa_xác_nhận_cho_tới_khi_đọc_kịp() {
        let mut claude = Running::claude();
        claude.after(&answer("claude-haiku-5-5", "low"));
        let mut file = File::options().append(true).open(&claude.record).unwrap();
        file.write_all("{}\n".repeat(TICK_BYTES as usize / 2).as_bytes())
            .unwrap();
        writeln!(file, "{}", answer("claude-sonnet-5-6", "high")).unwrap();
        assert_eq!(claude.last_known(), known("Haiku 5.5", "low"));
        assert_eq!(claude.shown(), in_use("Sonnet 5.6", "high"));
    }

    struct Crowd {
        folder: tempfile::TempDir,
        sync: ModelSync,
        count: u64,
    }

    impl Crowd {
        fn new(count: u64) -> Self {
            let folder = tempfile::tempdir().unwrap();
            fs::create_dir_all(folder.path().join("projects/repo")).unwrap();
            Self {
                folder,
                sync: ModelSync::default(),
                count,
            }
        }

        fn session(id: u64) -> String {
            format!("00000000-0000-4000-8000-{id:012}")
        }

        fn record(&self, id: u64) -> PathBuf {
            let name = format!("{}.jsonl", Self::session(id));
            self.folder.path().join("projects/repo").join(name)
        }

        fn append(&self, id: u64, text: &str) {
            let path = self.record(id);
            let mut options = File::options();
            let mut file = options.create(true).append(true).open(path).unwrap();
            file.write_all(text.as_bytes()).unwrap();
        }

        fn backlog(&self, id: u64, bytes: u64, effort: &str) {
            let line = format!("{}\n", " ".repeat(4095));
            self.append(id, &line.repeat(bytes as usize / line.len()));
            self.append(id, &format!("{}\n", answer("claude-haiku-5-5", effort)));
        }

        fn readings(&mut self) -> Vec<(u64, Reading<Observed>)> {
            let subjects = (0..self.count)
                .map(|id| {
                    let subject = Subject {
                        kind: RecordKind::Claude,
                        config_folder: Some(self.folder.path().to_owned()),
                        known_id: Some(Self::session(id)),
                        started: SystemTime::UNIX_EPOCH,
                        launch_effort: None,
                    };
                    (id, subject, Vec::new())
                })
                .collect();
            self.sync.read(subjects)
        }

        fn tick(&mut self) -> (u64, HashMap<u64, Option<String>>) {
            let shown = self
                .readings()
                .into_iter()
                .map(|(id, reading)| match reading.unwrap() {
                    Observed::InUse(running) => (id, running.effort),
                    Observed::Unconfirmed => (id, None),
                })
                .collect();
            let taken = self.sync.followed.values().map(|one| one.taken).sum();
            (taken, shown)
        }
    }

    #[test]
    fn bao_nhiêu_phiên_cùng_tồn_thì_một_nhịp_cũng_không_đọc_quá_trần_và_phiên_nào_cũng_tới_lượt() {
        for count in [1, 2, 5, 12, 40] {
            let mut crowd = Crowd::new(count);
            for id in 0..count {
                crowd.backlog(id, TURN_BYTES * 3 / 2, "low");
            }
            let rounds = 2 * count.div_ceil(TICK_BYTES / TURN_BYTES);
            let mut confirmed = HashMap::new();
            for tick in 1..=rounds {
                let (taken, shown) = crowd.tick();
                assert!(
                    taken <= TICK_BYTES,
                    "{count} sessions, tick {tick}: {taken}"
                );
                confirmed = shown;
            }
            for id in 0..count {
                assert_eq!(confirmed[&id].as_deref(), Some("low"), "{count}: {id}");
            }
            assert_eq!(crowd.tick().0, 0, "{count}");
        }
    }

    #[test]
    fn phiên_chưa_tới_lượt_thì_chưa_xác_nhận_còn_phiên_không_có_gì_mới_vẫn_xác_nhận() {
        let mut crowd = Crowd::new(7);
        for id in 0..7 {
            crowd.backlog(id, 0, "low");
        }
        let (_, shown) = crowd.tick();
        assert!(
            shown
                .values()
                .all(|effort| effort.as_deref() == Some("low"))
        );
        for id in 0..6 {
            crowd.backlog(id, TURN_BYTES * 3 / 4, "high");
        }
        let (taken, shown) = crowd.tick();
        assert!(taken <= TICK_BYTES);
        assert_eq!(shown[&6].as_deref(), Some("low"));
        let still_low = (0..6).filter(|id| shown[id].as_deref() == Some("low"));
        assert_eq!(still_low.count(), 0);
        assert!((0..6).any(|id| shown[&id].is_none()));
        let (_, shown) = crowd.tick();
        assert!((0..6).all(|id| shown[&id].as_deref() == Some("high")));
    }

    #[test]
    fn phiên_ghi_dồn_liên_tục_không_chiếm_lượt_của_phiên_đang_chờ() {
        let mut crowd = Crowd::new(6);
        for id in 0..6 {
            crowd.backlog(id, TURN_BYTES * 3 / 4, "low");
        }
        let mut seen = [false; 6];
        for _ in 0..3 {
            for id in 0..5 {
                crowd.backlog(id, TURN_BYTES * 3 / 4, "low");
            }
            let (taken, shown) = crowd.tick();
            assert!(taken <= TICK_BYTES, "{taken}");
            seen[5] |= shown[&5].is_some();
        }
        assert!(seen[5]);
    }

    #[test]
    fn bản_ghi_bị_cắt_bị_thay_hoặc_có_dòng_quá_dài_vẫn_trong_trần_và_không_giữ_model_cũ() {
        let mut crowd = Crowd::new(9);
        for id in 0..9 {
            crowd.backlog(id, 0, "low");
        }
        crowd.tick();
        for id in 0..9 {
            match id % 3 {
                0 => fs::write(crowd.record(id), "").unwrap(),
                1 => {
                    let next = crowd.folder.path().join("next");
                    fs::write(&next, "{}\n").unwrap();
                    fs::rename(next, crowd.record(id)).unwrap();
                }
                _ => {}
            }
            crowd.append(id, &"x".repeat(TURN_BYTES as usize + 1));
        }
        let mut last = HashMap::new();
        for _ in 0..8 {
            let (taken, shown) = crowd.tick();
            assert!(taken <= TICK_BYTES, "{taken}");
            for id in (0..9).filter(|id| id % 3 != 2) {
                assert_eq!(shown[&id], None, "{id}");
            }
            last = shown;
        }
        assert!(
            [2, 5, 8]
                .iter()
                .all(|id| last[id].as_deref() == Some("low"))
        );
        for id in 0..9 {
            crowd.append(id, &format!("\n{}\n", answer("claude-haiku-5-5", "high")));
        }
        let (_, shown) = crowd.tick();
        assert!(
            shown
                .values()
                .all(|effort| effort.as_deref() == Some("high"))
        );
    }

    #[test]
    fn dò_quá_một_lượt_thì_tiếp_tục_và_tìm_được_bản_ghi() {
        let mut crowd = Crowd::new(1);
        let projects = crowd.folder.path().join("projects");
        for id in 0..256 {
            fs::create_dir(projects.join(id.to_string())).unwrap();
        }
        let (taken, shown) = crowd.tick();
        assert_eq!(taken, 0);
        assert_eq!(shown[&0], None);
        assert_eq!(crowd.sync.discovery_used, (256, 256, 1));
        for entry in fs::read_dir(&projects).unwrap() {
            let record = entry
                .unwrap()
                .path()
                .join(format!("{}.jsonl", Crowd::session(0)));
            fs::write(record, format!("{}\n", answer("claude-haiku-5-5", "low"))).unwrap();
        }
        assert_eq!(crowd.tick().1[&0].as_deref(), Some("low"));
        assert_eq!(crowd.sync.discovery_used, (1, 1, 0));
    }

    #[test]
    fn năm_phiên_tìm_được_trong_một_nhịp_với_256_thư_mục() {
        let mut crowd = Crowd::new(5);
        let projects = crowd.folder.path().join("projects");
        for id in 1..256 {
            fs::create_dir(projects.join(id.to_string())).unwrap();
        }
        for id in 0..5 {
            crowd.append(id, &format!("{}\n", answer("claude-haiku-5-5", "low")));
        }
        let (_, shown) = crowd.tick();
        assert_eq!(shown.len(), 5);
        assert!(
            shown
                .values()
                .all(|effort| effort.as_deref() == Some("low"))
        );
        let (entries, probes, opens) = crowd.sync.discovery_used;
        assert!((5..=1_280).contains(&entries));
        assert_eq!(entries, probes);
        assert_eq!(opens, 5);
        assert!(
            crowd
                .sync
                .followed
                .values()
                .all(|state| state.project_scan.is_none())
        );
    }

    #[test]
    fn hàng_chờ_dò_tiến_triển_và_bỏ_con_trỏ_của_phiên_đã_đóng() {
        let mut crowd = Crowd::new(6);
        let projects = crowd.folder.path().join("projects");
        for id in 0..256 {
            fs::create_dir(projects.join(id.to_string())).unwrap();
        }
        let scans = |crowd: &Crowd| {
            crowd
                .sync
                .followed
                .values()
                .filter(|state| state.project_scan.is_some())
                .count()
        };
        assert!(crowd.tick().1.values().all(Option::is_none));
        assert_eq!(crowd.sync.discovery_used, (1_280, 1_280, 5));
        assert_eq!(scans(&crowd), 5);
        assert!(crowd.sync.followed[&5].project_scan.is_none());
        assert_eq!(crowd.sync.followed[&5].last_discovery_turn, 0);
        crowd.tick();
        crowd.tick();
        assert!(crowd.sync.followed[&5].project_scan.is_some());
        assert!(crowd.sync.followed[&5].last_discovery_turn > 0);
        assert!(scans(&crowd) <= MAX_PROJECT_SCANS);
        let (entries, probes, opens) = crowd.sync.discovery_used;
        assert!(
            [entries, probes, opens]
                .into_iter()
                .all(|used| used <= DISCOVERY_LIMIT)
        );

        crowd.count = 0;
        crowd.tick();
        assert_eq!(scans(&crowd), 0);
        assert!(crowd.sync.followed.is_empty());
    }

    #[test]
    fn năm_phiên_đang_dò_hết_trần_không_làm_phiên_đã_xác_nhận_mất_xác_nhận() {
        let mut crowd = Crowd::new(7);
        let projects = crowd.folder.path().join("projects");
        for id in 0..600 {
            fs::create_dir(projects.join(id.to_string())).unwrap();
        }
        for id in [5, 6] {
            crowd.append(id, &format!("{}\n", answer("claude-haiku-5-5", "low")));
        }
        let mut ticks = Vec::new();
        for _ in 0..12 {
            let (_, shown) = crowd.tick();
            ticks.push([5, 6].map(|id| shown[&id].is_some()));
            let (entries, probes, opens) = crowd.sync.discovery_used;
            assert!(entries.max(probes).max(opens) <= DISCOVERY_LIMIT);
        }
        for session in [0, 1] {
            let found = ticks.iter().position(|tick| tick[session]).unwrap();
            assert!(ticks[found..].iter().all(|tick| tick[session]), "{ticks:?}");
        }
    }

    #[test]
    fn bản_ghi_bị_xoá_thì_luôn_báo_nguyên_nhân_kể_cả_khi_đang_dò_dở_và_tự_hồi_khi_có_lại() {
        let mut crowd = Crowd::new(1);
        let projects = crowd.folder.path().join("projects");
        for id in 0..600 {
            fs::create_dir(projects.join(id.to_string())).unwrap();
        }
        crowd.append(0, &format!("{}\n", answer("claude-haiku-5-5", "low")));
        assert!((0..4).any(|_| crowd.tick().1[&0].is_some()));
        let hidden = crowd.folder.path().join("hidden");
        fs::rename(crowd.record(0), &hidden).unwrap();
        for _ in 0..9 {
            let (_, reading) = crowd.readings().remove(0);
            assert!(reading.is_err_and(|error| error.contains("cannot read the model")));
        }
        fs::rename(
            &hidden,
            projects
                .join("599")
                .join(crowd.record(0).file_name().unwrap()),
        )
        .unwrap();
        let found = (0..8).any(|_| matches!(crowd.readings().remove(0).1, Ok(Observed::InUse(_))));
        assert!(found);
    }

    fn sampled_descriptors() -> usize {
        let process = std::process::id() as i32;
        let slots = pidinfo::<BSDInfo>(process, 0).unwrap().pbi_nfiles as usize;
        listpidinfo::<ListFDs>(process, slots + SPARE_FILES)
            .unwrap()
            .len()
    }

    struct Helpers(Vec<std::process::Child>);

    impl Helpers {
        fn start(count: usize, open_files: usize) -> Self {
            let holder = format!(
                "ulimit -n 4096; exec /usr/bin/perl -e 'my @f; for (1..{open_files}) {{ open(my $x, \"<\", \"/etc/hosts\") or die; push @f, $x }} sleep 300'"
            );
            let helpers = Self(
                (0..count)
                    .map(|index| {
                        let script = if index + 1 == count {
                            holder.as_str()
                        } else {
                            "exec /bin/sleep 300"
                        };
                        std::process::Command::new("/bin/sh")
                            .args(["-c", script])
                            .spawn()
                            .unwrap()
                    })
                    .collect(),
            );
            let last = *helpers.ids().last().unwrap() as i32;
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while pidinfo::<BSDInfo>(last, 0).map_or(0, |info| info.pbi_nfiles) < open_files as u32
            {
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
            helpers
        }

        fn ids(&self) -> Vec<u32> {
            self.0.iter().map(std::process::Child::id).collect()
        }
    }

    impl Drop for Helpers {
        fn drop(&mut self) {
            for child in &mut self.0 {
                let _ = child.kill();
            }
            for child in &mut self.0 {
                let _ = child.wait();
            }
        }
    }

    #[test]
    #[ignore = "measures listing open files of up to five hundred idle processes"]
    fn đo_dò_tệp_đang_mở_của_codex_và_agy() {
        for count in [1, 50, 500] {
            let helpers = Helpers::start(count, 1_000);
            let processes = helpers.ids();
            for kind in [RecordKind::Codex, RecordKind::Antigravity] {
                let mut sync = ModelSync::default();
                let mut samples = Vec::new();
                for _ in 0..32 {
                    let subject = Subject {
                        kind,
                        config_folder: None,
                        known_id: None,
                        started: SystemTime::UNIX_EPOCH,
                        launch_effort: None,
                    };
                    let started = std::time::Instant::now();
                    let readings = sync.read(vec![(0, subject, processes.clone())]);
                    samples.push(started.elapsed().as_micros());
                    assert!(matches!(readings[0].1, Ok(Observed::Unconfirmed)));
                }
                samples.sort_unstable();
                println!(
                    "budget open-files-{kind:?}-{count} p50_us={} longest_us={}",
                    samples[16], samples[31]
                );
            }
        }
    }

    #[test]
    #[ignore = "measures discovery using five local fixtures with no transcript bytes"]
    fn đo_dò_bản_ghi_khi_năm_phiên_chưa_mở_log() {
        let before = sampled_descriptors();
        let control = File::open("/dev/null").unwrap();
        assert!(sampled_descriptors() > before);
        drop(control);
        assert_eq!(sampled_descriptors(), before);
        for folders in [1, 64, 256] {
            let mut crowd = Crowd::new(5);
            for id in 1..folders {
                fs::create_dir(crowd.folder.path().join("projects").join(id.to_string())).unwrap();
            }
            let before = sampled_descriptors();
            let mut peak = before;
            let mut samples = Vec::new();
            for _ in 0..32 {
                let started = std::time::Instant::now();
                let (taken, shown) = crowd.tick();
                samples.push(started.elapsed().as_micros());
                assert_eq!(taken, 0);
                assert_eq!(shown.len(), 5);
                assert!(shown.values().all(Option::is_none));
                peak = peak.max(sampled_descriptors());
            }
            samples.sort_unstable();
            drop(crowd);
            println!(
                "5 sessions, {folders} folders, 32 ticks, 0 parsed bytes, median {} µs, longest {} µs, sampled descriptors before {before}, peak {peak}, after {}",
                samples[16],
                samples[31],
                sampled_descriptors()
            );
        }
    }

    #[test]
    #[ignore = "measures time; run in release with --ignored --nocapture"]
    fn đo_một_nhịp_khi_nhiều_phiên_cùng_tồn() {
        let count = std::env::var("FLOW_MODEL_SESSIONS").map_or(40, |count| count.parse().unwrap());
        let mut crowd = Crowd::new(count);
        let line = format!("{}\n", answer("claude-haiku-5-5", "low"));
        let text = line.repeat(TICK_BYTES as usize / line.len());
        (0..count).for_each(|id| crowd.append(id, &text));
        let mut ticks = Vec::new();
        let mut most = 0;
        let initial = text.len() as u64 * count;
        let before = sampled_descriptors();
        let mut peak = before;
        let mut processed = 0;
        let mut backlog = Vec::new();
        loop {
            let started = std::time::Instant::now();
            let (taken, shown) = crowd.tick();
            ticks.push(started.elapsed().as_micros());
            most = most.max(taken);
            assert!(taken <= TICK_BYTES);
            processed += taken;
            backlog.push(initial.saturating_sub(processed));
            peak = peak.max(sampled_descriptors());
            if shown.values().all(Option::is_some) {
                break;
            }
        }
        let caught_up = ticks.len();
        ticks.sort_unstable();
        let (middle, longest) = (ticks[caught_up / 2], ticks[caught_up - 1]);
        let started = std::time::Instant::now();
        assert_eq!(crowd.tick().0, 0);
        println!(
            "{count} sessions: caught up after {caught_up} ticks, {most} bytes at most, median {middle} µs, longest {longest} µs, idle {} µs",
            started.elapsed().as_micros()
        );
        println!(
            "initial backlog {initial} bytes, after each tick {backlog:?}, sampled descriptors before {before}, peak {peak}, after {}",
            sampled_descriptors()
        );
    }

    #[test]
    fn một_phiên_tồn_giữa_nhiều_phiên_rảnh_được_dùng_cả_trần() {
        let mut crowd = Crowd::new(40);
        for id in 0..40 {
            crowd.backlog(id, 0, "low");
        }
        crowd.tick();
        crowd.backlog(0, TICK_BYTES * 3 / 4, "high");
        crowd.tick();
        assert_eq!(crowd.tick().1[&0].as_deref(), Some("high"));
    }

    #[test]
    fn codex_không_còn_mở_bản_ghi_nào_thì_model_cũ_chỉ_là_giá_trị_gần_nhất() {
        let mut codex = Running::start(
            "codex",
            "CODEX_HOME",
            "sessions/2026/12/30/rollout-a.jsonl",
            r#"exec 3>>"$RECORD"
echo READY
while [ ! -e "$RECORD.close" ]; do sleep 0.05; done
exec 3>&-
touch "$RECORD.closed""#,
        );
        let turn = r#"{"timestamp":"2099-01-01T00:00:00.000Z","type":"turn_context","payload":{"model":"gpt-6-luna","effort":"low"}}"#;
        assert_eq!(codex.after(turn), in_use("gpt-6-luna", "low"));
        let beside = |end: &str| PathBuf::from(format!("{}{end}", codex.record.display()));
        fs::write(beside(".close"), "").unwrap();
        while !beside(".closed").exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(codex.last_known(), known("gpt-6-luna", "low"));
        assert_eq!(codex.counted_as(), (None, None));
    }

    #[test]
    fn codex_đổi_effort_trong_terminal_thì_đọc_từ_bản_ghi_tiến_trình_đang_mở() {
        let mut codex = Running::start(
            "codex",
            "CODEX_HOME",
            "sessions/2026/12/30/rollout-a.jsonl",
            r#"other="${RECORD%a.jsonl}b.jsonl"
echo '{"type":"session_meta","payload":{"id":"b","cwd":"/","thread_source":"subagent"}}' > "$other"
exec 3>>"$RECORD" 4>>"$other""#,
        );
        assert_eq!(codex.shown(), (None, None, false));
        let settings = |effort: &str| {
            format!(
                r#"{{"timestamp":"2099-01-01T00:00:00.000Z","type":"event_msg","payload":{{"type":"thread_settings_applied","thread_settings":{{"model":"gpt-6.2-sol","reasoning_effort":"{effort}"}}}}}}"#
            )
        };
        assert_eq!(
            codex.after(&settings("medium")),
            in_use("gpt-6.2-sol", "medium")
        );
        assert_eq!(codex.after(&settings("low")), in_use("gpt-6.2-sol", "low"));
    }

    #[test]
    fn agy_đổi_effort_trong_terminal_thì_đọc_từ_nhật_ký_tiến_trình_đang_mở() {
        let mut agy = Running::start(
            "agy",
            "HOME",
            ".gemini/antigravity-cli/log/cli-20261230_182233.log",
            r#"exec 3>>"$RECORD""#,
        );
        assert_eq!(agy.shown(), (None, None, false));
        let line = "I1230 18:22:47.7 842 model_config_manager.go:568] Propagating selected model override to backend: label=\"Gemini Helium (Medium)\"";
        assert_eq!(agy.after(line), in_use("Gemini Helium", "medium"));
    }
}
