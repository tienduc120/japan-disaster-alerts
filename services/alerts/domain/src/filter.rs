//! Which alerts are worth sending: the right place, strong enough, and not sent before.

use alloc::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};

use crate::{Alert, AlertId, AlertKind, Intensity, Location};

/// How long a sent alert is remembered. It outlasts the recent-events window of every source, and the memory stays
/// small because older entries are dropped.
pub const REMEMBER_FOR: SignedDuration = SignedDuration::from_hours(24);

/// The verdict on one alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Send,
    OutsideLocation,
    BelowThreshold,
    AlreadySent,
}

impl Decision {
    /// What the log says about an alert that was not sent.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::OutsideLocation => "outside the chosen places",
            Self::BelowThreshold => "below the earthquake strength chosen",
            Self::AlreadySent => "already sent",
        }
    }
}

/// The filter's settings and its memory of what was sent. It holds no lock: the application shares one filter
/// between the sources behind its own.
#[derive(Debug, Clone)]
pub struct Filter {
    location: Location,
    threshold: Intensity,
    sent: BTreeMap<AlertId, Timestamp>,
}

impl Filter {
    pub const fn new(location: Location, threshold: Intensity) -> Self {
        Self {
            location,
            threshold,
            sent: BTreeMap::new(),
        }
    }

    /// Judges an alert and, only when it says [`Decision::Send`], remembers the id. An alert dropped for its place is
    /// not remembered, so a later update with the same id that grows to cover this place still gets through.
    pub fn decide(&mut self, alert: &Alert, now: Timestamp) -> Decision {
        let mut watched = alert
            .areas()
            .iter()
            .filter(|area| self.location.covers(area.prefecture()))
            .peekable();
        if watched.peek().is_none() && !self.location.is_everywhere() {
            return Decision::OutsideLocation;
        }
        // Only earthquake reports carry a measured intensity; for the rest JMA has already judged the alert worth
        // sending. An area with no reported intensity counts as the weakest level.
        let strong_enough = watched.any(|area| area.intensity().unwrap_or(Intensity::Zero) >= self.threshold);
        if alert.kind() == AlertKind::EarthquakeReport && !strong_enough {
            return Decision::BelowThreshold;
        }
        self.sent
            .retain(|_, sent_at| now.duration_since(*sent_at) < REMEMBER_FOR);
        if self.sent.contains_key(alert.id()) {
            return Decision::AlreadySent;
        }
        self.sent.insert(alert.id().clone(), now);
        Decision::Send
    }

    /// Records an alert an earlier run sent, so a restart does not send it again. One older than the memory is
    /// ignored, as it would have been forgotten by now.
    pub fn remember(&mut self, id: AlertId, sent_at: Timestamp, now: Timestamp) {
        if now.duration_since(sent_at) < REMEMBER_FOR {
            self.sent.insert(id, sent_at);
        }
    }

    /// Undoes the memory of one alert, when sending it failed, so it is not lost as a repeat of something that never
    /// arrived.
    pub fn forget(&mut self, id: &AlertId) {
        self.sent.remove(id);
    }

    /// How many sent alerts are held for the repeat check.
    pub fn remembered(&self) -> usize {
        self.sent.len()
    }
}

#[cfg(test)]
mod tests;
