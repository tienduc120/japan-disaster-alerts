//! The status file: what the background process is doing, written for the settings window, which runs in a process of
//! its own. It holds no webhook address.

use std::path::PathBuf;

use alerts_application::{Activity, Health, Outcome, Snapshot, SourceLine};
use alerts_domain::Decision;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::files::{read_if_present, without_bom, write_whole};

/// The status file beside the settings.
#[derive(Debug, Clone)]
pub struct StatusFile {
    path: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum StatusFileError {
    #[error("the status file could not be read")]
    Unreadable(#[source] std::io::Error),
    #[error("the status file is damaged")]
    Damaged(#[source] serde_json::Error),
    #[error("the status file could not be written")]
    Unwritable(#[source] std::io::Error),
}

#[derive(Debug, Serialize, Deserialize)]
struct Contents {
    watching: bool,
    sources: Vec<SourceContents>,
    recent: Vec<ActivityContents>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SourceContents {
    health: String,
    text: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ActivityContents {
    when: Timestamp,
    label: String,
    title: String,
    text: String,
    /// `sent`, `not_sent`, or `could_not_send`.
    outcome: String,
    reason: String,
    elsewhere: bool,
}

impl StatusFile {
    pub const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn write(&self, snapshot: &Snapshot) -> Result<(), StatusFileError> {
        let contents = Contents {
            watching: snapshot.watching,
            sources: snapshot
                .sources
                .iter()
                .map(|source| SourceContents {
                    health: health_name(source.health).to_owned(),
                    text: source.text.clone(),
                })
                .collect(),
            recent: snapshot.recent.iter().map(ActivityContents::from).collect(),
        };
        let data = serde_json::to_vec(&contents).map_err(StatusFileError::Damaged)?;
        write_whole(&self.path, &data).map_err(StatusFileError::Unwritable)
    }

    /// The last status written, or `None` when the background process has written none.
    pub fn read(&self) -> Result<Option<Snapshot>, StatusFileError> {
        let Some(data) = read_if_present(&self.path).map_err(StatusFileError::Unreadable)? else {
            return Ok(None);
        };
        let contents: Contents = serde_json::from_slice(without_bom(&data)).map_err(StatusFileError::Damaged)?;
        Ok(Some(Snapshot {
            watching: contents.watching,
            sources: contents
                .sources
                .into_iter()
                .map(|source| SourceLine {
                    health: health_of(&source.health),
                    text: source.text,
                })
                .collect(),
            recent: contents.recent.into_iter().map(Activity::from).collect(),
        }))
    }
}

const fn health_name(health: Health) -> &'static str {
    match health {
        Health::Starting => "starting",
        Health::Up => "up",
        Health::Down => "down",
    }
}

fn health_of(name: &str) -> Health {
    match name {
        "up" => Health::Up,
        "down" => Health::Down,
        _ => Health::Starting,
    }
}

impl From<&Activity> for ActivityContents {
    fn from(activity: &Activity) -> Self {
        let (outcome, reason, elsewhere) = match &activity.outcome {
            Outcome::Sent => ("sent", String::new(), false),
            Outcome::NotSent { reason, elsewhere } => ("not_sent", (*reason).to_owned(), *elsewhere),
            Outcome::CouldNotSend { reason } => ("could_not_send", reason.clone(), false),
        };
        Self {
            when: activity.when,
            label: activity.label.clone(),
            title: activity.title.clone(),
            text: activity.text.clone(),
            outcome: outcome.to_owned(),
            reason,
            elsewhere,
        }
    }
}

impl From<ActivityContents> for Activity {
    fn from(contents: ActivityContents) -> Self {
        let outcome = match contents.outcome.as_str() {
            "sent" => Outcome::Sent,
            "could_not_send" => Outcome::CouldNotSend {
                reason: contents.reason,
            },
            _ => Outcome::NotSent {
                reason: held_back_reason(&contents.reason),
                elsewhere: contents.elsewhere,
            },
        };
        Self {
            when: contents.when,
            label: contents.label,
            title: contents.title,
            text: contents.text,
            outcome,
        }
    }
}

/// The filter's own words for a reason, which are fixed; one this version does not know reads as held back.
fn held_back_reason(reason: &str) -> &'static str {
    [
        Decision::OutsideLocation,
        Decision::BelowThreshold,
        Decision::AlreadySent,
    ]
    .into_iter()
    .map(Decision::reason)
    .find(|known| *known == reason)
    .unwrap_or("held back")
}

#[cfg(test)]
mod tests;
