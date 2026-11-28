use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use alerts_domain::{Alert, Decision, Filter};
use platform_clock::Clock;

use crate::{Activity, ActivityLog, AlertSink, Channels, DeliveryError, History, Notifier, Outcome};

/// Where every source's alerts meet: the filter decides, the channels tell the person, the history remembers, and
/// the log says why anything was held back. One filter is shared by every source, behind a lock never held across
/// an await.
#[derive(Debug)]
pub struct Relay<P, W, H, C> {
    filter: Mutex<Filter>,
    channels: Channels<P, W>,
    history: H,
    clock: C,
    activity: Arc<ActivityLog>,
    sent: AtomicU64,
    history_warned: AtomicBool,
}

/// An alert that should have been sent could not be, so the source may offer it again.
#[derive(Debug, thiserror::Error)]
#[error("alert {id} could not be sent")]
pub struct RelayError {
    id: String,
    #[source]
    source: DeliveryError,
}

impl<P: Notifier, W: Notifier, H: History, C: Clock> Relay<P, W, H, C> {
    /// `filter` already remembers what earlier runs sent; `activity` outlives this relay when the settings change.
    pub fn new(filter: Filter, channels: Channels<P, W>, history: H, clock: C, activity: Arc<ActivityLog>) -> Self {
        Self {
            filter: Mutex::new(filter),
            channels,
            history,
            clock,
            activity,
            sent: AtomicU64::new(0),
            history_warned: AtomicBool::new(false),
        }
    }

    /// Fails only when an alert should have been sent and could not be. Holding an alert back, for any reason, is not
    /// an error.
    pub async fn handle(&self, alert: Alert) -> Result<(), RelayError> {
        let id = alert.id().as_str();
        let decision = self.lock_filter().decide(&alert, self.clock.now());
        if decision != Decision::Send {
            tracing::info!(
                id,
                kind = alert.kind().slug(),
                reason = decision.reason(),
                "alert not sent"
            );
            let elsewhere = decision == Decision::OutsideLocation;
            self.activity.add(Activity::of(
                &alert,
                Outcome::NotSent {
                    reason: decision.reason(),
                    elsewhere,
                },
            ));
            return Ok(());
        }
        if let Err(source) = self.channels.deliver(&alert).await {
            // The filter already counted it as sent; without this the next offer would be dropped as a repeat.
            self.lock_filter().forget(alert.id());
            self.activity.add(Activity::of(
                &alert,
                Outcome::CouldNotSend {
                    reason: source.to_string(),
                },
            ));
            return Err(RelayError {
                id: id.to_owned(),
                source,
            });
        }
        self.sent.fetch_add(1, Ordering::Relaxed);
        tracing::info!(id, kind = alert.kind().slug(), "alert sent");
        self.activity.add(Activity::of(&alert, Outcome::Sent));
        if let Err(error) = self.history.mark_sent(alert.id(), self.clock.now()).await {
            // Once is enough: the program keeps working, only without a memory across restarts.
            if !self.history_warned.swap(true, Ordering::Relaxed) {
                tracing::warn!(error = %error, "the history could not be saved");
            }
        }
        Ok(())
    }

    /// How many alerts were sent since this relay started, for the heartbeat.
    pub fn sent(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }

    fn lock_filter(&self) -> std::sync::MutexGuard<'_, Filter> {
        self.filter.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<P: Notifier, W: Notifier, H: History, C: Clock> AlertSink for Relay<P, W, H, C> {
    fn offer(&self, alert: Alert) -> impl Future<Output = Result<(), RelayError>> + Send {
        self.handle(alert)
    }
}

impl RelayError {
    /// The id of the alert that could not be sent.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// An alert that no channel carried, for fakes of a relay.
    #[cfg(any(test, feature = "test-support"))]
    pub fn undelivered(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            source: DeliveryError::NoChannel,
        }
    }
}

#[cfg(test)]
mod tests;
