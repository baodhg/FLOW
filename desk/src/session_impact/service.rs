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
    Claude { key: String, desk: PathBuf },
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

pub(crate) type HookCheck = fn(&Path) -> bool;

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
            EditSource::Claude { key, desk } => {
                let is_hook_installed = self.is_hook_installed;
                recording.claude = Some(ClaudeChannel::open(
                    listener,
                    &self.registry,
                    session,
                    root,
                    process,
                    key,
                    move || is_hook_installed(&desk),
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

impl SessionImpacts {
    pub(crate) fn new(terminals: Arc<Supervisor>, is_hook_installed: HookCheck) -> Self {
        Self {
            terminals,
            here: ImpactService::new(is_hook_installed),
        }
    }

    fn ask<T: DeserializeOwned>(&self, ask: Ask) -> Result<T> {
        let failed = |error: io::Error| {
            Error::new(
                ErrorCode::Internal,
                "cannot reach the record of what each agent edited",
            )
            .caused_by(error)
        };
        let request = serde_json::to_value(ask).map_err(|error| failed(error.into()))?;
        let answer = if self.terminals.is_hosted() {
            self.terminals.ask_host(request)
        } else {
            self.here.answer(&self.terminals, request)
        };
        let answer = answer.map_err(|error| failed(io::Error::other(error)))?;
        serde_json::from_value(answer).map_err(|error| failed(error.into()))
    }

    fn has_answers(&self) -> bool {
        !self.terminals.is_hosted() || self.terminals.host_process().is_some()
    }

    fn ask_if_any<T: DeserializeOwned + Default>(&self, ask: Ask) -> Result<T> {
        if !self.has_answers() {
            return Ok(T::default());
        }
        self.ask(ask)
    }

    pub(crate) fn listen(&self, session: u64, folder: &Path) -> Result<u32> {
        self.ask(Ask::Listen {
            session,
            folder: folder.to_owned(),
        })
    }

    pub(crate) fn record(&self, session: u64, root: &Path, source: EditSource) -> Result<()> {
        self.ask(Ask::Record {
            session,
            root: root.to_owned(),
            source,
        })
    }

    pub(crate) fn end_recording(&self, session: u64) -> Result<()> {
        self.ask_if_any(Ask::EndRecording { session })
    }

    pub(crate) fn forget(&self, session: u64) -> Result<()> {
        self.ask_if_any(Ask::Forget { session })
    }

    pub(crate) fn forget_claude(&self) -> Result<()> {
        self.ask_if_any(Ask::ForgetClaude)
    }

    pub(crate) fn keeps_diff(&self, session: u64) -> Result<bool> {
        self.ask_if_any(Ask::KeepsDiff { session })
    }

    pub(crate) fn revision(&self, root: &Path) -> Result<Option<u64>> {
        self.ask_if_any(Ask::Revision {
            root: root.to_owned(),
        })
    }

    pub(crate) fn authors(
        &self,
        root: &Path,
        path: &str,
        started: impl FnOnce() -> Option<Option<String>>,
    ) -> Result<Option<BTreeSet<u64>>> {
        let authored = self.ask_if_any::<Option<Authored>>(Ask::Authored {
            root: root.to_owned(),
            path: path.to_owned(),
        })?;
        Ok(authored.and_then(|authored| authored.confirmed(root, started)))
    }

    pub(crate) fn edited_paths(&self, trees: &[PathBuf]) -> Result<BTreeSet<String>> {
        self.ask_if_any(Ask::EditedPaths {
            trees: trees.to_vec(),
        })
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
        self.ask_if_any(Ask::Owners {
            trees: trees.to_vec(),
            branch: branch.to_owned(),
            path: path.to_owned(),
            text: text.map(str::to_owned),
        })
    }

    pub(crate) fn diff(
        &self,
        session: u64,
        root: &Path,
    ) -> Result<std::result::Result<SessionDiff, Failure>> {
        if !self.has_answers() {
            return Ok(Err(Failure::Unverified));
        }
        self.ask(Ask::Diff {
            session,
            root: root.to_owned(),
        })
    }
}
