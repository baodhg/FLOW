use serde_json::{Map, Value};
use tauri::{AppHandle, Manager, Runtime};

use crate::settings::SettingsFile;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Vietnamese,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Vietnamese];

    pub fn chosen_in(interface: &Map<String, Value>) -> Self {
        match interface
            .get("settings")
            .and_then(|settings| settings.get("appearance.language"))
            .and_then(Value::as_str)
        {
            Some("vi") => Self::Vietnamese,
            _ => Self::English,
        }
    }

    pub fn of<R: Runtime>(app: &AppHandle<R>) -> Self {
        app.state::<SettingsFile>().interface().map_or_else(
            |error| {
                eprintln!("cannot read the interface language, using English: {error}");
                Self::English
            },
            |interface| Self::chosen_in(&interface),
        )
    }

    pub fn pick<T>(self, english: T, vietnamese: T) -> T {
        match self {
            Self::English => english,
            Self::Vietnamese => vietnamese,
        }
    }
}
