//! The settings file: JSON beside the history, readable and fixable by hand.

use std::future::ready;
use std::path::PathBuf;

use alerts_application::{Language, Settings, SettingsStore, SettingsStoreError};
use serde::{Deserialize, Serialize};

use crate::files::{read_if_present, without_bom, write_whole};

/// Settings kept in a JSON file. A setting the file leaves out takes its default, and one it does not know is
/// ignored, so a file from another version still loads.
#[derive(Debug, Clone)]
pub struct SettingsFile {
    path: PathBuf,
}

/// The file's shape. The field names are a contract with every file already saved.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct Contents {
    webhook_url: String,
    everywhere: bool,
    prefectures: Vec<u8>,
    min_intensity: String,
    popup: bool,
    tray_icon: bool,
    heartbeat_hours: u32,
    language: String,
}

impl Default for Contents {
    fn default() -> Self {
        Self::from(&Settings::default())
    }
}

impl From<&Settings> for Contents {
    fn from(settings: &Settings) -> Self {
        Self {
            webhook_url: settings.webhook.clone(),
            everywhere: settings.everywhere,
            prefectures: settings.prefectures.clone(),
            min_intensity: settings.min_intensity.clone(),
            popup: settings.popup,
            tray_icon: settings.tray_icon,
            heartbeat_hours: settings.heartbeat_hours,
            language: language_code(settings.language).to_owned(),
        }
    }
}

impl From<Contents> for Settings {
    fn from(contents: Contents) -> Self {
        Self {
            webhook: contents.webhook_url,
            everywhere: contents.everywhere,
            prefectures: contents.prefectures,
            min_intensity: contents.min_intensity,
            popup: contents.popup,
            tray_icon: contents.tray_icon,
            heartbeat_hours: contents.heartbeat_hours,
            language: if contents.language == "ja" {
                Language::Japanese
            } else {
                Language::English
            },
        }
    }
}

const fn language_code(language: Language) -> &'static str {
    match language {
        Language::English => "en",
        Language::Japanese => "ja",
    }
}

impl SettingsFile {
    pub const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The saved settings, read now: for a caller that has no async runtime yet, as a program starting up.
    pub fn load_now(&self) -> Result<Option<Settings>, SettingsStoreError> {
        self.read()
    }

    /// Saves the settings now, with no check: for importing settings this program did not make.
    pub fn save_now(&self, settings: &Settings) -> Result<(), SettingsStoreError> {
        self.write(settings)
    }

    fn read(&self) -> Result<Option<Settings>, SettingsStoreError> {
        let Some(data) = read_if_present(&self.path).map_err(|e| SettingsStoreError::Unreadable(e.into()))? else {
            return Ok(None);
        };
        let contents: Contents =
            serde_json::from_slice(without_bom(&data)).map_err(|e| SettingsStoreError::Damaged(e.into()))?;
        Ok(Some(contents.into()))
    }

    fn write(&self, settings: &Settings) -> Result<(), SettingsStoreError> {
        let mut data = serde_json::to_vec_pretty(&Contents::from(settings))
            .map_err(|e| SettingsStoreError::Unwritable(e.into()))?;
        data.push(b'\n');
        write_whole(&self.path, &data).map_err(|e| SettingsStoreError::Unwritable(e.into()))
    }
}

impl SettingsStore for SettingsFile {
    fn load(&self) -> impl Future<Output = Result<Option<Settings>, SettingsStoreError>> + Send {
        ready(self.read())
    }

    fn save(&self, settings: &Settings) -> impl Future<Output = Result<(), SettingsStoreError>> + Send {
        ready(self.write(settings))
    }
}

#[cfg(test)]
mod tests;
