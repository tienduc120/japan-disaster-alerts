//! Hand-written fakes of this crate's ports, for this service's tests (feature `test-support`).

use std::future::ready;
use std::sync::{Arc, Mutex, PoisonError};

use alerts_domain::{Alert, AlertId};
use jiff::Timestamp;

use crate::{
    AlertSink, History, HistoryError, Notifier, NotifyError, RelayError, Settings, SettingsStore, SettingsStoreError,
    StatusSender,
};

/// What the fakes were asked, in order, shared between them so a test can see which came first.
pub type CallLog = Arc<Mutex<Vec<String>>>;

pub fn calls(log: &CallLog) -> Vec<String> {
    log.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Writes `"<name>: <alert id>"` to its log for every alert, and answers with the programmed outcome.
#[derive(Debug, Clone)]
pub struct FakeNotifier {
    name: &'static str,
    log: CallLog,
    fails: bool,
}

impl FakeNotifier {
    pub fn working(name: &'static str, log: &CallLog) -> Self {
        Self {
            name,
            log: Arc::clone(log),
            fails: false,
        }
    }

    pub fn failing(name: &'static str, log: &CallLog) -> Self {
        Self {
            name,
            log: Arc::clone(log),
            fails: true,
        }
    }

    fn record(&self, entry: String) -> Result<(), NotifyError> {
        self.log.lock().unwrap_or_else(PoisonError::into_inner).push(entry);
        if self.fails {
            Err(NotifyError::new(self.name, "it is down"))
        } else {
            Ok(())
        }
    }
}

impl Notifier for FakeNotifier {
    fn notify(&self, alert: &Alert) -> impl Future<Output = Result<(), NotifyError>> + Send {
        ready(self.record(format!("{}: {}", self.name, alert.id().as_str())))
    }
}

impl StatusSender for FakeNotifier {
    fn send_status(&self, text: &str) -> impl Future<Output = Result<(), NotifyError>> + Send {
        ready(self.record(format!("{}: {text}", self.name)))
    }
}

/// Records every alert marked as sent, and fails every time when told to.
#[derive(Debug, Default)]
pub struct FakeHistory {
    marked: Mutex<Vec<(String, Timestamp)>>,
    fails: bool,
}

impl FakeHistory {
    pub fn failing() -> Self {
        Self {
            marked: Mutex::default(),
            fails: true,
        }
    }

    pub fn marked(&self) -> Vec<(String, Timestamp)> {
        self.marked.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl History for FakeHistory {
    fn mark_sent(&self, id: &AlertId, at: Timestamp) -> impl Future<Output = Result<(), HistoryError>> + Send {
        self.marked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((id.as_str().to_owned(), at));
        ready(if self.fails {
            Err(HistoryError::new("disk full"))
        } else {
            Ok(())
        })
    }
}

/// What a [`FakeSettingsStore`] holds, or how it fails.
#[derive(Debug, Clone)]
pub enum StoreBehaviour {
    Empty,
    Holding(Settings),
    Damaged,
    ReadOnly,
}

/// Answers loads with the programmed behaviour and records every save.
#[derive(Debug)]
pub struct FakeSettingsStore {
    behaviour: StoreBehaviour,
    saved: Mutex<Vec<Settings>>,
}

impl FakeSettingsStore {
    pub fn new(behaviour: StoreBehaviour) -> Self {
        Self {
            behaviour,
            saved: Mutex::default(),
        }
    }

    pub fn saved(&self) -> Vec<Settings> {
        self.saved.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl SettingsStore for FakeSettingsStore {
    fn load(&self) -> impl Future<Output = Result<Option<Settings>, SettingsStoreError>> + Send {
        ready(match &self.behaviour {
            StoreBehaviour::Empty | StoreBehaviour::ReadOnly => Ok(None),
            StoreBehaviour::Holding(settings) => Ok(Some(settings.clone())),
            StoreBehaviour::Damaged => Err(SettingsStoreError::Damaged("expected value at line 1".into())),
        })
    }

    fn save(&self, settings: &Settings) -> impl Future<Output = Result<(), SettingsStoreError>> + Send {
        ready(if matches!(self.behaviour, StoreBehaviour::ReadOnly) {
            Err(SettingsStoreError::Unwritable("access is denied".into()))
        } else {
            self.saved
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(settings.clone());
            Ok(())
        })
    }
}

/// Records every alert offered, and refuses the next ones when told to, as a relay whose channels failed.
#[derive(Debug, Default)]
pub struct FakeSink {
    offered: Mutex<Vec<Alert>>,
    refuse_next: Mutex<u32>,
}

impl FakeSink {
    pub fn offered(&self) -> Vec<Alert> {
        self.offered.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn refuse_next(&self, count: u32) {
        *self.refuse_next.lock().unwrap_or_else(PoisonError::into_inner) = count;
    }
}

impl AlertSink for FakeSink {
    fn offer(&self, alert: Alert) -> impl Future<Output = Result<(), RelayError>> + Send {
        let mut refuse = self.refuse_next.lock().unwrap_or_else(PoisonError::into_inner);
        let result = if *refuse > 0 {
            *refuse -= 1;
            Err(RelayError::undelivered(alert.id().as_str()))
        } else {
            Ok(())
        };
        self.offered.lock().unwrap_or_else(PoisonError::into_inner).push(alert);
        ready(result)
    }
}
