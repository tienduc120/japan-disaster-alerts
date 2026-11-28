//! The messages one process of the app sends another, and the number each travels as.

/// What one process asks the other to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMessage {
    /// Read the settings again: the window saved new ones.
    Reload,
    /// Show the settings window.
    ShowSettings,
    /// Exit.
    Quit,
    /// Something is waiting in a queue of the receiving process's own; a thread of that process posts this to wake
    /// the thread that runs the window.
    Wake,
}

const RELOAD: usize = 1;
const QUIT: usize = 2;
const WAKE: usize = 3;
const SHOW_SETTINGS: usize = 0x10;

impl AppMessage {
    /// The number this message travels as.
    #[must_use]
    pub const fn encode(self) -> usize {
        match self {
            Self::Reload => RELOAD,
            Self::Quit => QUIT,
            Self::Wake => WAKE,
            Self::ShowSettings => SHOW_SETTINGS,
        }
    }

    /// The message a number stands for, or `None` for one this version does not know, such as a newer version's.
    #[must_use]
    pub const fn decode(code: usize) -> Option<Self> {
        Some(match code {
            RELOAD => Self::Reload,
            QUIT => Self::Quit,
            WAKE => Self::Wake,
            SHOW_SETTINGS => Self::ShowSettings,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests;
