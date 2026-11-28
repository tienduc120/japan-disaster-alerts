//! What this service shows the user. Only this layer maps an outcome to a message on screen, with an exhaustive
//! `match` (ADR-0011, ADR-0014). Its state is plain data: a UI toolkit draws it, and a test reads it.

mod fonts;
mod settings_form;
mod settings_window;
mod texts;
mod tray_menu;

pub use fonts::{FontError, install_system_font};
pub use settings_form::{Help, Notice, SettingsForm, TestState, problem_text};
pub use settings_window::{SettingsWindow, WindowAction};
pub use texts::{Texts, texts};
pub use tray_menu::{TrayChoice, TrayEntry, tray_menu, tray_tooltip};
