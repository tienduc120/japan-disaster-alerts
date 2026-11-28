//! The one shape every source turns its messages into, so the filter and the senders never care where an alert came
//! from.

use alloc::string::String;
use alloc::vec::Vec;

use jiff::Timestamp;

use crate::{Intensity, Prefecture};

/// Tells repeats apart from new alerts, and the source decides which is which: an id that includes an update number
/// sends each update, and one that does not sends the alert once.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AlertId(String);

impl AlertId {
    pub fn new(raw: &str) -> Result<Self, AlertError> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err(AlertError::EmptyId);
        }
        Ok(Self(String::from(raw)))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AlertError {
    #[error("an alert needs an id, or a repeat could never be told apart")]
    EmptyId,
    #[error("an alert needs its text")]
    EmptyText,
}

/// The type of alert, in the terms of what a resident's phone would show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertKind {
    /// An earthquake early warning, before the shaking.
    EarlyWarning,
    /// Epicentre and intensity, after the shaking.
    EarthquakeReport,
    /// A tsunami warning or major tsunami warning.
    Tsunami,
    /// A heavy rain, storm, or other special warning.
    SpecialWarning,
    /// An eruption warning or flash report.
    Volcano,
}

impl AlertKind {
    pub const ALL: [Self; 5] = [
        Self::EarlyWarning,
        Self::EarthquakeReport,
        Self::Tsunami,
        Self::SpecialWarning,
        Self::Volcano,
    ];

    /// The stable name machines read, in logs and saved files.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::EarlyWarning => "early_warning",
            Self::EarthquakeReport => "earthquake_report",
            Self::Tsunami => "tsunami",
            Self::SpecialWarning => "special_warning",
            Self::Volcano => "volcano",
        }
    }

    /// The short English heading a person reads above JMA's own text.
    pub const fn label(self) -> &'static str {
        match self {
            Self::EarlyWarning => "Earthquake early warning",
            Self::EarthquakeReport => "Earthquake report",
            Self::Tsunami => "Tsunami warning",
            Self::SpecialWarning => "Special warning",
            Self::Volcano => "Volcano warning",
        }
    }
}

/// One prefecture an alert applies to, with the shaking reported there for an earthquake report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    prefecture: Prefecture,
    intensity: Option<Intensity>,
}

impl Area {
    pub const fn new(prefecture: Prefecture) -> Self {
        Self {
            prefecture,
            intensity: None,
        }
    }

    pub const fn with_intensity(prefecture: Prefecture, intensity: Intensity) -> Self {
        Self {
            prefecture,
            intensity: Some(intensity),
        }
    }

    pub const fn prefecture(self) -> Prefecture {
        self.prefecture
    }

    pub const fn intensity(self) -> Option<Intensity> {
        self.intensity
    }
}

/// One message from a source, with JMA's text kept exactly as received. agent:aggregate
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    id: AlertId,
    kind: AlertKind,
    issued: Timestamp,
    areas: Vec<Area>,
    text: String,
    late: bool,
}

impl Alert {
    /// `late` marks an alert that reached us long after JMA issued it, such as one found after a restart or a sleep,
    /// so it is shown as late and never passes for a live one. The text is relayed unchanged: reword or add to it and
    /// it is no longer JMA's message.
    pub fn new(
        id: AlertId,
        kind: AlertKind,
        issued: Timestamp,
        areas: Vec<Area>,
        text: String,
        late: bool,
    ) -> Result<Self, AlertError> {
        if text.trim().is_empty() {
            return Err(AlertError::EmptyText);
        }
        Ok(Self {
            id,
            kind,
            issued,
            areas,
            text,
            late,
        })
    }

    /// Rebuilds a stored value. It was valid when saved, so nothing is checked again; only infrastructure calls this.
    pub const fn restore(
        id: AlertId,
        kind: AlertKind,
        issued: Timestamp,
        areas: Vec<Area>,
        text: String,
        late: bool,
    ) -> Self {
        Self {
            id,
            kind,
            issued,
            areas,
            text,
            late,
        }
    }

    pub const fn id(&self) -> &AlertId {
        &self.id
    }

    pub const fn kind(&self) -> AlertKind {
        self.kind
    }

    pub const fn issued(&self) -> Timestamp {
        self.issued
    }

    pub fn areas(&self) -> &[Area] {
        &self.areas
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub const fn is_late(&self) -> bool {
        self.late
    }
}

#[cfg(test)]
mod tests;
