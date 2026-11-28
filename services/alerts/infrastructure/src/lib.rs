//! Adapters for this service's ports. Each one turns its storage's or network's conditions into the application's
//! errors.

mod files;
mod history_file;
mod settings_file;
#[cfg(test)]
mod test_folder;

pub use history_file::{HistoryFile, HistoryFileError};
pub use settings_file::SettingsFile;
