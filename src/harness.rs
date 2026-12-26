use std::path::{Path, PathBuf};
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::process;
use crate::workspace::redact_harness;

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
        Self::read_with(program, None, workspace, task, paths)
    }

    pub fn read_with(
        program: &Path,
        search_path: Option<&str>,
        workspace: &Path,
        task: &str,
        paths: &[String],
    ) -> Self {
        let mut environment = vec![("DO_NOT_TRACK", "1")];
        environment.extend(search_path.map(|path| ("PATH", path)));
        let run =
            |args: &[&str]| process::run_with(program, args, workspace, TIME_LIMIT, &environment);
        let version = match run(&["--version"]) {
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
        let task = format!("--task={task}");
        let mut args = vec!["brief", "--json", task.as_str()];
        for path in paths {
            args.extend(["--path", path]);
        }
        match run(&args) {
            Ok(finished) if finished.success => match serde_json::from_str(&finished.stdout) {
                Ok(brief) => Self::Ready { version, brief },
                Err(error) => Self::failed(&format!("unexpected brief format: {error}")),
            },
            Ok(finished) => Self::failed(&finished.stderr),
            Err(error) => Self::failed(&format!("{error:#}")),
        }
    }

    pub fn redact(&mut self) -> usize {
        let mut count = 0;
        let mut clean = |field: &mut String| {
            let (cleaned, hidden) = redact_harness(field);
            if hidden > 0 {
                *field = cleaned;
                count += hidden;
            }
        };
        match self {
            Self::Ready { version, brief } => {
                clean(version);
                for rule in &mut brief.rules {
                    for field in [
                        &mut rule.id,
                        &mut rule.severity,
                        &mut rule.title,
                        &mut rule.gist,
                        &mut rule.file,
                    ] {
                        clean(field);
                    }
                }
                for plan in &mut brief.plans {
                    for field in [
                        &mut plan.slug,
                        &mut plan.status,
                        &mut plan.next,
                        &mut plan.file,
                    ] {
                        clean(field);
                    }
                }
                for memory in &mut brief.memory {
                    for field in [&mut memory.name, &mut memory.description, &mut memory.file] {
                        clean(field);
                    }
                }
            }
            Self::NotInitialised { version } | Self::Unsupported { version } => clean(version),
            Self::Failed { reason } => clean(reason),
            Self::Missing => {}
        }
        count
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

pub fn profile_path(workspace: &Path) -> PathBuf {
    let marker: PathBuf = [".flow", "profile.json"].iter().collect();
    workspace.join(marker)
}

pub fn has_project_profile(workspace: &Path) -> std::io::Result<bool> {
    let profile = profile_path(workspace);
    match profile.symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Ok(info) if info.is_file() && profile.canonicalize()? == profile => Ok(true),
        Err(error) => Err(error),
        _ => Err(std::io::Error::other("invalid project profile")),
    }
}

pub fn is_initialised(workspace: &Path) -> bool {
    workspace
        .ancestors()
        .any(|directory| profile_path(directory).is_file())
}
