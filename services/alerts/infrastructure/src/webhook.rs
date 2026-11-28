//! Posts to a webhook, as a Discord message or as structured JSON, retrying when the receiver is busy or briefly down.
//! The webhook address holds the token that lets anyone post to the channel, so it is never printed and is scrubbed
//! from every error.

use std::fmt;
use std::time::Duration;

use alerts_application::{Notifier, NotifyError, StatusSender, Webhook};
use alerts_domain::Alert;

use crate::message::{TEST_TEXT, WebhookFormat, alert_json, discord_bodies, notice_json, render};

const MAX_ATTEMPTS: u32 = 3;
const FIRST_BACKOFF: Duration = Duration::from_secs(1);
/// The longest a receiver may ask us to wait before trying again.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);
/// How much of a refusal's body is kept to show why.
const MAX_ERROR_BODY: usize = 200;
const CHANNEL: &str = "webhook";

/// One webhook.
pub struct WebhookSender {
    client: reqwest::Client,
    url: reqwest::Url,
    format: WebhookFormat,
    backoff: Duration,
}

impl fmt::Debug for WebhookSender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebhookSender")
            .field("host", &self.url.host_str())
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum WebhookError {
    /// The cause is the URL parser's own error, which names what is wrong, never the address.
    #[error("the webhook address cannot be used")]
    InvalidAddress(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("the webhook could not be reached")]
    Unreachable(#[source] reqwest::Error),
    #[error("the webhook answered {status}: {body}")]
    Refused { status: u16, body: String },
}

impl WebhookSender {
    pub fn new(webhook: &Webhook, client: reqwest::Client) -> Result<Self, WebhookError> {
        let url = reqwest::Url::parse(webhook.as_str()).map_err(|e| WebhookError::InvalidAddress(e.into()))?;
        let format = WebhookFormat::for_host(url.host_str().unwrap_or_default());
        Ok(Self {
            client,
            url,
            format,
            backoff: FIRST_BACKOFF,
        })
    }

    /// The wait before the first retry, doubling after each; tests shorten it.
    #[must_use]
    pub fn with_backoff(self, backoff: Duration) -> Self {
        Self { backoff, ..self }
    }

    pub const fn format(&self) -> WebhookFormat {
        self.format
    }

    /// A test server is never on Discord's host, so a test picks the format itself.
    #[cfg(test)]
    pub(crate) fn with_format(self, format: WebhookFormat) -> Self {
        Self { format, ..self }
    }

    /// Posts one alert, with JMA's text unchanged.
    pub async fn send_alert(&self, alert: &Alert) -> Result<(), WebhookError> {
        match self.format {
            WebhookFormat::Discord => self.post_all(discord_bodies(&render(alert))).await,
            WebhookFormat::Json => self.post(alert_json(alert)).await,
        }
    }

    /// Posts a message that says it is not an alert, to check that the webhook works.
    pub async fn send_test(&self) -> Result<(), WebhookError> {
        self.send_notice("test", TEST_TEXT).await
    }

    /// Posts the program's own words, such as the heartbeat, without the alert's wrapping. For a structured receiver
    /// `key` says which kind of notice it is.
    pub async fn send_notice(&self, key: &str, text: &str) -> Result<(), WebhookError> {
        match self.format {
            WebhookFormat::Discord => self.post_all(discord_bodies(text)).await,
            WebhookFormat::Json => self.post(notice_json(key, text)).await,
        }
    }

    async fn post_all(&self, bodies: Vec<String>) -> Result<(), WebhookError> {
        for body in bodies {
            self.post(body).await?;
        }
        Ok(())
    }

    /// Tries up to three times: again after a busy or failing receiver, never after one that refused the message.
    async fn post(&self, body: String) -> Result<(), WebhookError> {
        let mut backoff = self.backoff;
        let mut attempt = 1;
        loop {
            let (error, wait) = match self.attempt(body.clone()).await {
                Attempt::Done => return Ok(()),
                Attempt::Final(error) => return Err(error),
                Attempt::Again(error, wait) => (error, wait),
            };
            if attempt == MAX_ATTEMPTS {
                return Err(error);
            }
            let wait = wait.unwrap_or_else(|| {
                let this = backoff;
                backoff *= 2;
                this
            });
            tokio::time::sleep(wait).await;
            attempt += 1;
        }
    }

    async fn attempt(&self, body: String) -> Attempt {
        let sent = self
            .client
            .post(self.url.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await;
        let response = match sent {
            Ok(response) => response,
            // reqwest's error quotes the full address; without_url keeps the token out.
            Err(error) => return Attempt::Again(WebhookError::Unreachable(error.without_url()), None),
        };
        let status = response.status();
        if status.is_success() {
            return Attempt::Done;
        }
        let retry_after = retry_after(response.headers());
        let body = refusal_text(response).await;
        let error = WebhookError::Refused {
            status: status.as_u16(),
            body,
        };
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            Attempt::Again(error, retry_after)
        } else if status.is_server_error() {
            Attempt::Again(error, None)
        } else {
            Attempt::Final(error)
        }
    }
}

/// What one try learned: done, give up, or try again after the wait the receiver asked for, if it asked.
enum Attempt {
    Done,
    Final(WebhookError),
    Again(WebhookError, Option<Duration>),
}

/// The wait a receiver asks for, in seconds, capped so an alert never waits minutes.
fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let seconds: f64 = headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let wait = Duration::try_from_secs_f64(seconds).ok()?;
    Some(wait.min(MAX_RETRY_AFTER))
}

/// The start of what a refusing receiver said, enough to show why.
async fn refusal_text(response: reqwest::Response) -> String {
    let text = response.text().await.unwrap_or_default();
    text.trim().chars().take(MAX_ERROR_BODY).collect()
}

impl Notifier for WebhookSender {
    async fn notify(&self, alert: &Alert) -> Result<(), NotifyError> {
        self.send_alert(alert).await.map_err(|e| NotifyError::new(CHANNEL, e))
    }
}

impl StatusSender for WebhookSender {
    async fn send_status(&self, text: &str) -> Result<(), NotifyError> {
        self.send_notice("status", text)
            .await
            .map_err(|e| NotifyError::new(CHANNEL, e))
    }
}

#[cfg(test)]
mod tests;
