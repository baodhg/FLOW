use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use flow_local::agent_protocol::is_session_id;
use flow_local::running_model::{ModelRecord, RecordKind, RunningModel};
use flow_local::transcripts::{Source, TranscriptFile, read_start};
use libproc::bsd_info::BSDInfo;
use libproc::file_info::{ListFDs, PIDFDInfo, PIDFDInfoFlavor, ProcFDType, pidfdinfo};
use libproc::proc_pid::{listpidinfo, pidinfo};
use serde_json::Value;

use super::history::CachedPolicy;
use super::{AgentSupervisor, Profile, ResourceSampler};
use crate::agent_launch::Family;

const MAX_SESSION_FILE: u64 = 64 * 1024;
const SPARE_FILES: usize = 32;
const VNODE_BYTES: usize = 176;
const PATH_BYTES: usize = 1024;

type Reading<T> = Result<T, String>;

#[derive(Default)]
pub(crate) struct ModelSync {
    followed: HashMap<u64, Followed>,
}

#[derive(Default)]
struct Followed {
    record: Option<ModelRecord>,
    is_subagent: HashMap<PathBuf, bool>,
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
                        .filter(|_| !session.selection.confirmed),
                };
                Some((id, subject))
            })
            .collect();
        let mut previous = std::mem::take(&mut self.followed);
        for (id, subject) in subjects {
            let processes = resources.processes(id);
            if processes.is_empty() {
                continue;
            }
            let mut followed = previous.remove(&id).unwrap_or_default();
            let reading = followed.read(&subject, &processes);
            supervisor.set_running_model(id, reading);
            self.followed.insert(id, followed);
        }
    }
}

impl Followed {
    fn read(&mut self, subject: &Subject, processes: &[u32]) -> Reading<Option<RunningModel>> {
        let found = match subject.kind {
            RecordKind::Claude => claude_record(subject, processes, self.path())?,
            RecordKind::Codex => self.codex_record(processes),
            RecordKind::Antigravity => processes
                .iter()
                .find_map(|pid| newest(open_files(*pid, is_antigravity_log))),
        };
        if let Some(path) = found
            && self.path() != Some(&path)
        {
            let chosen_effort = match &self.record {
                Some(record) => record.chosen_effort().map(str::to_owned),
                None => subject.launch_effort.clone(),
            };
            self.record = Some(ModelRecord::new(
                subject.kind,
                path,
                subject.started,
                chosen_effort,
            ));
        }
        let Some(record) = &mut self.record else {
            return Ok(None);
        };
        let path = record.path().to_owned();
        record
            .read()
            .map(Option::<&RunningModel>::cloned)
            .map_err(|error| format!("cannot read the model from {}: {error}", path.display()))
    }

    fn path(&self) -> Option<&Path> {
        self.record.as_ref().map(ModelRecord::path)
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

fn claude_record(
    subject: &Subject,
    processes: &[u32],
    current: Option<&Path>,
) -> Reading<Option<PathBuf>> {
    let Some(folder) = &subject.config_folder else {
        return Ok(None);
    };
    let mut id = None;
    for pid in processes {
        id = claude_session(folder, *pid)?;
        if id.is_some() {
            break;
        }
    }
    let Some(id) = id.or_else(|| subject.known_id.clone()) else {
        return Ok(None);
    };
    let name = format!("{id}.jsonl");
    if current.and_then(Path::file_name) == Some(OsStr::new(&name)) {
        return Ok(None);
    }
    let projects = folder.join("projects");
    let folders = match fs::read_dir(&projects) {
        Ok(folders) => folders,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot read {}: {error}", projects.display())),
    };
    Ok(folders
        .flatten()
        .map(|project| project.path().join(&name))
        .find(|path| path.is_file()))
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

impl AgentSupervisor {
    fn set_running_model(&self, id: u64, reading: Reading<Option<RunningModel>>) {
        let (key, selection) = {
            let mut sessions = self.sessions();
            let Some(session) = sessions.get_mut(&id) else {
                return;
            };
            let running = match reading {
                Ok(running) => running,
                Err(error) => {
                    session.selection_error = Some(error);
                    return;
                }
            };
            session.selection_error = None;
            let Some(RunningModel { model, effort }) = running else {
                return;
            };
            let selection = &mut session.selection;
            let model = model.or_else(|| selection.model.clone());
            if selection.confirmed && selection.model == model && selection.effort == effort {
                return;
            }
            selection.model = model;
            selection.effort = effort;
            selection.confirmed = true;
            session.cached_policy = CachedPolicy::default();
            (session.hook_session.clone(), session.selection.clone())
        };
        let mut hooks = self.hooks();
        let profiles = std::sync::Arc::make_mut(&mut hooks.profiles);
        if let Some(profile) = profiles.get_mut(&key) {
            let running = Profile::running(
                profile,
                selection.model.as_deref(),
                selection.effort.as_deref(),
            );
            *profile = std::sync::Arc::new(running);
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
            self.sampler.update(&self.desk);
            self.sync.update(&self.desk, &self.sampler);
            let session = self.desk.session(self.id).unwrap();
            assert_eq!(session.selection_error, None);
            let selection = session.selection;
            (selection.model, selection.effort, selection.confirmed)
        }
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
        let mut claude = Running::start(
            "claude",
            "CLAUDE_CONFIG_DIR",
            &format!("projects/-repo/{ID}.jsonl"),
            &format!(
                r#"printf '{{"pid":%s,"sessionId":"{ID}"}}' $$ > "$CLAUDE_CONFIG_DIR/sessions/$$.json""#
            ),
        );
        assert_eq!(claude.shown(), (None, None, false));
        assert_eq!(
            claude.after(r#"{"type":"assistant","timestamp":"2099-01-01T00:00:00.000Z","requestedModel":"claude-haiku-5-5","effort":"low","message":{}}"#),
            in_use("Haiku 5.5", "low")
        );
        assert_eq!(
            claude.after(r#"{"type":"user","timestamp":"2099-01-01T00:00:01.000Z","message":{"content":"<local-command-stdout>Set model to `Sonnet 5.6` for this session only with `medium` effort</local-command-stdout>"}}"#),
            in_use("Sonnet 5.6", "medium")
        );
        let key = claude.desk.sessions()[&claude.id].hook_session.clone();
        let profile = serde_json::to_value(&*claude.desk.hooks().profiles[&key]).unwrap();
        assert_eq!(profile["model"], "Sonnet 5.6");
        assert_eq!(profile["effort"], "medium");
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
