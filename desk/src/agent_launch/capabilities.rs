use flow_local::error::{ErrorCode, Result, require};
use serde::Serialize;

use super::{Family, ModelProbe, Permission, Selection, Speed};
use crate::model_catalog::ModelOption;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Discovery {
    None,
    Program,
    ModelServer,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryRecovery {
    None,
    Manual,
    ManualBackoff,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProviderCapabilities {
    pub model: Option<String>,
    pub verified: bool,
    pub efforts: Vec<String>,
    pub speeds: &'static [Speed],
    pub permissions: &'static [Permission],
    pub discovery: Discovery,
    pub discovery_recovery: DiscoveryRecovery,
    pub resume: bool,
}

pub(crate) struct Resolved<'a> {
    selection: &'a Selection,
    family: Option<Family>,
    model: Option<&'a ModelOption>,
}

impl Selection {
    pub(crate) fn resolve<'a>(
        &'a self,
        family: Option<Family>,
        verified: Option<&'a ModelOption>,
    ) -> Resolved<'a> {
        Resolved {
            selection: self,
            family,
            model: verified,
        }
    }
}

impl Resolved<'_> {
    fn efforts(&self) -> impl Iterator<Item = &str> {
        let defaults = self
            .family
            .and_then(Family::options)
            .map_or(&[][..], |f| f.efforts);
        let levels = self.model.and_then(|m| m.efforts.as_deref());
        let fallback = if levels.is_none() { defaults } else { &[] };
        levels
            .unwrap_or_default()
            .iter()
            .map(String::as_str)
            .chain(fallback.iter().copied())
    }

    fn speeds(&self) -> &'static [Speed] {
        let options = self
            .family
            .and_then(Family::options)
            .and_then(|f| f.speed.as_ref());
        match options {
            None => &[Speed::Inherit],
            Some(_) if self.selection.conflict => &[Speed::Inherit],
            Some(speed)
                if !self.selection.custom_profile
                    && self.model.is_some_and(speed.supports_fast) =>
            {
                &[Speed::Inherit, Speed::Standard, Speed::Fast]
            }
            Some(_) => &[Speed::Inherit, Speed::Standard],
        }
    }

    pub(crate) fn report(&self) -> ProviderCapabilities {
        let adapter = self.family.map(Family::adapter);
        let (discovery, discovery_recovery) = match adapter.and_then(|a| a.probe) {
            Some(ModelProbe::Program { .. }) => (Discovery::Program, DiscoveryRecovery::Manual),
            Some(ModelProbe::ModelServer) => {
                (Discovery::ModelServer, DiscoveryRecovery::ManualBackoff)
            }
            None => (Discovery::None, DiscoveryRecovery::None),
        };
        ProviderCapabilities {
            model: self.selection.model.clone(),
            verified: self.model.is_some(),
            efforts: self.efforts().map(str::to_owned).collect(),
            speeds: self.speeds(),
            permissions: if self.selection.permission.is_some() {
                &[Permission::Ask, Permission::Auto, Permission::FullAccess]
            } else {
                &[]
            },
            discovery,
            discovery_recovery,
            resume: adapter.is_some_and(|a| a.resume.is_some()),
        }
    }

    pub(crate) fn check(&self, name: &str) -> Result<()> {
        if let Some(effort) = &self.selection.effort {
            require(
                self.efforts().any(|level| level == effort),
                ErrorCode::InvalidArgument,
                || {
                    if let Some(model) = self.model.filter(|m| m.efforts.is_some()) {
                        format!("model {} does not support this effort level", model.id)
                    } else {
                        format!("{name} does not have this effort level")
                    }
                },
            )?;
        }
        let speed = self.selection.speed;
        if speed.inherited() {
            return Ok(());
        }
        let supported = self.speeds();
        require(
            supported.contains(&Speed::Standard),
            ErrorCode::InvalidArgument,
            || "speed is unsupported or conflicts with agent arguments".into(),
        )?;
        require(
            supported.contains(&speed),
            ErrorCode::InvalidArgument,
            || {
                "fast mode requires a selected model with verified support. Refresh the model list or change speed".into()
            },
        )
    }
}
