//! What the program this one replaces, japan-emergency-alerts, saved: its settings, the alerts it already sent, and
//! when it last read JMA's feeds in full. Read once, on a first start, so a person who used it sets nothing up twice
//! and gets no alert twice.

use std::collections::BTreeMap;
use std::path::PathBuf;

use alerts_application::Settings;
use alerts_domain::{AlertId, Location, Prefecture};
use jiff::Timestamp;
use serde::Deserialize;

use crate::files::{read_if_present, without_bom};

/// The folder name the old program kept its files in, under the user's configuration folder.
pub const OLD_FOLDER: &str = "japan-emergency-alerts";
/// The old program counted no year before this as a real time; its "never" was year 1.
const FIRST_REAL_YEAR: i16 = 2000;

/// The old program's files.
#[derive(Debug, Clone)]
pub struct OldProgram {
    folder: PathBuf,
}

/// What the old program remembered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OldHistory {
    pub horizon: Option<Timestamp>,
    pub sent: Vec<(AlertId, Timestamp)>,
}

#[derive(Debug, thiserror::Error)]
pub enum OldProgramError {
    #[error("the old program's file could not be read")]
    Unreadable(#[source] std::io::Error),
    #[error("the old program's file is damaged")]
    Damaged(#[source] serde_json::Error),
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct OldSettings {
    webhook_url: String,
    location: String,
    min_intensity: String,
    popup: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct OldState {
    horizon: Option<Timestamp>,
    sent: BTreeMap<String, Timestamp>,
}

impl OldProgram {
    /// `folder` is the old program's own, such as `%APPDATA%\japan-emergency-alerts`.
    pub const fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Its settings as this program's, or `None` when it saved none.
    pub fn settings(&self) -> Result<Option<Settings>, OldProgramError> {
        let Some(old) = self.read::<OldSettings>("config.json")? else {
            return Ok(None);
        };
        // The old program's own defaults: Tokyo, and earthquake reports from 5-.
        let location = Location::parse(if old.location.trim().is_empty() {
            "Tokyo"
        } else {
            &old.location
        })
        .unwrap_or_else(|_| Location::of(Prefecture::from_code(13)).unwrap_or(Location::everywhere()));
        let min_intensity = if old.min_intensity.trim().is_empty() {
            "5-".to_owned()
        } else {
            old.min_intensity
        };
        Ok(Some(Settings {
            webhook: old.webhook_url,
            everywhere: location.is_everywhere(),
            prefectures: if location.is_everywhere() {
                vec![13]
            } else {
                location.prefectures().map(Prefecture::code).collect()
            },
            min_intensity,
            popup: old.popup,
            ..Settings::default()
        }))
    }

    /// What it remembered, or `None` when it remembered nothing.
    pub fn history(&self) -> Result<Option<OldHistory>, OldProgramError> {
        let Some(old) = self.read::<OldState>("state.json")? else {
            return Ok(None);
        };
        let horizon = old
            .horizon
            .filter(|horizon| horizon.to_zoned(jiff::tz::TimeZone::UTC).year() >= FIRST_REAL_YEAR);
        let sent = old
            .sent
            .into_iter()
            .filter_map(|(id, at)| AlertId::new(&id).ok().map(|id| (id, at)))
            .collect();
        Ok(Some(OldHistory { horizon, sent }))
    }

    fn read<T: serde::de::DeserializeOwned>(&self, name: &str) -> Result<Option<T>, OldProgramError> {
        let Some(data) = read_if_present(&self.folder.join(name)).map_err(OldProgramError::Unreadable)? else {
            return Ok(None);
        };
        serde_json::from_slice(without_bom(&data))
            .map(Some)
            .map_err(OldProgramError::Damaged)
    }
}

#[cfg(test)]
mod tests;
