use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::runtime::LoopbackEndpoint;
use flow_local::transcripts::Source;
use serde_json::{Map, Value};

use crate::private_file::replace_json;

const PATIENCE: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_millis(5);
const INTERFACE: &str = "interface";
const MODEL_ENDPOINT: &str = "model.endpoint";
const DEFAULT_MODEL_ENDPOINT: &str = "127.0.0.1:8080";
const UPDATE_CHECKS: &str = "update_checks";
const CONNECTION_CHECKS: &str = "connection_checks";
const PULL_WATCH: &str = "pull_watch";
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

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn beside(&self, name: &str) -> PathBuf {
        self.path.with_file_name(name)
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
        let _file = self.lock()?;
        let before = self.read()?;
        let mut after = before.clone();
        edit(&mut after)?;
        if after == before {
            return Ok(());
        }
        replace_json(&self.path, "settings", &after)
    }

    pub(crate) fn lock(&self) -> Result<File> {
        let folder = self.path.parent().unwrap_or(Path::new("."));
        let failed = |error: io::Error| {
            let reason = format!("cannot lock the settings folder {}", folder.display());
            Error::new(ErrorCode::Internal, reason).caused_by(error)
        };
        fs::create_dir_all(folder).map_err(failed)?;
        let file = File::open(folder).map_err(failed)?;
        let started = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(TryLockError::WouldBlock) if started.elapsed() < PATIENCE => {
                    thread::sleep(RETRY);
                }
                Err(TryLockError::WouldBlock) => {
                    return Err(Error::new(
                        ErrorCode::Internal,
                        "another FLOW window is still saving in the settings folder; try again",
                    ));
                }
                Err(TryLockError::Error(error)) => return Err(failed(error)),
            }
        }
    }

    pub fn update_checks(&self) -> Result<bool> {
        enabled(&self.read()?, UPDATE_CHECKS)
    }

    pub fn connection_checks(&self) -> Result<bool> {
        let settings = self.read()?;
        Ok(settings.contains_key(CONNECTION_CHECKS) && enabled(&settings, CONNECTION_CHECKS)?)
    }

    pub fn set_connection_checks(&self, is_enabled: bool) -> Result<()> {
        self.change(|settings| {
            enabled(settings, CONNECTION_CHECKS)?;
            if is_enabled {
                settings.insert(CONNECTION_CHECKS.into(), Value::Bool(true));
            } else {
                settings.remove(CONNECTION_CHECKS);
            }
            Ok(())
        })
    }

    pub fn pull_watch(&self) -> Result<bool> {
        enabled(&self.read()?, PULL_WATCH)
    }

    pub fn set_pull_watch(&self, enabled: bool) -> Result<()> {
        self.set_enabled(PULL_WATCH, enabled)
    }

    pub fn set_update_checks(&self, enabled: bool) -> Result<()> {
        self.set_enabled(UPDATE_CHECKS, enabled)
    }

    fn set_enabled(&self, key: &str, is_enabled: bool) -> Result<()> {
        self.change(|settings| {
            enabled(settings, key)?;
            if is_enabled {
                settings.remove(key);
            } else {
                settings.insert(key.into(), Value::Bool(false));
            }
            Ok(())
        })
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

    pub fn model_endpoint(&self) -> Result<LoopbackEndpoint> {
        Self::endpoint_from(self.read()?.get(INTERFACE))
    }

    pub(crate) fn endpoint_from(interface: Option<&Value>) -> Result<LoopbackEndpoint> {
        let address = match interface {
            None => None,
            Some(Value::Object(values)) => values.get(MODEL_ENDPOINT),
            Some(_) => return Err(not_an_object()),
        };
        match address {
            None => DEFAULT_MODEL_ENDPOINT.parse(),
            Some(Value::String(address)) => address.parse(),
            Some(_) => Err(Error::new(
                ErrorCode::InvalidArgument,
                format!("{MODEL_ENDPOINT} must be an ip:port address"),
            )),
        }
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
}

fn enabled(settings: &Map<String, Value>, key: &str) -> Result<bool> {
    match settings.get(key) {
        None => Ok(true),
        Some(Value::Bool(enabled)) => Ok(*enabled),
        Some(_) => Err(Error::new(
            ErrorCode::InvalidArgument,
            format!("{key} must be a boolean"),
        )),
    }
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
