use std::collections::BTreeMap;
use std::future::ready;
use std::sync::{Mutex, PoisonError};

use alerts_application::{AlertRepository, SaveError};
use alerts_domain::{Alert, AlertId};

/// Keeps every value in process memory: for tests and a first local run.
#[derive(Debug, Default)]
pub struct MemoryAlertRepository {
    alerts: Mutex<BTreeMap<AlertId, Alert>>,
}

impl AlertRepository for MemoryAlertRepository {
    /// Nothing to wait for, so the answer is ready at once.
    fn save(&self, alert: &Alert) -> impl Future<Output = Result<(), SaveError>> + Send {
        // A panic while holding the lock cannot leave the map half-written, so a poisoned lock is still sound.
        let mut alerts = self.alerts.lock().unwrap_or_else(PoisonError::into_inner);
        let saved = if alerts.contains_key(alert.id()) {
            Err(SaveError::AlreadyExists)
        } else {
            alerts.insert(alert.id().clone(), alert.clone());
            Ok(())
        };
        ready(saved)
    }
}

#[cfg(test)]
mod tests;
