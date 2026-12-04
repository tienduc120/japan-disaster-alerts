//! Starts the app. Process-wide things happen here and nowhere else.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use alerts_desktop::{Mode, mode};
#[cfg(windows)]
use platform_windows::started_by_startup_task;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match mode(&args, started_by_startup_task) {
        Mode::Background { autostart } => background(autostart),
        Mode::Settings => settings_window(),
        Mode::Popup => popup(),
    }
}

#[cfg(windows)]
fn background(autostart: bool) -> ExitCode {
    alerts_desktop::run_background(autostart)
}

/// Shows the pop-up whose title and text arrive on standard input, until the person closes it.
#[cfg(windows)]
fn popup() -> ExitCode {
    use std::io::Read as _;
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return ExitCode::FAILURE;
    }
    let (title, text) = alerts_desktop::decode_popup(&input);
    platform_windows::show_message_box(title, text);
    ExitCode::SUCCESS
}

#[cfg(windows)]
fn settings_window() -> ExitCode {
    alerts_desktop::run_settings_window()
}

#[cfg(not(windows))]
fn settings_window() -> ExitCode {
    ExitCode::FAILURE
}

/// Only Windows starts the app when the user signs in.
#[cfg(not(windows))]
const fn started_by_startup_task() -> bool {
    false
}

/// The app runs on Windows only; another system builds it for the tests.
#[cfg(not(windows))]
fn background(_autostart: bool) -> ExitCode {
    ExitCode::FAILURE
}

#[cfg(not(windows))]
fn popup() -> ExitCode {
    ExitCode::FAILURE
}
