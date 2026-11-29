//! The window file: how the settings window looks, beside the settings but apart from them, since a new look is kept
//! the moment it is picked, without Save.

use std::path::PathBuf;

use alerts_application::Theme;
use serde::{Deserialize, Serialize};

use crate::files::{read_if_present, without_bom, write_whole};

#[derive(Debug, Clone)]
pub struct WindowFile {
    path: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum WindowFileError {
    #[error("the window file could not be read")]
    Unreadable(#[source] std::io::Error),
    #[error("the window file could not be written")]
    Unwritable(#[source] std::io::Error),
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Contents {
    #[serde(default)]
    theme: Option<String>,
}

const LIGHT: &str = "light";
const DARK: &str = "dark";

impl WindowFile {
    pub const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The theme the person picked, or `None` to follow Windows. A damaged file is read as no pick: a look is not
    /// worth an error, and the next pick writes the file again.
    pub fn theme(&self) -> Result<Option<Theme>, WindowFileError> {
        let Some(data) = read_if_present(&self.path).map_err(WindowFileError::Unreadable)? else {
            return Ok(None);
        };
        let contents: Contents = serde_json::from_slice(without_bom(&data)).unwrap_or_default();
        Ok(match contents.theme.as_deref() {
            Some(LIGHT) => Some(Theme::Light),
            Some(DARK) => Some(Theme::Dark),
            _ => None,
        })
    }

    pub fn set_theme(&self, theme: Theme) -> Result<(), WindowFileError> {
        let name = match theme {
            Theme::Light => LIGHT,
            Theme::Dark => DARK,
        };
        let contents = Contents {
            theme: Some(name.to_owned()),
        };
        // Serializing a struct of one string cannot fail.
        let data = serde_json::to_vec(&contents).unwrap_or_default();
        write_whole(&self.path, &data).map_err(WindowFileError::Unwritable)
    }
}

#[cfg(test)]
mod tests;
