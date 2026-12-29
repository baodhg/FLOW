use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::circuit::ModelCircuit;
use flow_local::error::{Error, ErrorCode, Result};
use flow_local::runtime::LoopbackEndpoint;

use crate::agent_launch::{AgentDefinition, AgentSettings};
use crate::agent_launch::{AgentProfile, Family, Launch, ModelProbe};
use crate::model_catalog::{AccountStatus, ModelOption};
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
        Self::from_metadata(program.to_owned(), program.metadata().ok()?)
    }

    fn locate(path: &SearchPath, program: &Path) -> Option<Self> {
        let (executable, metadata) = path.locate_file(program)?;
        Self::from_metadata(executable, metadata)
    }

    fn from_metadata(executable: PathBuf, metadata: std::fs::Metadata) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        Some(Self {
            executable,
            modified: metadata.modified().ok()?,
            inode: metadata.ino(),
        })
    }
}

#[derive(Clone, PartialEq)]
enum CatalogTarget {
    Program(Option<ProgramStamp>, AgentProfile),
    Server(std::result::Result<LoopbackEndpoint, String>),
}

impl CatalogTarget {
    fn of(agent: &AgentDefinition, settings: &AgentSettings, path: &SearchPath) -> Self {
        match Family::of(agent).and_then(|f| f.adapter().probe) {
            Some(ModelProbe::ModelServer) => Self::Server(
                SettingsFile::endpoint_from(settings.other.get("interface")).map_err(reason),
            ),
            _ => Self::Program(
                ProgramStamp::locate(path, &agent.program),
                AgentProfile::of(agent),
            ),
        }
    }

    fn matches_profile(&self, agent: &AgentDefinition) -> bool {
        matches!(self, Self::Program(_, profile) if *profile == AgentProfile::of(agent))
    }

    fn discover(
        &self,
        agent: &AgentDefinition,
        circuit: &ModelCircuit,
    ) -> std::result::Result<Snapshot, String> {
        let mut account = None;
        let (source, models) = match self {
            Self::Server(endpoint) => {
                let endpoint = endpoint.clone()?;
                let models = circuit.models(endpoint).map_err(reason)?;
                (
                    format!("model server {endpoint}"),
                    models.into_iter().map(ModelOption::named).collect(),
                )
            }
            Self::Program(stamp, profile) => {
                let Some((family, ModelProbe::Program { run: probe, .. })) =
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
                if profile.covered {
                    account = Some(AccountStatus::unknown("unavailable"));
                }
                let models = probe(&mut profile.command(&stamp.executable)?, account.as_mut())?;
                if ProgramStamp::read(&stamp.executable).as_ref() != Some(stamp) {
                    return Err("the agent program changed during model discovery".into());
                }
                (format!("{} CLI", family.name()), models)
            }
        };
        let mut snapshot = Snapshot::new(source, models)?;
        snapshot.account = account;
        Ok(snapshot)
    }
}

fn reason(error: Error) -> String {
    std::iter::once(error.to_string())
        .chain(error.causes())
        .collect::<Vec<_>>()
        .join(": ")
}

pub(super) struct Snapshot {
    pub(super) account: Option<AccountStatus>,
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
            account: None,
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
    fn begin_refresh(&mut self, program: &Path, refresh: Arc<Refresh>) {
        let target = &refresh.target;
        let same_source = match (&self.target, target) {
            (Some(CatalogTarget::Program(_, old)), CatalogTarget::Program(_, new)) => old == new,
            (Some(previous), _) => previous == target,
            _ => false,
        };
        if self.program != program || !same_source {
            *self = Self {
                program: program.to_owned(),
                target: Some(target.clone()),
                ..Self::default()
            };
        }
        self.pending = Some(refresh);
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
            CatalogTarget::Program(Some(stamp), _)
                if !launch.selection.custom_profile
                    && ProgramStamp::locate(path, &self.program).as_ref() == Some(stamp) =>
            {
                Some(snapshot)
            }
            CatalogTarget::Server(Ok(_)) => Some(snapshot),
            _ => None,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Catalogs {
    entries: Arc<Mutex<HashMap<String, ModelCatalog>>>,
    pub(super) circuit: ModelCircuit,
}

impl Catalogs {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, ModelCatalog>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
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
        let target = catalog.target.as_ref()?;
        let matches = match target {
            CatalogTarget::Program(..) => target.matches_profile(agent),
            CatalogTarget::Server(_) => *target == CatalogTarget::of(agent, settings, path),
        };
        matches.then_some(catalog)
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
            let shareable =
                matches!(&target, CatalogTarget::Program(Some(_), profile) if profile.covered);
            let refresh = catalogs
                .iter()
                .filter(|(key, catalog)| {
                    (shareable || key.as_str() == name) && catalog.program == definition.program
                })
                .filter_map(|(_, catalog)| catalog.pending.as_ref())
                .find(|pending| pending.target == target && pending.result.get().is_none())
                .cloned()
                .unwrap_or_else(|| {
                    Arc::new(Refresh {
                        target,
                        result: OnceLock::new(),
                    })
                });
            catalogs
                .entry(name.to_owned())
                .or_default()
                .begin_refresh(&definition.program, refresh.clone());
            (definition, refresh)
        };
        let result = refresh.result.get_or_init(|| {
            refresh
                .target
                .discover(&definition, &self.circuit)
                .map(Arc::new)
        });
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
        if !launch.selection.needs_model() {
            return launch.selection.check(definition, None);
        }
        let catalog = self.lock().get(&definition.name).cloned();
        let model = catalog
            .as_ref()
            .filter(|c| {
                c.program == definition.program
                    && c.target
                        .as_ref()
                        .is_some_and(|target| target.matches_profile(definition))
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
            target: Some(CatalogTarget::Program(
                Some(stamp),
                AgentProfile::of(&agent),
            )),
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

    fn cached_cli() -> (tempfile::TempDir, AgentDefinition, Catalogs) {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("claude");
        std::os::unix::fs::symlink(std::env::current_exe().unwrap(), &program).unwrap();
        let mut agent = AgentDefinition::new("alias", &program, "local");
        agent.model = Some("unit".into());
        let model = ModelOption {
            fast_mode: Some(true),
            efforts: Some(vec!["low".into()]),
            ..ModelOption::named("unit".into())
        };
        let catalog = ModelCatalog {
            target: Some(CatalogTarget::Program(
                ProgramStamp::read(&program),
                AgentProfile::of(&agent),
            )),
            program,
            snapshot: Some(Arc::new(
                Snapshot::new("fixture".into(), vec![model]).unwrap(),
            )),
            ..Default::default()
        };
        let catalogs = Catalogs::default();
        catalogs.lock().insert(agent.name.clone(), catalog);
        (directory, agent, catalogs)
    }

    #[test]
    #[ignore = "measures warm selection validation without launching the CLI"]
    fn đo_chi_phí_kiểm_lựa_chọn_khi_đã_có_danh_mục() {
        use std::hint::black_box;
        let (_directory, mut agent, catalogs) = cached_cli();
        let path = SearchPath::inherited();
        for (speed, effort) in [
            (Speed::Inherit, None),
            (Speed::Standard, None),
            (Speed::Inherit, Some("low")),
            (Speed::Fast, None),
        ] {
            agent.speed = speed;
            agent.effort = effort.map(str::to_owned);
            let launch = Launch::of(&agent, Permission::Ask);
            let check = || {
                catalogs
                    .check(black_box(&agent), black_box(&launch), &path)
                    .unwrap()
            };
            check();
            let mut samples = [0; 41];
            for sample in &mut samples {
                let start = Instant::now();
                for _ in 0..1000 {
                    check();
                }
                *sample = start.elapsed().as_nanos() / 1000;
            }
            samples.sort_unstable();
            println!(
                "{speed:?} effort={effort:?} ns/check median={} p95={}",
                samples[20], samples[38]
            );
        }
    }

    #[test]
    fn chỉ_cần_danh_mục_khi_model_có_thể_đổi_kết_quả_kiểm_tra() {
        let (_directory, mut agent, catalogs) = cached_cli();
        let path = SearchPath::inherited();
        for (speed, effort, needed, accepted) in [
            (Speed::Inherit, None, false, true),
            (Speed::Standard, None, false, true),
            (Speed::Fast, None, true, true),
            (Speed::Inherit, Some("high"), true, false),
        ] {
            agent.speed = speed;
            agent.effort = effort.map(str::to_owned);
            let launch = Launch::of(&agent, Permission::Ask);
            assert_eq!(launch.selection.needs_model(), needed);
            assert_eq!(catalogs.check(&agent, &launch, &path).is_ok(), accepted);
        }
        agent.model = None;
        agent.speed = Speed::Fast;
        let launch = Launch::of(&agent, Permission::Ask);
        assert!(!launch.selection.needs_model());
        assert!(catalogs.check(&agent, &launch, &path).is_err());
    }

    #[test]
    fn thay_tệp_cli_làm_mất_xác_nhận_chế_độ_nhanh() {
        let (_directory, mut agent, catalogs) = cached_cli();
        let path = SearchPath::inherited();
        agent.speed = Speed::Fast;
        let launch = Launch::of(&agent, Permission::Ask);
        catalogs.check(&agent, &launch, &path).unwrap();
        std::fs::remove_file(&agent.program).unwrap();
        std::fs::write(&agent.program, b"replacement").unwrap();
        assert!(catalogs.check(&agent, &launch, &path).is_err());
    }
}
