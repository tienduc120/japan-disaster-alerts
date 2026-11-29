//! Adapters for this service's ports. Each one turns its storage's or network's conditions into the application's
//! errors.

pub mod eew;
mod errors;
mod files;
mod go_import;
mod history_file;
mod http;
pub mod jma;
mod message;
mod settings_file;
mod status_file;
#[cfg(test)]
mod test_clock;
#[cfg(test)]
mod test_folder;
#[cfg(test)]
mod test_server;
mod webhook;
mod window_file;

pub use go_import::{OLD_FOLDER, OldHistory, OldProgram, OldProgramError};
pub use history_file::{HistoryFile, HistoryFileError};
pub use http::{HttpSetupError, http_client, tls_config};
pub use message::{WebhookFormat, popup_message};
/// The HTTP client every network adapter takes, made by [`http_client`].
pub use reqwest::Client as HttpClient;
pub use settings_file::SettingsFile;
pub use status_file::{StatusFile, StatusFileError};
pub use webhook::{WebhookError, WebhookSender};
pub use window_file::{WindowFile, WindowFileError};
