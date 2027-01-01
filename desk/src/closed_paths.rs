use std::collections::BTreeSet;
use std::path::{Component, Path};

use flow_local::error::{Error, ErrorCode, Result, require};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::agent_launch::Review;
use crate::language::Language;
use crate::settings::SettingsFile;

const KEY: &str = "closed_to_agents";
const MOST_PATHS: usize = 64;
const MOST_BYTES: usize = 256;
const DEFAULTS: [&str; 17] = [
    ".aws",
    ".azure",
    ".config/gcloud",
    ".docker/config.json",
    ".git-credentials",
    ".gnupg",
    ".kube",
    ".netrc",
    ".ssh",
    "Library/Application Support/Arc",
    "Library/Application Support/BraveSoftware",
    "Library/Application Support/Chromium",
    "Library/Application Support/Firefox",
    "Library/Application Support/Google/Chrome",
    "Library/Application Support/Microsoft Edge",
    "Library/Cookies",
    "Library/Safari",
];

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Changes {
    added: BTreeSet<String>,
    opened: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClosedPath {
    pub path: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClosedPaths {
    pub closed: Vec<ClosedPath>,
    pub opened: Vec<String>,
}

pub struct OpenReview {
    opened: Vec<String>,
}

impl Review for OpenReview {
    fn confirmation_label(&self, language: Language) -> &'static str {
        language.pick("Let Agents Read", "Cho agent đọc")
    }

    fn title(&self, language: Language) -> String {
        language
            .pick(
                "Let agents read these places?",
                "Cho agent đọc các nơi này?",
            )
            .to_owned()
    }

    fn text(&self, language: Language) -> String {
        let paths: Vec<_> = self.opened.iter().map(|path| format!("~/{path}")).collect();
        let note = language.pick(
            "Agents started from now on can read them. A cloud agent can send what it reads to the internet.",
            "Agent mở từ bây giờ đọc được các nơi này. Agent trên mây có thể gửi thứ nó đọc ra mạng.",
        );
        format!("{}\n\n{note}", paths.join("\n"))
    }

    fn is_unrestricted(&self) -> bool {
        true
    }
}

impl ClosedPaths {
    pub fn read(settings: &SettingsFile) -> Result<Self> {
        Ok(Self::of(&changes(&settings.read()?)?))
    }

    pub fn close(settings: &SettingsFile, path: &str) -> Result<Self> {
        let path = cleaned(path)?;
        Self::change(settings, |changes| {
            changes.opened.remove(&path);
            if !is_default(&path) {
                changes.added.insert(path);
            }
            require(
                changes.added.len() <= MOST_PATHS,
                ErrorCode::InvalidArgument,
                || format!("at most {MOST_PATHS} places can be added"),
            )
        })
    }

    pub fn open(
        settings: &SettingsFile,
        path: &str,
        confirm: impl FnOnce(&dyn Review) -> bool,
    ) -> Result<Self> {
        let now = Self::read(settings)?;
        require(
            now.closed.iter().any(|closed| closed.path == path),
            ErrorCode::InvalidArgument,
            || format!("~/{path} is not closed to agents"),
        )?;
        let review = OpenReview {
            opened: vec![path.to_owned()],
        };
        require(confirm(&review), ErrorCode::InvalidArgument, || {
            "the change was not confirmed, so nothing was saved".to_owned()
        })?;
        Self::change(settings, |changes| {
            changes.added.remove(path);
            if is_default(path) {
                changes.opened.insert(path.to_owned());
            }
            Ok(())
        })
    }

    fn change(
        settings: &SettingsFile,
        edit: impl FnOnce(&mut Changes) -> Result<()>,
    ) -> Result<Self> {
        let mut after = Changes::default();
        settings.change(|settings| {
            after = changes(settings)?;
            edit(&mut after)?;
            if after == Changes::default() {
                settings.remove(KEY);
            } else {
                settings.insert(KEY.to_owned(), serde_json::json!(after));
            }
            Ok(())
        })?;
        Ok(Self::of(&after))
    }

    fn of(changes: &Changes) -> Self {
        let defaults = DEFAULTS
            .iter()
            .filter(|path| !changes.opened.contains(**path))
            .map(|path| ClosedPath {
                path: (*path).to_owned(),
                is_default: true,
            });
        let added = changes.added.iter().map(|path| ClosedPath {
            path: path.clone(),
            is_default: false,
        });
        Self {
            closed: defaults.chain(added).collect(),
            opened: changes
                .opened
                .iter()
                .filter(|path| is_default(path))
                .cloned()
                .collect(),
        }
    }
}

fn is_default(path: &str) -> bool {
    DEFAULTS.contains(&path)
}

fn changes(settings: &Map<String, Value>) -> Result<Changes> {
    let Some(value) = settings.get(KEY) else {
        return Ok(Changes::default());
    };
    require(value.is_object(), ErrorCode::InvalidArgument, || {
        format!("{KEY} in the settings file must be an object")
    })?;
    let changes = Changes::deserialize(value).map_err(|error| {
        Error::new(
            ErrorCode::InvalidArgument,
            format!("{KEY} in the settings file cannot be read: {error}"),
        )
    })?;
    for path in changes.added.iter().chain(&changes.opened) {
        require(
            cleaned(path).is_ok_and(|cleaned| cleaned == *path),
            ErrorCode::InvalidArgument,
            || format!("{KEY} in the settings file has an unclear path: {path:?}"),
        )?;
    }
    Ok(changes)
}

fn cleaned(path: &str) -> Result<String> {
    let trimmed = path.trim();
    let inside = trimmed.strip_prefix("~/").unwrap_or(trimmed);
    let inside = inside.trim_end_matches('/');
    let is_plain = !matches!(inside, "" | "~")
        && inside.len() <= MOST_BYTES
        && !inside.chars().any(char::is_control)
        && !inside.contains("//")
        && !inside.split('/').any(|part| part == ".")
        && Path::new(inside)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    require(is_plain, ErrorCode::InvalidArgument, || {
        format!("{path:?} is not a path inside the home folder, such as ~/.ssh")
    })?;
    Ok(inside.to_owned())
}
