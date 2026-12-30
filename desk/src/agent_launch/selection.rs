use flow_local::error::Result;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::adapter::{LaunchOptions, Override};
use super::{AgentProfile, Choice, Family, Permission, options};
use crate::agent_launch::AgentDefinition;
use crate::model_catalog::ModelOption;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    #[default]
    Inherit,
    Standard,
    Fast,
}

impl Speed {
    pub(crate) fn inherited(&self) -> bool {
        *self == Self::Inherit
    }
}

#[derive(Default)]
pub(super) struct Overrides<'a> {
    permission: bool,
    model: Option<Option<&'a str>>,
    effort: Option<Option<&'a str>>,
    conflict: bool,
    pub(super) profile: bool,
}

impl<'a> Overrides<'a> {
    pub fn parse(flags: Option<&LaunchOptions>, arguments: &'a [String]) -> Self {
        let mut result = Self::default();
        if let Some(flags) = flags {
            for option in options(arguments) {
                match (flags.classify)(option) {
                    Override::Permission => result.permission = true,
                    Override::Model(v) => result.conflict |= result.model.replace(v).is_some(),
                    Override::Effort(v) => result.conflict |= result.effort.replace(v).is_some(),
                    Override::Speed => result.conflict = true,
                    Override::Settings => {
                        result.conflict = true;
                        result.profile = true;
                    }
                    Override::Profile => result.profile = true,
                    Override::Other => {}
                }
            }
        }
        result
    }

    pub fn sets(&self, choice: Choice) -> bool {
        match choice {
            Choice::Permission => self.permission,
            Choice::Model => self.model.is_some(),
            Choice::Effort => self.effort.is_some(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    #[default]
    Requested,
    LastRead,
    InUse,
}

impl Origin {
    pub(crate) fn no_longer_in_use(self) -> Self {
        match self {
            Self::InUse => Self::LastRead,
            origin => origin,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Selection {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub speed: Speed,
    pub permission: Option<Permission>,
    #[serde(default)]
    pub model_origin: Origin,
    #[serde(default)]
    pub effort_origin: Origin,
    #[serde(skip)]
    pub(super) conflict: bool,
    #[serde(skip)]
    pub(crate) custom_profile: bool,
}

impl Selection {
    pub(super) fn from_definition(
        agent: &AgentDefinition,
        permission: Permission,
        typed: Overrides<'_>,
        supported: bool,
    ) -> Self {
        Self {
            model: typed
                .model
                .unwrap_or(agent.model.as_deref())
                .map(str::to_owned),
            effort: typed
                .effort
                .unwrap_or(agent.effort.as_deref())
                .map(str::to_owned),
            speed: agent.speed,
            permission: (supported && !typed.permission).then_some(permission),
            model_origin: Origin::Requested,
            effort_origin: Origin::Requested,
            conflict: typed.conflict,
            custom_profile: typed.profile || !AgentProfile::covers(agent),
        }
    }

    pub(crate) fn lose_sight(&mut self) {
        self.model_origin = self.model_origin.no_longer_in_use();
        self.effort_origin = self.effort_origin.no_longer_in_use();
    }

    pub(crate) fn has_last_read(&self) -> bool {
        [self.model_origin, self.effort_origin].contains(&Origin::LastRead)
    }

    pub(crate) fn needs_model(&self) -> bool {
        self.model.is_some() && (self.effort.is_some() || self.speed == Speed::Fast)
    }

    pub(crate) fn check(&self, agent: &AgentDefinition, model: Option<&ModelOption>) -> Result<()> {
        AgentProfile::validate(AgentProfile::configured(agent))?;
        self.resolve(Family::of(agent), model).check(&agent.name)
    }
}
