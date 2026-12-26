use flow_local::error::{ErrorCode, Result, require};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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

    pub(super) fn arguments(self, family: Option<Family>) -> Vec<String> {
        let fast = self == Self::Fast;
        match family {
            _ if self.inherited() => vec![],
            Some(Family::Codex) => {
                let tier = if fast { "priority" } else { "default" };
                vec!["-c".into(), format!("service_tier={tier}")]
            }
            Some(Family::Claude) => vec!["--settings".into(), format!(r#"{{"fastMode":{fast}}}"#)],
            _ => vec![],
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
        arguments: &[String],
    ) -> Self {
        let flags = Family::of(agent).and_then(Family::options);
        let typed = options(arguments);
        let value = |choice, saved: &Option<String>| {
            let flags = flags?;
            match typed.iter().rev().find(|o| (flags.sets)(choice, o)) {
                Some(o) => o.config().map(|(_, v)| v).or(o.value).map(str::to_owned),
                None => saved.clone(),
            }
        };
        Self {
            model: value(Choice::Model, &agent.model),
            effort: value(Choice::Effort, &agent.effort),
            speed: agent.speed,
            permission: flags
                .filter(|f| !typed.iter().any(|o| (f.sets)(Choice::Permission, o)))
                .map(|_| permission),
            confirmed: false,
            conflict: typed
                .iter()
                .any(|o| o.name == "--settings" || matches!(o.config(), Some(("service_tier", _))))
                || flags.is_some_and(|f| {
                    [Choice::Model, Choice::Effort]
                        .iter()
                        .any(|choice| typed.iter().filter(|o| (f.sets)(*choice, o)).count() > 1)
                }),
            custom_profile: !agent.environment.is_empty()
                || typed.iter().any(|o| {
                    matches!(
                        o.name,
                        "-p" | "--profile"
                            | "--settings"
                            | "--setting-sources"
                            | "--oss"
                            | "--local-provider"
                    ) || matches!(
                        o.config(),
                        Some(("model_provider" | "profile" | "model_providers", _))
                    )
                }),
        }
    }

    pub(crate) fn check(&self, agent: &AgentDefinition, catalog: &[ModelOption]) -> Result<()> {
        let family = Family::of(agent);
        let model = catalog.iter().find(|m| Some(&m.id) == self.model.as_ref());
        if let Some(effort) = &self.effort {
            if let Some(levels) = model.and_then(|m| m.efforts.as_ref()) {
                require(levels.contains(effort), ErrorCode::InvalidArgument, || {
                    format!(
                        "model {} does not support this effort level",
                        self.model.as_deref().unwrap_or_default()
                    )
                })?;
            } else if agent.effort.as_ref() == Some(effort) {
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
        require(
            !self.conflict && matches!(family, Some(Family::Claude | Family::Codex)),
            ErrorCode::InvalidArgument,
            || "speed is unsupported or conflicts with agent arguments".into(),
        )?;
        if self.speed == Speed::Fast {
            let supported = match family {
                Some(Family::Claude) => model.and_then(|m| m.fast_mode) == Some(true),
                Some(Family::Codex) => model
                    .and_then(|m| m.service_tiers.as_ref())
                    .is_some_and(|tiers| tiers.iter().any(|t| t == "priority")),
                _ => false,
            };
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
