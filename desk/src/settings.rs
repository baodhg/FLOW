use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::transcripts::Source;
use serde_json::{Map, Value};

const OWNER_ONLY: u32 = 0o600;
const INTERFACE: &str = "interface";
const MAX_NAME_BYTES: usize = 64;
const MAX_VALUE_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug)]
pub struct SettingsFile {
    path: PathBuf,
    turn: Arc<Mutex<()>>,
}

impl SettingsFile {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            turn: Arc::default(),
        }
    }

    pub fn from_user() -> Self {
        Self::new(user_path())
    }

    pub fn read(&self) -> Result<Map<String, Value>> {
        let contents = match fs::read_to_string(&self.path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
            Err(error) => {
                return Err(Error::new(
                    ErrorCode::WorkspaceUnreadable,
                    format!("cannot read the settings file {}", self.path.display()),
                )
                .caused_by(error));
            }
        };
        serde_json::from_str(&contents).map_err(|error| {
            Error::new(
                ErrorCode::InvalidArgument,
                format!(
                    "the settings file {} is broken at line {}, column {}; it was left unchanged",
                    self.path.display(),
                    error.line(),
                    error.column()
                ),
            )
            .caused_by(error)
        })
    }

    pub fn change(&self, edit: impl FnOnce(&mut Map<String, Value>) -> Result<()>) -> Result<()> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let before = self.read()?;
        let mut after = before.clone();
        edit(&mut after)?;
        if after == before {
            return Ok(());
        }
        self.replace(&after)
    }

    pub fn usage_sources(&self) -> Result<Vec<Source>> {
        let values = usage_values(&self.read()?)?;
        Ok(Source::ALL
            .into_iter()
            .filter(|s| values.get(s.agent()).and_then(Value::as_bool) == Some(true))
            .collect())
    }
    pub fn set_usage_source(&self, source: Source, enabled: bool) -> Result<()> {
        self.change(|settings| {
            let mut values = usage_values(settings)?;
            if enabled {
                values.insert(source.agent().into(), Value::Bool(true));
            } else {
                values.remove(source.agent());
            }
            if values.is_empty() {
                settings.remove("usage_sources");
            } else {
                settings.insert("usage_sources".into(), Value::Object(values));
            }
            Ok(())
        })
    }

    pub fn interface(&self) -> Result<Map<String, Value>> {
        match self.read()?.remove(INTERFACE) {
            None => Ok(Map::new()),
            Some(Value::Object(values)) => Ok(values),
            Some(_) => Err(not_an_object()),
        }
    }

    pub fn set_interface(&self, name: &str, value: Value) -> Result<()> {
        require(
            !name.is_empty()
                && name.len() <= MAX_NAME_BYTES
                && name
                    .chars()
                    .all(|character| character.is_ascii_lowercase() || "-_.".contains(character)),
            ErrorCode::InvalidArgument,
            || format!("{name:?} is not a name for an interface setting"),
        )?;
        require(
            value.to_string().len() <= MAX_VALUE_BYTES,
            ErrorCode::InvalidArgument,
            || format!("the value of {name} is larger than {MAX_VALUE_BYTES} bytes"),
        )?;
        self.change(|settings| {
            let mut values = match settings.remove(INTERFACE) {
                None => Map::new(),
                Some(Value::Object(values)) => values,
                Some(_) => return Err(not_an_object()),
            };
            if value.is_null() {
                values.remove(name);
            } else {
                values.insert(name.to_owned(), value);
            }
            if !values.is_empty() {
                settings.insert(INTERFACE.to_owned(), Value::Object(values));
            }
            Ok(())
        })
    }

    fn replace(&self, settings: &Map<String, Value>) -> Result<()> {
        let folder = self.path.parent().unwrap_or(Path::new("."));
        let failed = |what: &str| format!("cannot {what} in {}", folder.display());
        let internal = |what: &str, error: io::Error| {
            Error::new(ErrorCode::Internal, failed(what)).caused_by(error)
        };
        fs::create_dir_all(folder).map_err(|error| internal("create the folder", error))?;
        let mut contents = serde_json::to_vec_pretty(settings).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot encode the settings").caused_by(error)
        })?;
        contents.push(b'\n');
        let temporary = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        let written = write_private(&temporary, &contents)
            .map_err(|error| internal("write the settings", error))
            .and_then(|()| {
                fs::rename(&temporary, &self.path)
                    .map_err(|error| internal("replace the settings", error))
            });
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        written
    }
}

fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(OWNER_ONLY)
        .open(path)?;
    file.write_all(contents)
}

fn usage_values(settings: &Map<String, Value>) -> Result<Map<String, Value>> {
    match settings.get("usage_sources") {
        None => Ok(Map::new()),
        Some(Value::Object(values)) => {
            for source in Source::ALL {
                require(
                    values.get(source.agent()).is_none_or(Value::is_boolean),
                    ErrorCode::InvalidArgument,
                    || format!("usage_sources.{} must be a boolean", source.agent()),
                )?;
            }
            Ok(values.clone())
        }
        _ => Err(Error::new(
            ErrorCode::InvalidArgument,
            "usage_sources must be an object",
        )),
    }
}

fn not_an_object() -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        "the interface part of the settings file is not an object; it was left unchanged",
    )
}

fn user_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    if cfg!(target_os = "macos") {
        return home.join("Library/Application Support/FLOW/settings.json");
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("flow/settings.json")
}
