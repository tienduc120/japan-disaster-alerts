//! Where the program keeps its files: a folder of its own in the user's roaming application data.

use std::path::{Path, PathBuf};

use alerts_infrastructure::OLD_FOLDER;

/// The program's folder name.
pub const FOLDER: &str = "japan-disaster-alerts";

/// Every file the program keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFiles {
    pub folder: PathBuf,
    pub settings: PathBuf,
    pub history: PathBuf,
    pub status: PathBuf,
    pub log: PathBuf,
    /// How the settings window looks: kept apart from the settings, since it changes without Save.
    pub window: PathBuf,
    /// The folder of the program this one replaces, beside this one.
    pub old_program: PathBuf,
}

impl AppFiles {
    /// The files under the user's configuration folder, such as `%APPDATA%`.
    pub fn under(config: &Path) -> Self {
        let folder = config.join(FOLDER);
        Self {
            settings: folder.join("settings.json"),
            history: folder.join("history.json"),
            status: folder.join("status.json"),
            log: folder.join("log.txt"),
            window: folder.join("window.json"),
            old_program: config.join(OLD_FOLDER),
            folder,
        }
    }
}

#[cfg(test)]
mod tests;
