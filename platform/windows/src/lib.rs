//! Windows itself: the Win32 and COM calls the app needs, behind safe functions. This is the one crate allowed `unsafe`
//! (ADR-0014). Every block holds one unsafe operation and a safety comment that says why it is sound; the gates refuse
//! `unsafe_code` lowered in any other crate.

// Win32 calls are unsafe, so this crate alone lowers the lint (ADR-0014). The expectation holds only on Windows, where
// the unsafe code is built.
#![cfg_attr(
    windows,
    expect(
        unsafe_code,
        reason = "Win32 calls are unsafe; each block is documented and sits behind a safe function"
    )
)]

mod app_message;
mod browser;
#[cfg(windows)]
mod com;
#[cfg(windows)]
mod known_folder;
#[cfg(windows)]
mod message_box;
#[cfg(windows)]
mod message_window;
#[cfg(windows)]
mod monitor;
mod package;
#[cfg(windows)]
mod package_startup;
#[cfg(windows)]
mod single_instance;
mod startup;
mod tray;
#[cfg(windows)]
mod working_set;

pub use app_message::AppMessage;
#[cfg(windows)]
pub use browser::{OpenUrlError, open_url};
#[cfg(windows)]
pub use known_folder::{KnownFolderError, roaming_app_data, system_fonts};
#[cfg(windows)]
pub use message_box::show_message_box;
#[cfg(windows)]
pub use message_window::{CreateMessageWindowError, MessageWindow, PostError, end_message_loop, post_to};
#[cfg(windows)]
pub use monitor::{ScreenRect, is_on_a_monitor};
pub use package::{EXECUTION_ALIAS, Install};
#[cfg(windows)]
pub use package::{ProgramPathError, program_path};
#[cfg(windows)]
pub use package_startup::{PACKAGE_STARTUP_TASK_ID, started_by_startup_task};
#[cfg(windows)]
pub use single_instance::{Guard as SingleInstanceGuard, SingleInstanceError};
pub use startup::{AUTOSTART_ARG, run_value};
#[cfg(windows)]
pub use startup::{StartupError, old_program_starts_with_windows, set_start_with_windows, starts_with_windows};
pub use tray::{MenuItem, TrayEvent, TrayIcon};
#[cfg(windows)]
pub use tray::{Tray, TrayError};
#[cfg(windows)]
pub use working_set::{TrimError, trim_working_set};
