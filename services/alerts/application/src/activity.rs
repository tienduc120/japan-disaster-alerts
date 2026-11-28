use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use alerts_domain::Alert;
use jiff::Timestamp;

/// How many things the recent-activity list keeps.
pub const MAX_ACTIVITY: usize = 30;

/// A title is the start of the text's first line, short enough for a list.
const MAX_TITLE_CHARS: usize = 100;

/// What became of one alert, in plain values for the settings window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub when: Timestamp,
    pub label: String,
    pub title: String,
    pub text: String,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// Held back by the filter. `elsewhere` marks an alert for a place that is not chosen: there are many, and they
    /// are about someone else.
    NotSent {
        reason: &'static str,
        elsewhere: bool,
    },
    CouldNotSend {
        reason: String,
    },
}

impl Activity {
    pub fn of(alert: &Alert, outcome: Outcome) -> Self {
        Self {
            when: alert.issued(),
            label: alert.kind().label().to_owned(),
            title: first_line(alert.text()),
            text: alert.text().to_owned(),
            outcome,
        }
    }

    const fn is_elsewhere(&self) -> bool {
        matches!(self.outcome, Outcome::NotSent { elsewhere: true, .. })
    }
}

/// The last few things that happened, newest first. It outlives a restart with new settings, so the list stays.
#[derive(Debug, Default)]
pub struct ActivityLog {
    items: Mutex<VecDeque<Activity>>,
}

impl ActivityLog {
    pub fn add(&self, activity: Activity) {
        let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        items.push_front(activity);
        if items.len() <= MAX_ACTIVITY {
            return;
        }
        // Alerts for elsewhere come several a day, so the oldest of them makes room first, or the person's own would
        // be pushed out within days. The newest, at the front, is always kept.
        let oldest_elsewhere = items.iter().skip(1).rposition(Activity::is_elsewhere).map(|i| i + 1);
        let drop = oldest_elsewhere.unwrap_or(items.len() - 1);
        items.remove(drop);
    }

    pub fn list(&self) -> Vec<Activity> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .cloned()
            .collect()
    }
}

/// The start of a text's first line, cut at [`MAX_TITLE_CHARS`] characters.
fn first_line(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default();
    let mut chars = line.chars();
    let title: String = chars.by_ref().take(MAX_TITLE_CHARS).collect();
    if chars.next().is_some() {
        format!("{title}…")
    } else {
        title
    }
}

#[cfg(test)]
mod tests;
