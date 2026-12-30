use super::claude::ClaudeChannel;
use super::{Failure, Listener, Seat, SessionDiff, SessionImpactRegistry};
use crate::edit_event::MAX_BYTES;
use flow_local::error::{Error, ErrorCode, Result};
use flow_local::git::checked_out_branch;
use flow_terminal::{Supervisor, TerminalError};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EditSource {
    Codex,
    Claude {
        key: String,
        desk: PathBuf,
        #[serde(default)]
        settings: Option<PathBuf>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Ask {
    Listen {
        session: u64,
        folder: PathBuf,
    },
    Record {
        session: u64,
        root: PathBuf,
        source: EditSource,
    },
    EndRecording {
        session: u64,
    },
    Forget {
        session: u64,
    },
    ForgetClaude,
    KeepOnly {
        sessions: BTreeSet<u64>,
    },
    KeepsDiff {
        session: u64,
    },
    Revision {
        root: PathBuf,
    },
    Authored {
        root: PathBuf,
        path: String,
    },
    EditedPaths {
        trees: Vec<PathBuf>,
    },
    Owners {
        trees: Vec<PathBuf>,
        branch: String,
        path: String,
        text: Option<String>,
    },
    Diff {
        session: u64,
        root: PathBuf,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Authored {
    pub(crate) base: String,
    pub(crate) authors: BTreeSet<u64>,
    pub(crate) branch: Option<String>,
}

impl Authored {
    pub(crate) fn confirmed(
        self,
        root: &Path,
        started: impl FnOnce() -> Option<Option<String>>,
    ) -> Option<BTreeSet<u64>> {
        let is_whole = started()?.unwrap_or_default() == self.base;
        (is_whole && checked_out_branch(root) == self.branch).then_some(self.authors)
    }
}

pub(crate) type Owners = BTreeMap<u64, Vec<usize>>;

#[derive(Default)]
struct Recording {
    listener: Option<Listener>,
    seat: Option<Seat>,
    claude: Option<ClaudeChannel>,
}

impl Recording {
    fn keeps_diff(&self) -> bool {
        self.seat.is_some() && self.claude.as_ref().is_none_or(ClaudeChannel::active)
    }

    fn end(&mut self) {
        if !self.keeps_diff() {
            self.seat = None;
        }
        self.claude = None;
    }
}

pub(crate) type HookCheck = fn(&Path, Option<&Path>) -> bool;

pub(crate) struct ImpactService {
    is_hook_installed: HookCheck,
    registry: SessionImpactRegistry,
    recordings: Mutex<HashMap<u64, Recording>>,
}

impl ImpactService {
    pub(crate) fn new(is_hook_installed: HookCheck) -> Self {
        Self {
            is_hook_installed,
            registry: SessionImpactRegistry::default(),
            recordings: Mutex::default(),
        }
    }

    fn recordings(&self) -> MutexGuard<'_, HashMap<u64, Recording>> {
        self.recordings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn answer(
        &self,
        terminals: &Supervisor,
        request: Value,
    ) -> std::result::Result<Value, TerminalError> {
        let ask = serde_json::from_value(request).map_err(io::Error::from)?;
        Ok(self.reply(terminals, ask)?)
    }

    fn reply(&self, terminals: &Supervisor, ask: Ask) -> io::Result<Value> {
        let reply = match ask {
            Ask::Listen { session, folder } => {
                let recording = Recording {
                    listener: Some(Listener::bind(&folder)?),
                    ..Default::default()
                };
                self.recordings().insert(session, recording);
                serde_json::to_value(std::process::id())
            }
            Ask::Record {
                session,
                root,
                source,
            } => serde_json::to_value(self.record(terminals, session, &root, source)?),
            Ask::EndRecording { session } => {
                if let Some(recording) = self.recordings().get_mut(&session) {
                    recording.end();
                }
                Ok(Value::Null)
            }
            Ask::Forget { session } => {
                self.recordings().remove(&session);
                Ok(Value::Null)
            }
            Ask::ForgetClaude => {
                self.recordings()
                    .retain(|_, recording| recording.claude.is_none());
                Ok(Value::Null)
            }
            Ask::KeepOnly { sessions } => {
                self.recordings().retain(|id, _| sessions.contains(id));
                Ok(Value::Null)
            }
            Ask::KeepsDiff { session } => serde_json::to_value(self.keeps_diff(session)),
            Ask::Revision { root } => serde_json::to_value(self.registry.revision(&root)),
            Ask::Authored { root, path } => {
                serde_json::to_value(self.registry.authored(&root, &path))
            }
            Ask::EditedPaths { trees } => serde_json::to_value(self.registry.edited_paths(&trees)),
            Ask::Owners {
                trees,
                branch,
                path,
                text,
            } => {
                let owners = self
                    .registry
                    .owners(&trees, &branch, &path, text.as_deref());
                serde_json::to_value(owners)
            }
            Ask::Diff { session, root } => serde_json::to_value(if self.keeps_diff(session) {
                self.registry.diff(session, &root)
            } else {
                Err(Failure::Identity)
            }),
        };
        Ok(reply?)
    }

    fn keeps_diff(&self, session: u64) -> bool {
        self.recordings()
            .get(&session)
            .is_some_and(Recording::keeps_diff)
    }

    fn record(
        &self,
        terminals: &Supervisor,
        session: u64,
        root: &Path,
        source: EditSource,
    ) -> io::Result<()> {
        let process = terminals
            .terminal(session)
            .and_then(|terminal| terminal.process_id())
            .map_err(io::Error::other)?;
        let mut recordings = self.recordings();
        let recording = recordings
            .get_mut(&session)
            .ok_or_else(|| io::Error::other("the session does not listen for edits"))?;
        let listener = recording
            .listener
            .take()
            .ok_or_else(|| io::Error::other("the session already records edits"))?;
        recording.seat = Some(self.registry.seat(session, root)?);
        match source {
            EditSource::Codex => listener.serve(&self.registry, session, root, process),
            EditSource::Claude {
                key,
                desk,
                settings,
            } => {
                let is_hook_installed = self.is_hook_installed;
                recording.claude = Some(ClaudeChannel::open(
                    listener,
                    &self.registry,
                    session,
                    root,
                    process,
                    key,
                    move || is_hook_installed(&desk, settings.as_deref()),
                )?);
                Ok(())
            }
        }
    }
}

pub(crate) struct SessionImpacts {
    terminals: Arc<Supervisor>,
    here: ImpactService,
}

fn failed(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Error {
    Error::new(
        ErrorCode::Internal,
        "cannot reach the record of what each agent edited",
    )
    .caused_by(error)
}

fn read<T: DeserializeOwned>(answer: Value) -> Result<T> {
    serde_json::from_value(answer).map_err(failed)
}

impl SessionImpacts {
    pub(crate) fn new(terminals: Arc<Supervisor>, is_hook_installed: HookCheck) -> Self {
        Self {
            terminals,
            here: ImpactService::new(is_hook_installed),
        }
    }

    fn ask<T: DeserializeOwned>(&self, session: u64, ask: &Ask) -> Result<T> {
        let request = serde_json::to_value(ask).map_err(failed)?;
        let answer = if !self.terminals.is_hosted() {
            self.here.answer(&self.terminals, request)
        } else if matches!(ask, Ask::Listen { .. }) {
            self.terminals.ask_host_for(session, request)
        } else {
            self.terminals.ask_host_of(session, request)
        };
        read(answer.map_err(failed)?)
    }

    fn ask_all<T: DeserializeOwned>(&self, ask: &Ask) -> Result<Vec<T>> {
        let request = serde_json::to_value(ask).map_err(failed)?;
        if !self.terminals.is_hosted() {
            let answer = self.here.answer(&self.terminals, request).map_err(failed)?;
            return Ok(vec![read(answer)?]);
        }
        let answers = self.terminals.ask_every_host(&request).map_err(failed)?;
        answers.into_iter().map(read).collect()
    }

    fn has_host_of(&self, session: u64) -> bool {
        !self.terminals.is_hosted() || self.terminals.has_host_of(session)
    }

    pub(crate) fn listen(&self, session: u64, folder: &Path) -> Result<u32> {
        let folder = folder.to_owned();
        self.ask(session, &Ask::Listen { session, folder })
    }

    pub(crate) fn record(&self, session: u64, root: &Path, source: EditSource) -> Result<()> {
        let root = root.to_owned();
        let ask = Ask::Record {
            session,
            root,
            source,
        };
        self.ask(session, &ask)
    }

    pub(crate) fn end_recording(&self, session: u64) -> Result<()> {
        if !self.has_host_of(session) {
            return Ok(());
        }
        self.ask(session, &Ask::EndRecording { session })
    }

    pub(crate) fn forget(&self, session: u64) -> Result<()> {
        if !self.has_host_of(session) {
            return Ok(());
        }
        self.ask(session, &Ask::Forget { session })
    }

    pub(crate) fn forget_claude(&self) -> Result<()> {
        self.ask_all::<()>(&Ask::ForgetClaude).map(drop)
    }

    pub(crate) fn keep_only(&self, sessions: BTreeSet<u64>) -> Result<()> {
        self.ask_all::<()>(&Ask::KeepOnly { sessions }).map(drop)
    }

    pub(crate) fn keeps_diff(&self, session: u64) -> Result<bool> {
        if !self.has_host_of(session) {
            return Ok(false);
        }
        self.ask(session, &Ask::KeepsDiff { session })
    }

    pub(crate) fn revision(&self, root: &Path) -> Result<Option<u64>> {
        let root = root.to_owned();
        let revisions = self.ask_all::<Option<u64>>(&Ask::Revision { root })?;
        Ok(revisions.into_iter().flatten().reduce(|all, one| all + one))
    }

    pub(crate) fn authors(
        &self,
        root: &Path,
        path: &str,
        started: impl FnOnce() -> Option<Option<String>>,
    ) -> Result<Option<BTreeSet<u64>>> {
        let ask = Ask::Authored {
            root: root.to_owned(),
            path: path.to_owned(),
        };
        let mut authored = self
            .ask_all::<Option<Authored>>(&ask)?
            .into_iter()
            .flatten();
        let (Some(only), None) = (authored.next(), authored.next()) else {
            return Ok(None);
        };
        Ok(only.confirmed(root, started))
    }

    pub(crate) fn edited_paths(&self, trees: &[PathBuf]) -> Result<BTreeSet<String>> {
        let trees = trees.to_vec();
        let paths = self.ask_all::<BTreeSet<String>>(&Ask::EditedPaths { trees })?;
        Ok(paths.into_iter().flatten().collect())
    }

    pub(crate) fn owners(
        &self,
        trees: &[PathBuf],
        branch: &str,
        path: &str,
        text: Option<&str>,
    ) -> Result<Owners> {
        if text.is_some_and(|text| text.len() > MAX_BYTES) {
            return Ok(Owners::new());
        }
        let owners = self.ask_all::<Owners>(&Ask::Owners {
            trees: trees.to_vec(),
            branch: branch.to_owned(),
            path: path.to_owned(),
            text: text.map(str::to_owned),
        })?;
        Ok(owners.into_iter().flatten().collect())
    }

    pub(crate) fn diff(
        &self,
        session: u64,
        root: &Path,
    ) -> Result<std::result::Result<SessionDiff, Failure>> {
        if !self.has_host_of(session) {
            return Ok(Err(Failure::Unverified));
        }
        let root = root.to_owned();
        self.ask(session, &Ask::Diff { session, root })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_impact::Link;
    use flow_terminal::{TerminalConfig, reserve_id};
    use serde_json::json;

    const FOLDER: &str = "FLOW_TEST_IMPACT_FOLDER";
    const PATH: &str = "sample.txt";

    fn edit_as_codex(folder: &Path) {
        let root = std::env::current_dir().unwrap();
        let mut link = Link::connect(&root, folder).unwrap();
        link.track("thread", PATH, "one\n").unwrap();
        for method in [
            "turn/started",
            "item/started",
            "item/completed",
            "turn/completed",
        ] {
            let params = if method.starts_with("turn/") {
                json!({"threadId":"thread","turn":{"id":"turn"}})
            } else {
                let status = if method == "item/started" {
                    "inProgress"
                } else {
                    "completed"
                };
                json!({"threadId":"thread","turnId":"turn","item":{"id":"op","type":"fileChange","status":status,"changes":[{"path":root.join(PATH),"kind":{"type":"update"},"diff":"@@ -1 +1 @@\n-one\n+ONE\n"}]}})
            };
            link.event(&json!({"method":method,"params":params}), |_| {
                Ok(Some("ONE\n".into()))
            })
            .unwrap();
        }
    }

    #[test]
    fn codex_trong_terminal_ghi_được_dòng_sửa_và_đóng_phiên_thì_quên() {
        if let Some(folder) = std::env::var_os(FOLDER) {
            return edit_as_codex(Path::new(&folder));
        }
        let home = tempfile::tempdir().unwrap();
        let home = home.path().canonicalize().unwrap();
        let root = home.join("work");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join(PATH), "ONE\n").unwrap();
        let terminals = Arc::new(Supervisor::new(64 * 1024));
        let impacts = SessionImpacts::new(Arc::clone(&terminals), |_, _| false);
        let id = reserve_id();
        assert!(impacts.record(id, &root, EditSource::Codex).is_err());
        let server = impacts.listen(id, &home).unwrap();
        assert_eq!(server, std::process::id());
        let name = "codex_trong_terminal_ghi_được_dòng_sửa_và_đóng_phiên_thì_quên";
        let module = module_path!().split_once("::").unwrap().1;
        let terminal = terminals
            .open(
                TerminalConfig::new(&root)
                    .program(
                        std::env::current_exe().unwrap(),
                        &["--exact".into(), format!("{module}::{name}")],
                    )
                    .environment(FOLDER, home.to_string_lossy())
                    .environment(super::super::IMPACT_SERVER_VARIABLE, server.to_string())
                    .copying_last(4096)
                    .reserved(id),
            )
            .unwrap();
        impacts.record(id, &root, EditSource::Codex).unwrap();
        let started = std::time::Instant::now();
        let status = loop {
            if let Some(status) = terminal.try_exit_status().unwrap() {
                break status;
            }
            assert!(started.elapsed().as_secs() < 20, "the edit never ended");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let output = terminal.output_copy().unwrap().bytes;
        assert_eq!(
            status.exit_code(),
            0,
            "{}",
            String::from_utf8_lossy(&output)
        );
        impacts.end_recording(id).unwrap();
        assert!(impacts.keeps_diff(id).unwrap());
        let diff = impacts.diff(id, &root).unwrap().unwrap();
        assert_eq!(diff.files[0].added, [(1, "ONE".to_owned())]);
        impacts.forget(id).unwrap();
        assert!(!impacts.keeps_diff(id).unwrap());
        assert!(impacts.diff(id, &root).unwrap().is_err());
    }
}
