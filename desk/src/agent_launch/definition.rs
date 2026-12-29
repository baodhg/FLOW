use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use flow_local::error::{Error, ErrorCode, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Family, Permission, Speed};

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

impl AgentSettings {
    pub fn definitions(&self) -> Vec<AgentDefinition> {
        let missing = Family::defaults()
            .filter(|(name, _)| !self.agents.iter().any(|agent| agent.name == *name))
            .map(|(name, provider)| AgentDefinition::new(name, Path::new(name), provider));
        self.agents.iter().cloned().chain(missing).collect()
    }

    pub(crate) fn definition(&self, name: &str) -> Result<AgentDefinition> {
        self.definitions()
            .into_iter()
            .find(|agent| agent.name == name)
            .ok_or_else(|| Error::new(ErrorCode::InvalidArgument, "agent is not configured"))
    }

    pub(crate) fn replace(&mut self, definition: AgentDefinition) {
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
