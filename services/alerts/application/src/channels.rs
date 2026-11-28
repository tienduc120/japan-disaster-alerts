use std::error::Error;

use alerts_domain::Alert;

use crate::{Notifier, NotifyError};

/// Every way the person asked to be told. The pop-up goes first: a webhook that is down takes up to half a minute to
/// give up, and the pop-up only queues. An alert counts as delivered when any one way carried it, so a dead webhook
/// never costs the pop-up and a missing screen never costs the webhook.
#[derive(Debug)]
pub struct Channels<P, W> {
    popup: Option<P>,
    webhook: Option<W>,
}

#[derive(Debug, thiserror::Error)]
pub enum DeliveryError {
    #[error("there is neither a webhook nor a pop-up to tell you")]
    NoChannel,
    #[error("{}", describe(.failures))]
    AllFailed { failures: Vec<NotifyError> },
}

impl<P: Notifier, W: Notifier> Channels<P, W> {
    pub const fn new(popup: Option<P>, webhook: Option<W>) -> Self {
        Self { popup, webhook }
    }

    pub async fn deliver(&self, alert: &Alert) -> Result<(), DeliveryError> {
        if self.popup.is_none() && self.webhook.is_none() {
            return Err(DeliveryError::NoChannel);
        }
        let mut failures = Vec::new();
        let mut delivered = false;
        if let Some(popup) = &self.popup {
            note(popup.notify(alert).await, &mut delivered, &mut failures);
        }
        if let Some(webhook) = &self.webhook {
            note(webhook.notify(alert).await, &mut delivered, &mut failures);
        }
        if delivered {
            Ok(())
        } else {
            Err(DeliveryError::AllFailed { failures })
        }
    }
}

fn note(result: Result<(), NotifyError>, delivered: &mut bool, failures: &mut Vec<NotifyError>) {
    match result {
        Ok(()) => *delivered = true,
        Err(failure) => {
            tracing::warn!(channel = failure.channel(), error = %with_cause(&failure), "one way of telling you failed");
            failures.push(failure);
        }
    }
}

/// Each failure with its cause, such as `the webhook failed: it is down`, since a person reads this.
fn describe(failures: &[NotifyError]) -> String {
    failures.iter().map(with_cause).collect::<Vec<_>>().join("; ")
}

fn with_cause(failure: &NotifyError) -> String {
    match failure.source() {
        Some(cause) => format!("{failure}: {cause}"),
        None => failure.to_string(),
    }
}

#[cfg(test)]
mod tests;
