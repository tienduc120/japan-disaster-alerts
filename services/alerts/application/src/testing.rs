//! Hand-written fakes of this crate's ports, for this service's tests (feature `test-support`).

use std::future::ready;
use std::sync::{Mutex, PoisonError};

use alerts_domain::Alert;

use crate::{AlertRepository, SaveError};

#[derive(Debug, Clone, Copy)]
pub enum SaveOutcome {
    Saved,
    Taken,
    Broken,
}

/// Records every save and answers with the programmed outcome.
#[derive(Debug)]
pub struct FakeAlertRepository {
    saved: Mutex<Vec<Alert>>,
    outcome: SaveOutcome,
}

impl FakeAlertRepository {
    pub const fn new(outcome: SaveOutcome) -> Self {
        Self {
            saved: Mutex::new(Vec::new()),
            outcome,
        }
    }

    pub fn saved(&self) -> Vec<Alert> {
        self.saved.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl AlertRepository for FakeAlertRepository {
    fn save(&self, alert: &Alert) -> impl Future<Output = Result<(), SaveError>> + Send {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(alert.clone());
        ready(match self.outcome {
            SaveOutcome::Saved => Ok(()),
            SaveOutcome::Taken => Err(SaveError::AlreadyExists),
            SaveOutcome::Broken => Err(SaveError::Storage("disk full at /var/lib/alerts".into())),
        })
    }
}
