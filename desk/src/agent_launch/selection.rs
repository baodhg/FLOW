use flow_local::error::{ErrorCode, Result, require};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::adapter::{LaunchOptions, Override};
use super::{Choice, Family, Permission, options};
use crate::agents::AgentDefinition;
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
    profile: bool,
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

#[derive(Clone, Debug, Default, Serialize)]
pub struct Selection {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub speed: Speed,
    pub permission: Option<Permission>,
    pub confirmed: bool,
    #[serde(skip)]
    conflict: bool,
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
            confirmed: false,
            conflict: typed.conflict,
            custom_profile: !agent.environment.is_empty() || typed.profile,
        }
    }

    pub(crate) fn needs_model(&self) -> bool {
        self.model.is_some() && (self.effort.is_some() || self.speed == Speed::Fast)
    }

    pub(crate) fn check(&self, agent: &AgentDefinition, model: Option<&ModelOption>) -> Result<()> {
        let family = Family::of(agent);
        if let Some(effort) = &self.effort {
            if let Some(levels) = model.and_then(|m| m.efforts.as_ref()) {
                require(levels.contains(effort), ErrorCode::InvalidArgument, || {
                    format!(
                        "model {} does not support this effort level",
                        self.model.as_deref().unwrap_or_default()
                    )
                })?;
            } else {
                require(
                    family
                        .and_then(Family::options)
                        .is_some_and(|f| f.efforts.contains(&effort.as_str())),
                    ErrorCode::InvalidArgument,
                    || format!("{} does not have this effort level", agent.name),
                )?;
            }
        }
        if self.speed.inherited() {
            return Ok(());
        }
        let speed = family
            .and_then(Family::options)
            .and_then(|f| f.speed.as_ref());
        require(
            !self.conflict && speed.is_some(),
            ErrorCode::InvalidArgument,
            || "speed is unsupported or conflicts with agent arguments".into(),
        )?;
        if self.speed == Speed::Fast {
            let supported = speed.is_some_and(|speed| model.is_some_and(speed.supports_fast));
            require(
                supported && !self.custom_profile,
                ErrorCode::InvalidArgument,
                || {
                    "fast mode requires a selected model with verified support. Refresh the model list or change speed".into()
                },
            )?;
        }
        Ok(())
    }
}
