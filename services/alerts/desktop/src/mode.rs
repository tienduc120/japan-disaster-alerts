//! What this launch of the program is for, from its command line.

/// Marks a start by Windows, which shows nothing.
pub const AUTOSTART_ARG: &str = "autostart";
/// Starts the settings window, a process of its own so the background process never holds a graphics context.
pub const SETTINGS_ARG: &str = "settings";
/// Shows one pop-up, whose title and text arrive on standard input, until it is closed.
pub const POPUP_ARG: &str = "popup-window";

/// The process this launch runs as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Watches with the tray icon. A start by Windows (`autostart`) shows nothing; any other start shows the settings.
    Background {
        autostart: bool,
    },
    Settings,
    Popup,
}

/// The mode for the arguments after the program's name. Anything else starts the background process, as a double
/// click does, quietly when `started_by_windows` says the Store package's startup task started it at sign-in, since
/// the task cannot pass the `autostart` marker.
pub fn mode(args: &[String], started_by_windows: impl FnOnce() -> bool) -> Mode {
    match args.first().map(String::as_str) {
        Some(SETTINGS_ARG) => Mode::Settings,
        Some(POPUP_ARG) => Mode::Popup,
        Some(AUTOSTART_ARG) => Mode::Background { autostart: true },
        _ => Mode::Background {
            autostart: started_by_windows(),
        },
    }
}

#[cfg(test)]
mod tests;
