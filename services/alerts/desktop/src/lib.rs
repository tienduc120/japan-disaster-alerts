//! The composition root: the one place that knows which adapter backs each port. It starts the background process,
//! the settings window, or a pop-up, as the command line says (ADR-0014).

#[cfg(windows)]
mod background;
mod engine;
mod files;
mod mode;
mod popup;
#[cfg(windows)]
mod settings_process;

#[cfg(windows)]
pub use background::{BACKGROUND_CLASS, run_background};
pub use engine::{Command, Engine};
pub use files::{AppFiles, FOLDER};
pub use mode::{AUTOSTART_ARG, Mode, POPUP_ARG, SETTINGS_ARG, mode};
pub use popup::{PopupError, PopupNotifier, decode_popup, encode_popup};
#[cfg(windows)]
pub use settings_process::{SETTINGS_CLASS, run_settings_window};
