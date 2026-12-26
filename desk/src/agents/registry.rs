use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model_catalog::ModelOption;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::output::ErrorBody;
use flow_local::runtime::LlamaServer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::agent_launch::{
    AddedArguments, AgentChange, AgentChoices, Choice, Family, Launch, LaunchReview, ModelProbe,
    Permission, Review, Speed, changed_definition, choices_of,
};
use crate::search_path::SearchPath;
use crate::settings::SettingsFile;

#[derive(Clone, Deserialize, JsonSchema, PartialEq, Serialize)]
pub struct AgentDefinition {
    pub name: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub provider: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Speed::inherited")]
    pub speed: Speed,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<Permission>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, String>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl fmt::Debug for AgentDefinition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AgentDefinition")
            .field("name", &self.name)
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

impl AgentDefinition {
    pub fn new(name: &str, program: &Path, provider: &str) -> Self {
        Self {
            name: name.to_owned(),
            program: program.to_path_buf(),
            arguments: Vec::new(),
            provider: provider.to_owned(),
            enabled: false,
            model: None,
            effort: None,
            speed: Speed::Inherit,
            permission: None,
            environment: BTreeMap::new(),
            other: BTreeMap::new(),
        }
    }

    pub fn default_program(&self) -> Option<PathBuf> {
        Family::defaults()
            .any(|(name, provider)| self.name == name && self.provider == provider)
            .then(|| PathBuf::from(&self.name))
    }
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema, Serialize)]
pub struct AgentSettings {
    #[serde(default)]
    pub worktree_directory: Option<PathBuf>,
    #[serde(default)]
    pub agents: Vec<AgentDefinition>,
    #[serde(default)]
    pub agent_permission: Permission,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentInfo {
    pub name: String,
    pub provider: String,
    pub family: Option<Family>,
    pub enabled: bool,
    pub program_found: bool,
    pub program: String,
    pub default_program: Option<String>,
    pub command_line: String,
    pub speed: Speed,
    pub selection_error: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub permission: Option<Permission>,
    pub arguments: Vec<String>,
    pub environment: Vec<String>,
    pub choices: Option<AgentChoices>,
    pub model_catalog_source: String,
    pub model_catalog_refreshed_at_ms: Option<u64>,
    pub model_catalog_error: Option<String>,
    pub added: Vec<AddedArguments>,
    pub set_by_arguments: Vec<Choice>,
    pub is_unrestricted: bool,
    pub desk_sandbox: Option<String>,
    pub dropped_arguments: Vec<String>,
    pub replaced_environment: Vec<&'static str>,
    pub ignored_project_files: &'static [&'static str],
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentList {
    pub agents: Vec<AgentInfo>,
    pub permission: Permission,
    pub path_error: Option<ErrorBody>,
}

#[derive(Clone)]
pub struct AgentRegistry {
    file: SettingsFile,
    pub(crate) path: SearchPath,
    model_catalogs: Arc<Mutex<HashMap<String, ModelCatalog>>>,
}

#[derive(PartialEq)]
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

#[derive(Default)]
struct ModelCatalog {
    revision: u64,
    stamp: Option<ProgramStamp>,
    program: PathBuf,
    models: Option<Vec<ModelOption>>,
    source: String,
    refreshed_at_ms: Option<u64>,
    error: Option<String>,
}

impl ModelCatalog {
    fn current(&self, path: &SearchPath) -> bool {
        self.error.is_none()
            && self.stamp.as_ref().is_some_and(|stamp| {
                path.locate(&self.program)
                    .and_then(|p| ProgramStamp::read(&p))
                    .as_ref()
                    == Some(stamp)
            })
    }

    fn begin_refresh(&mut self, program: &Path) -> u64 {
        let revision = self.revision.wrapping_add(1);
        if self.program != program {
            *self = Self {
                program: program.to_owned(),
                ..Self::default()
            };
        }
        self.revision = revision;
        revision
    }

    fn finish_refresh(
        &mut self,
        revision: u64,
        result: std::result::Result<(String, Vec<ModelOption>), String>,
    ) {
        if self.revision != revision {
            return;
        }
        match result {
            Ok((source, models)) => {
                let refreshed_at_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |duration| {
                        duration.as_millis().min(u128::from(u64::MAX)) as u64
                    });
                self.models = Some(models);
                self.source = source;
                self.refreshed_at_ms = Some(refreshed_at_ms);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }
}

impl AgentRegistry {
    pub fn over(file: SettingsFile, path: SearchPath) -> Self {
        Self {
            file,
            path,
            model_catalogs: Arc::default(),
        }
    }

    pub fn settings_file(&self) -> &SettingsFile {
        &self.file
    }

    fn catalogs(&self) -> MutexGuard<'_, HashMap<String, ModelCatalog>> {
        self.model_catalogs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn list(&self) -> Result<AgentList> {
        let settings = self.settings()?;
        Ok(list_with_catalogs(&settings, &self.path, &self.catalogs()))
    }

    pub fn refresh_model_catalog(&self, name: &str) -> Result<AgentList> {
        let (definition, revision) = {
            let mut catalogs = self.catalogs();
            let definition = self
                .settings()?
                .definitions()
                .into_iter()
                .find(|agent| agent.name == name)
                .ok_or_else(|| {
                    Error::new(
                        ErrorCode::InvalidArgument,
                        format!("agent {name} does not exist"),
                    )
                })?;
            let revision = catalogs
                .entry(name.to_owned())
                .or_default()
                .begin_refresh(&definition.program);
            (definition, revision)
        };
        let mut stamp = None;
        let result = Family::of(&definition)
            .and_then(|family| Some((family, family.adapter().probe?)))
            .ok_or_else(|| "model discovery is not supported for this agent".to_owned())
            .and_then(|(family, probe)| {
                let probe = match probe {
                    ModelProbe::Program(probe) => probe,
                    ModelProbe::ModelServer => return self.served_models(),
                };
                let program = self.path.locate(&definition.program).ok_or_else(|| {
                    format!(
                        "the saved agent program {} was not found in PATH",
                        definition.program.display()
                    )
                })?;
                stamp = ProgramStamp::read(&program);
                let models = probe(&program)?;
                Ok((format!("{} CLI", family.name()), models))
            });
        if let Some(catalog) = self.catalogs().get_mut(name) {
            if catalog.revision == revision {
                catalog.stamp = stamp;
            }
            catalog.finish_refresh(revision, result);
        }
        self.list()
    }

    fn served_models(&self) -> std::result::Result<(String, Vec<ModelOption>), String> {
        self.file
            .model_endpoint()
            .and_then(|endpoint| {
                let models = LlamaServer::new(endpoint).models()?;
                Ok((
                    format!("model server {endpoint}"),
                    models.into_iter().map(ModelOption::named).collect(),
                ))
            })
            .map_err(|error| {
                std::iter::once(error.to_string())
                    .chain(error.causes())
                    .collect::<Vec<_>>()
                    .join(": ")
            })
    }

    pub fn settings(&self) -> Result<AgentSettings> {
        agent_settings(self.file.read()?)
    }

    fn change(&self, edit: impl FnOnce(&mut AgentSettings) -> Result<()>) -> Result<AgentSettings> {
        let mut changed = AgentSettings::default();
        self.file.change(|settings| {
            changed = agent_settings(settings.clone())?;
            edit(&mut changed)?;
            put(settings, "worktree_directory", &changed.worktree_directory)?;
            put(
                settings,
                "agents",
                &(!changed.agents.is_empty()).then_some(&changed.agents),
            )?;
            let permission = changed.agent_permission;
            put(
                settings,
                "agent_permission",
                &(permission != Permission::default()).then_some(permission),
            )
        })?;
        Ok(changed)
    }

    pub fn set_worktree_directory(&self, directory: &Path) -> Result<AgentSettings> {
        let directory = directory.canonicalize().map_err(|error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                "cannot open worktree directory",
            )
            .caused_by(error)
        })?;
        require(directory.is_dir(), ErrorCode::WorkspaceUnreadable, || {
            "worktree path is not a directory".to_owned()
        })?;
        self.change(|settings| {
            settings.worktree_directory = Some(directory);
            Ok(())
        })
    }

    pub fn set_agent_enabled(&self, name: &str, enabled: bool) -> Result<AgentSettings> {
        self.change(|settings| {
            let definition = settings.definition(name)?;
            require(
                !enabled || self.path.locate(&definition.program).is_some(),
                ErrorCode::InvalidArgument,
                || "the agent program was not found in PATH".to_owned(),
            )?;
            settings.replace(AgentDefinition {
                enabled,
                ..definition
            });
            Ok(())
        })
    }

    pub(super) fn check_selection(
        &self,
        definition: &AgentDefinition,
        launch: &Launch,
    ) -> Result<()> {
        let catalogs = self.catalogs();
        let models = verified_models(
            catalogs.get(&definition.name),
            definition,
            launch,
            &self.path,
        );
        launch.selection.check(definition, models)
    }

    pub fn save_launch(
        &self,
        change: &AgentChange,
        confirm: impl FnOnce(&LaunchReview) -> bool,
    ) -> Result<()> {
        let before = self.settings()?;
        let mut after = before.clone();
        let review = match change {
            AgentChange::Agent { name, .. } => {
                let current = before.definition(name)?;
                let changed = changed_definition(&current, change, &self.path)?;
                self.check_selection(&changed, &Launch::of(&changed, before.agent_permission))?;
                if changed == current {
                    return Ok(());
                }
                let review = LaunchReview::new([&changed], before.agent_permission, &self.path);
                after.replace(changed);
                review
            }
            AgentChange::AllAgents { permission } => {
                if before.agent_permission == *permission {
                    return Ok(());
                }
                after.agent_permission = *permission;
                let definitions = after.definitions();
                let moved = definitions.iter().filter(|definition| {
                    !Launch::of(definition, before.agent_permission)
                        .is_same_as(&Launch::of(definition, *permission))
                });
                LaunchReview::new(moved, *permission, &self.path)
            }
        };
        review.check_length()?;
        require(confirm(&review), ErrorCode::InvalidArgument, || {
            "the change was not confirmed, so nothing was saved".to_owned()
        })?;
        self.change(|settings| {
            require(
                settings.agents == before.agents
                    && settings.agent_permission == before.agent_permission,
                ErrorCode::InvalidArgument,
                || "the agent settings changed while this change was being confirmed".to_owned(),
            )?;
            settings.agents = after.agents;
            settings.agent_permission = after.agent_permission;
            Ok(())
        })?;
        Ok(())
    }
}

fn agent_settings(settings: Map<String, Value>) -> Result<AgentSettings> {
    serde_json::from_value(Value::Object(settings)).map_err(|error| {
        Error::new(ErrorCode::InvalidArgument, "the agent settings are invalid").caused_by(error)
    })
}

fn put(settings: &mut Map<String, Value>, name: &str, value: &impl Serialize) -> Result<()> {
    let value = serde_json::to_value(value).map_err(|error| {
        Error::new(ErrorCode::Internal, "cannot encode the agent settings").caused_by(error)
    })?;
    if value.is_null() {
        settings.remove(name);
    } else {
        settings.insert(name.to_owned(), value);
    }
    Ok(())
}

pub fn configured_agents(settings: &AgentSettings, path: &SearchPath) -> AgentList {
    list_with_catalogs(settings, path, &HashMap::new())
}

fn verified_models<'a>(
    catalog: Option<&'a ModelCatalog>,
    agent: &AgentDefinition,
    launch: &Launch,
    path: &SearchPath,
) -> &'a [ModelOption] {
    catalog
        .filter(|c| {
            c.program == agent.program && !launch.selection.custom_profile && c.current(path)
        })
        .and_then(|c| c.models.as_deref())
        .unwrap_or_default()
}

fn list_with_catalogs(
    settings: &AgentSettings,
    path: &SearchPath,
    catalogs: &HashMap<String, ModelCatalog>,
) -> AgentList {
    let agents = settings
        .definitions()
        .into_iter()
        .map(|agent| {
            let launch = Launch::of(&agent, settings.agent_permission);
            let catalog = catalogs
                .get(&agent.name)
                .filter(|c| c.program == agent.program);
            let models = verified_models(catalog, &agent, &launch, path);
            let mut choices = choices_of(&agent);
            let mut source = "FLOW built-in".to_owned();
            let mut refreshed = None;
            if let (Some(choices), Some(catalog)) = (&mut choices, catalog)
                && let Some(listed) = &catalog.models
            {
                choices.models = listed.iter().map(|m| m.id.clone()).collect();
                choices.model_options = if matches!(
                    Family::of(&agent).and_then(|f| f.adapter().probe),
                    Some(ModelProbe::ModelServer)
                ) {
                    listed.clone()
                } else {
                    models.to_vec()
                };
                source.clone_from(&catalog.source);
                refreshed = catalog.refreshed_at_ms;
            }
            AgentInfo {
                program_found: path.locate(&agent.program).is_some(),
                program: agent.program.to_string_lossy().into_owned(),
                default_program: agent
                    .default_program()
                    .map(|program| program.to_string_lossy().into_owned()),
                command_line: launch.command_line(),
                speed: agent.speed,
                selection_error: launch
                    .selection
                    .check(&agent, models)
                    .err()
                    .map(|e| e.to_string()),
                family: Family::of(&agent),
                choices,
                model_catalog_source: source,
                model_catalog_refreshed_at_ms: refreshed,
                model_catalog_error: catalog.and_then(|c| c.error.clone()),
                name: agent.name,
                provider: agent.provider,
                enabled: agent.enabled,
                model: agent.model,
                effort: agent.effort,
                permission: agent.permission,
                arguments: agent.arguments,
                environment: agent.environment.into_keys().collect(),
                added: launch.added,
                set_by_arguments: launch.set_by_arguments,
                is_unrestricted: launch.is_unrestricted,
                desk_sandbox: launch.desk_sandbox,
                dropped_arguments: launch.dropped_arguments,
                replaced_environment: launch.replaced_environment,
                ignored_project_files: launch.ignored_project_files,
            }
        })
        .collect();
    AgentList {
        agents,
        permission: settings.agent_permission,
        path_error: path.problem().cloned(),
    }
}

impl AgentSettings {
    pub fn definitions(&self) -> Vec<AgentDefinition> {
        let missing = Family::defaults()
            .filter(|(name, _)| !self.agents.iter().any(|agent| agent.name == *name))
            .map(|(name, provider)| AgentDefinition::new(name, Path::new(name), provider));
        self.agents.iter().cloned().chain(missing).collect()
    }

    pub(super) fn definition(&self, name: &str) -> Result<AgentDefinition> {
        self.definitions()
            .into_iter()
            .find(|agent| agent.name == name)
            .ok_or_else(|| Error::new(ErrorCode::InvalidArgument, "agent is not configured"))
    }

    fn replace(&mut self, definition: AgentDefinition) {
        let is_untouched = definition.default_program().is_some_and(|program| {
            definition == AgentDefinition::new(&definition.name, &program, &definition.provider)
        });
        let index = self
            .agents
            .iter()
            .position(|agent| agent.name == definition.name);
        match index {
            Some(index) if is_untouched => {
                self.agents.remove(index);
            }
            Some(index) => self.agents[index] = definition,
            None if is_untouched => {}
            None => self.agents.push(definition),
        }
    }
}
