use std::error::Error;

use alerts_domain::{Alert, AlertId};

use crate::RelayError;
use jiff::Timestamp;

/// One way of telling the person: the pop-up on this PC, or the webhook. The future is `Send` so a use case can run
/// on any runtime thread.
pub trait Notifier: Send + Sync {
    fn notify(&self, alert: &Alert) -> impl Future<Output = Result<(), NotifyError>> + Send;
}

/// A way of telling the person failed. The cause is the adapter's own error, which never carries a webhook address.
#[derive(Debug, thiserror::Error)]
#[error("the {channel} failed")]
pub struct NotifyError {
    channel: &'static str,
    #[source]
    cause: Box<dyn Error + Send + Sync>,
}

impl NotifyError {
    /// `channel` names the way that failed as a person would, such as "pop-up" or "webhook".
    pub fn new(channel: &'static str, cause: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        Self {
            channel,
            cause: cause.into(),
        }
    }

    pub const fn channel(&self) -> &'static str {
        self.channel
    }
}

/// Where the sent alerts are remembered, so a restart does not send them again.
pub trait History: Send + Sync {
    fn mark_sent(&self, id: &AlertId, at: Timestamp) -> impl Future<Output = Result<(), HistoryError>> + Send;
}

#[derive(Debug, thiserror::Error)]
#[error("the history could not be saved")]
pub struct HistoryError {
    #[source]
    cause: Box<dyn Error + Send + Sync>,
}

impl HistoryError {
    pub fn new(cause: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        Self { cause: cause.into() }
    }
}

/// Where a source hands each alert it found. An error asks the source to offer the alert again later.
pub trait AlertSink: Send + Sync {
    fn offer(&self, alert: Alert) -> impl Future<Output = Result<(), RelayError>> + Send;
}

/// How a source is doing, for the light beside its line in the settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    /// Not judged yet, such as while the first connection is made, so it raises no alarm.
    Starting,
    Up,
    Down,
}

/// One relay is shared by every source.
impl<T: AlertSink + ?Sized> AlertSink for std::sync::Arc<T> {
    fn offer(&self, alert: Alert) -> impl Future<Output = Result<(), RelayError>> + Send {
        (**self).offer(alert)
    }
}

/// One history is shared by the relay and whoever saves the horizon.
impl<T: History + ?Sized> History for std::sync::Arc<T> {
    fn mark_sent(&self, id: &AlertId, at: Timestamp) -> impl Future<Output = Result<(), HistoryError>> + Send {
        (**self).mark_sent(id, at)
    }
}
