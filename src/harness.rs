use std::path::{Path, PathBuf};
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::process;

const SUPPORTED_MAJOR: &str = "1";
const TIME_LIMIT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct Rule {
    pub id: String,
    pub severity: String,
    pub title: String,
    #[serde(default)]
    pub gist: String,
    pub file: String,
}

impl Rule {
    pub fn is_critical(&self) -> bool {
        self.severity.eq_ignore_ascii_case("critical")
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct Memory {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct Plan {
    pub slug: String,
    pub status: String,
    #[serde(default)]
    pub next: String,
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct Brief {
    pub rules: Vec<Rule>,
    pub memory: Vec<Memory>,
    pub plans: Vec<Plan>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Harness {
    Missing,
    NotInitialised { version: String },
    Unsupported { version: String },
    Failed { reason: String },
    Ready { version: String, brief: Brief },
}

impl Harness {
    pub fn read(program: &Path, workspace: &Path, task: &str, paths: &[String]) -> Self {
        let version = match process::run(program, &["--version"], workspace, TIME_LIMIT) {
            Ok(finished) if finished.success => finished.stdout.trim().to_owned(),
            Ok(finished) => return Self::failed(&finished.stderr),
            Err(error) if is_missing(&error) => return Self::Missing,
            Err(error) => return Self::failed(&format!("{error:#}")),
        };
        let number = version.rsplit(' ').next().unwrap_or_default();
        if number.trim_start_matches('v').split('.').next() != Some(SUPPORTED_MAJOR) {
            return Self::Unsupported { version };
        }
        if !is_initialised(workspace) {
            return Self::NotInitialised { version };
        }
        let mut args = vec!["brief", "--json", "--task", task];
        for path in paths {
            args.extend(["--path", path]);
        }
        match process::run(program, &args, workspace, TIME_LIMIT) {
            Ok(finished) if finished.success => match serde_json::from_str(&finished.stdout) {
                Ok(brief) => Self::Ready { version, brief },
                Err(error) => Self::failed(&format!("unexpected brief format: {error}")),
            },
            Ok(finished) => Self::failed(&finished.stderr),
            Err(error) => Self::failed(&format!("{error:#}")),
        }
    }

    pub fn brief(&self) -> Option<&Brief> {
        match self {
            Self::Ready { brief, .. } => Some(brief),
            _ => None,
        }
    }

    fn failed(reason: &str) -> Self {
        Self::Failed {
            reason: reason.trim().to_owned(),
        }
    }
}

fn is_missing(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|io| io.kind() == std::io::ErrorKind::NotFound)
}

fn is_initialised(workspace: &Path) -> bool {
    let marker: PathBuf = [".flow", "profile.json"].iter().collect();
    workspace
        .ancestors()
        .any(|directory| directory.join(&marker).is_file())
}
