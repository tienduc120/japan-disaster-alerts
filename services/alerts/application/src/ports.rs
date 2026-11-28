use std::error::Error;

use alerts_domain::{Alert, AlertId};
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
