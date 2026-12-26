use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flow_local::error::{Error, ErrorCode, Result};
use flow_local::runtime::{LlamaServer, LoopbackEndpoint};

use super::registry::{AgentDefinition, AgentSettings};
use crate::agent_launch::{Family, Launch, ModelProbe};
use crate::model_catalog::ModelOption;
use crate::search_path::SearchPath;
use crate::settings::SettingsFile;

const CAPABILITY_LIFETIME: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, PartialEq)]
struct ProgramStamp {
    executable: PathBuf,
    modified: SystemTime,
    inode: u64,
}

impl ProgramStamp {
    fn read(program: &Path) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        let metadata = program.metadata().ok()?;
        Some(Self {
            executable: program.to_owned(),
            modified: metadata.modified().ok()?,
            inode: metadata.ino(),
        })
    }
}

#[derive(Clone, PartialEq)]
enum CatalogTarget {
    Program(Option<ProgramStamp>),
    Server(std::result::Result<LoopbackEndpoint, String>),
}

impl CatalogTarget {
    fn of(agent: &AgentDefinition, settings: &AgentSettings, path: &SearchPath) -> Self {
        match Family::of(agent).and_then(|f| f.adapter().probe) {
            Some(ModelProbe::ModelServer) => Self::Server(
                SettingsFile::endpoint_from(settings.other.get("interface")).map_err(reason),
            ),
            _ => Self::Program(
                path.locate(&agent.program)
                    .and_then(|p| ProgramStamp::read(&p)),
            ),
        }
    }

    fn discover(&self, agent: &AgentDefinition) -> std::result::Result<Snapshot, String> {
        let (source, models) = match self {
            Self::Server(endpoint) => {
                let endpoint = endpoint.clone()?;
                let models = LlamaServer::new(endpoint).models().map_err(reason)?;
                (
                    format!("model server {endpoint}"),
                    models.into_iter().map(ModelOption::named).collect(),
                )
            }
            Self::Program(stamp) => {
                let Some((family, ModelProbe::Program(probe))) =
                    Family::of(agent).and_then(|f| Some((f, f.adapter().probe?)))
                else {
                    return Err("model discovery is not supported for this agent".into());
                };
                let stamp = stamp.as_ref().ok_or_else(|| {
                    format!(
                        "the saved agent program {} was not found in PATH",
                        agent.program.display()
                    )
                })?;
                let models = probe(&stamp.executable)?;
                if ProgramStamp::read(&stamp.executable).as_ref() != Some(stamp) {
                    return Err("the agent program changed during model discovery".into());
                }
                (format!("{} CLI", family.name()), models)
            }
        };
        Snapshot::new(source, models)
    }
}

fn reason(error: Error) -> String {
    std::iter::once(error.to_string())
        .chain(error.causes())
        .collect::<Vec<_>>()
        .join(": ")
}

pub(super) struct Snapshot {
    pub(super) source: String,
    pub(super) models: Vec<ModelOption>,
    index: HashMap<String, usize>,
    pub(super) refreshed_at_ms: u64,
    created: Instant,
}

impl Snapshot {
    fn new(source: String, models: Vec<ModelOption>) -> std::result::Result<Self, String> {
        let mut index = HashMap::with_capacity(models.len());
        for (position, model) in models.iter().enumerate() {
            if index.insert(model.id.clone(), position).is_some() {
                return Err("model catalog contains a duplicate model ID".into());
            }
        }
        let refreshed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| {
                duration.as_millis().min(u128::from(u64::MAX)) as u64
            });
        Ok(Self {
            source,
            models,
            index,
            refreshed_at_ms,
            created: Instant::now(),
        })
    }

    pub(super) fn selected(&self, launch: &Launch) -> Option<&ModelOption> {
        let position = self.index.get(launch.selection.model.as_ref()?)?;
        self.models.get(*position)
    }
}

struct Refresh {
    target: CatalogTarget,
    result: OnceLock<std::result::Result<Arc<Snapshot>, String>>,
}

#[derive(Clone, Default)]
pub(super) struct ModelCatalog {
    program: PathBuf,
    target: Option<CatalogTarget>,
    pub(super) snapshot: Option<Arc<Snapshot>>,
    pending: Option<Arc<Refresh>>,
    pub(super) error: Option<String>,
}

impl ModelCatalog {
    fn begin_refresh(&mut self, program: &Path, target: CatalogTarget) -> Arc<Refresh> {
        if self.program != program
            || (matches!(target, CatalogTarget::Server(_)) && self.target.as_ref() != Some(&target))
        {
            *self = Self {
                program: program.to_owned(),
                target: Some(target.clone()),
                ..Self::default()
            };
        }
        if let Some(refresh) = &self.pending
            && refresh.target == target
        {
            return refresh.clone();
        }
        let refresh = Arc::new(Refresh {
            target,
            result: OnceLock::new(),
        });
        self.pending = Some(refresh.clone());
        refresh
    }

    fn finish_refresh(
        &mut self,
        refresh: &Arc<Refresh>,
        result: &std::result::Result<Arc<Snapshot>, String>,
    ) {
        if !self
            .pending
            .as_ref()
            .is_some_and(|p| Arc::ptr_eq(p, refresh))
        {
            return;
        }
        self.pending = None;
        self.target = Some(refresh.target.clone());
        match result {
            Ok(snapshot) => {
                self.snapshot = Some(snapshot.clone());
                self.error = None;
            }
            Err(error) => self.error = Some(error.clone()),
        }
    }

    pub(super) fn verified(&self, launch: &Launch, path: &SearchPath) -> Option<&Snapshot> {
        let snapshot = self.snapshot.as_deref()?;
        if self.error.is_some() || snapshot.created.elapsed() >= CAPABILITY_LIFETIME {
            return None;
        }
        match self.target.as_ref()? {
            CatalogTarget::Program(Some(stamp))
                if !launch.selection.custom_profile
                    && path
                        .locate(&self.program)
                        .and_then(|p| ProgramStamp::read(&p))
                        .as_ref()
                        == Some(stamp) =>
            {
                Some(snapshot)
            }
            CatalogTarget::Server(Ok(_)) => Some(snapshot),
            _ => None,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Catalogs(Arc<Mutex<HashMap<String, ModelCatalog>>>);

impl Catalogs {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, ModelCatalog>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn get(
        &self,
        agent: &AgentDefinition,
        settings: &AgentSettings,
        path: &SearchPath,
    ) -> Option<ModelCatalog> {
        let catalog = self.lock().get(&agent.name).cloned()?;
        if catalog.program != agent.program {
            return None;
        }
        if let Some(target @ CatalogTarget::Server(_)) = &catalog.target
            && *target != CatalogTarget::of(agent, settings, path)
        {
            return None;
        }
        Some(catalog)
    }

    pub(super) fn refresh(
        &self,
        name: &str,
        path: &SearchPath,
        settings: impl FnOnce() -> Result<AgentSettings>,
    ) -> Result<()> {
        let (definition, refresh) = {
            let mut catalogs = self.lock();
            let settings = settings()?;
            let definition = settings
                .definitions()
                .into_iter()
                .find(|agent| agent.name == name)
                .ok_or_else(|| {
                    Error::new(
                        ErrorCode::InvalidArgument,
                        format!("agent {name} does not exist"),
                    )
                })?;
            let target = CatalogTarget::of(&definition, &settings, path);
            let refresh = catalogs
                .entry(name.to_owned())
                .or_default()
                .begin_refresh(&definition.program, target);
            (definition, refresh)
        };
        let result = refresh
            .result
            .get_or_init(|| refresh.target.discover(&definition).map(Arc::new));
        if let Some(catalog) = self.lock().get_mut(name) {
            catalog.finish_refresh(&refresh, result);
        }
        Ok(())
    }

    pub(super) fn check(
        &self,
        definition: &AgentDefinition,
        launch: &Launch,
        path: &SearchPath,
    ) -> Result<()> {
        let catalog = self.lock().get(&definition.name).cloned();
        let model = catalog
            .as_ref()
            .filter(|c| {
                c.program == definition.program
                    && matches!(c.target, Some(CatalogTarget::Program(_)))
            })
            .and_then(|c| c.verified(launch, path))
            .and_then(|s| s.selected(launch));
        launch.selection.check(definition, model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_launch::{Permission, Speed};

    #[test]
    fn chỉ_tin_năng_lực_đúng_mã_trước_khi_hết_hạn_và_trước_lỗi() {
        let program = std::env::current_exe().unwrap();
        let stamp = ProgramStamp::read(&program).unwrap();
        let mut agent = AgentDefinition::new("work", Path::new("claude"), "Anthropic");
        agent.model = Some("b".into());
        agent.speed = Speed::Fast;
        let launch = Launch::of(&agent, Permission::Ask);
        let mut snapshot = Snapshot::new(
            "test".into(),
            vec![
                ModelOption::named("a".into()),
                ModelOption {
                    fast_mode: Some(true),
                    ..ModelOption::named("b".into())
                },
            ],
        )
        .unwrap();
        let mut catalog = ModelCatalog {
            program,
            target: Some(CatalogTarget::Program(Some(stamp))),
            ..Default::default()
        };
        let path = SearchPath::inherited();
        let verify = |catalog: &ModelCatalog| {
            catalog
                .verified(&launch, &path)
                .and_then(|s| s.selected(&launch))
                .and_then(|m| m.fast_mode)
        };
        snapshot.created = Instant::now() - CAPABILITY_LIFETIME;
        catalog.snapshot = Some(Arc::new(snapshot));
        assert_eq!(verify(&catalog), None);
        let snapshot = Arc::get_mut(catalog.snapshot.as_mut().unwrap()).unwrap();
        snapshot.created = Instant::now();
        assert_eq!(verify(&catalog), Some(true));
        catalog.error = Some("discovery failed".into());
        assert_eq!(verify(&catalog), None);
    }
}
