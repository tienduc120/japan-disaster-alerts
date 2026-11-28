//! The little the program must remember across a restart: when it last read JMA's feeds in full, and which alerts it
//! already sent. Without it a restart would either miss what happened while the program was off or send an alert
//! twice.

use std::collections::BTreeMap;
use std::future::ready;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use alerts_application::{History, HistoryError};
use alerts_domain::{AlertId, REMEMBER_FOR};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::files::{read_if_present, without_bom, write_whole};

const VERSION: u32 = 1;

/// The history file, shared by every source behind its own lock.
#[derive(Debug)]
pub struct HistoryFile {
    path: PathBuf,
    contents: Mutex<Contents>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Contents {
    version: u32,
    horizon: Option<Timestamp>,
    sent: BTreeMap<String, Timestamp>,
}

#[derive(Debug, thiserror::Error)]
pub enum HistoryFileError {
    #[error("the history file could not be read")]
    Unreadable(#[source] std::io::Error),
    #[error("the history file is damaged and will be replaced")]
    Damaged(#[source] serde_json::Error),
    #[error("the history file could not be saved")]
    Unwritable(#[source] std::io::Error),
}

impl HistoryFile {
    /// A missing file is a first run. One that cannot be read gives an empty history together with the error to log,
    /// because losing the history must not stop the program.
    pub fn open(path: PathBuf) -> (Self, Option<HistoryFileError>) {
        let (contents, problem) = match read(&path) {
            Ok(contents) => (contents, None),
            Err(problem) => (Contents::default(), Some(problem)),
        };
        (
            Self {
                path,
                contents: Mutex::new(contents),
            },
            problem,
        )
    }

    /// When the feeds were last read in full, or `None` on a first run.
    pub fn horizon(&self) -> Option<Timestamp> {
        self.lock().horizon
    }

    pub fn set_horizon(&self, at: Timestamp) -> Result<(), HistoryFileError> {
        let mut contents = self.lock();
        contents.horizon = Some(at);
        self.save(&contents)
    }

    /// Takes in the old program's history, in one save. Its horizon is used only when this program has none, and an
    /// alert older than the memory, judged from the newest, is left behind.
    pub fn import(&self, horizon: Option<Timestamp>, sent: &[(AlertId, Timestamp)]) -> Result<(), HistoryFileError> {
        let mut contents = self.lock();
        if contents.horizon.is_none() {
            contents.horizon = horizon;
        }
        for (id, at) in sent {
            contents.sent.insert(id.as_str().to_owned(), *at);
        }
        if let Some(newest) = contents.sent.values().max().copied() {
            contents.sent.retain(|_, at| newest.duration_since(*at) < REMEMBER_FOR);
        }
        self.save(&contents)
    }

    /// The remembered alerts and when each was sent, for the filter at start.
    pub fn sent(&self) -> Vec<(AlertId, Timestamp)> {
        self.lock()
            .sent
            .iter()
            .filter_map(|(id, at)| AlertId::new(id).ok().map(|id| (id, *at)))
            .collect()
    }

    /// Remembers the alert even when the file cannot be written, so the program still knows while it runs.
    fn record(&self, id: &AlertId, at: Timestamp) -> Result<(), HistoryFileError> {
        let mut contents = self.lock();
        contents.sent.insert(id.as_str().to_owned(), at);
        // Remembering longer than the filter does would only grow the file.
        contents
            .sent
            .retain(|_, sent_at| at.duration_since(*sent_at) < REMEMBER_FOR);
        self.save(&contents)
    }

    /// Writes the whole file while the caller holds the lock, so two saves never interleave.
    fn save(&self, contents: &Contents) -> Result<(), HistoryFileError> {
        let stored = Contents {
            version: VERSION,
            ..contents.clone()
        };
        let data = serde_json::to_vec(&stored).map_err(HistoryFileError::Damaged)?;
        write_whole(&self.path, &data).map_err(HistoryFileError::Unwritable)
    }

    fn lock(&self) -> MutexGuard<'_, Contents> {
        self.contents.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn read(path: &std::path::Path) -> Result<Contents, HistoryFileError> {
    let Some(data) = read_if_present(path).map_err(HistoryFileError::Unreadable)? else {
        return Ok(Contents::default());
    };
    serde_json::from_slice(without_bom(&data)).map_err(HistoryFileError::Damaged)
}

impl History for HistoryFile {
    fn mark_sent(&self, id: &AlertId, at: Timestamp) -> impl Future<Output = Result<(), HistoryError>> + Send {
        ready(self.record(id, at).map_err(HistoryError::new))
    }
}

#[cfg(test)]
mod tests;
