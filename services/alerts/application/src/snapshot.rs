use crate::{Activity, Health};

/// What the settings window shows of the running program, in plain values: the background process writes it, and
/// the window, a process of its own, reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    /// Whether alerts are watched now; not when the settings have a problem to fix.
    pub watching: bool,
    /// One line per alert source, with its light.
    pub sources: Vec<SourceLine>,
    /// The last few things that happened, newest first.
    pub recent: Vec<Activity>,
}

/// How one alert source is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLine {
    pub health: Health,
    pub text: String,
}
