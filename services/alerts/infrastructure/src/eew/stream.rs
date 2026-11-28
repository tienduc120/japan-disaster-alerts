//! Keeps one connection to P2P Quake open and hands each warning to the relay. A good guest: one connection (the
//! service allows two per address), a ping every ten seconds, reconnects with backoff, and its history read only once
//! after each connect, at most every ten seconds.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use alerts_application::{AlertSink, Health};
use alerts_domain::{Alert, AlertId, AlertKind, Area, Prefecture};
use futures_util::{SinkExt, StreamExt};
use jiff::{SignedDuration, Timestamp};
use platform_clock::Clock;
use tokio_tungstenite::tungstenite::Message;
use tokio_util::sync::CancellationToken;

use super::{Decoded, Frame, decode};
use crate::errors::describe;

const STREAM_URL: &str = "wss://api.p2pquake.net/v2/ws";
/// The service's latest early warnings. It allows 60 requests a minute and is about a second slower than the stream,
/// so it only fills gaps.
const HISTORY_URL: &str = "https://api.p2pquake.net/v2/history?codes=556&limit=10";
/// Measured against the live service: pinged every 10 seconds a connection lasted over nine minutes, pinged every 30
/// it was cut at 60 or 90 seconds. Re-measure before changing it.
const PING_EVERY: Duration = Duration::from_secs(10);
/// Silence this long, pings unanswered, means the connection is dead.
const PONG_WAIT: Duration = Duration::from_secs(35);
const MIN_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(60);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const WRITE_WAIT: Duration = Duration::from_secs(5);
const HISTORY_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_FRAME_BYTES: usize = 1 << 20;
const MAX_HISTORY_BYTES: usize = 4 << 20;
/// How far back a warning is worth recovering after a reconnect: older, it is history, not a warning.
const GAP_WINDOW: SignedDuration = SignedDuration::from_mins(2);
/// Keeps a flapping connection from asking for history more often than the service allows.
const MIN_FILL_GAP: SignedDuration = SignedDuration::from_secs(10);
/// How long the very first connection may take before the status calls it a failure.
const CONNECTING_GRACE: SignedDuration = SignedDuration::from_secs(30);
/// How long a connection must last before a later failure starts the backoff over.
const STABLE_AFTER: SignedDuration = SignedDuration::from_mins(1);
/// How long a warning's prefectures are kept, so a cancellation reaches the same people.
const EVENT_MEMORY: SignedDuration = SignedDuration::from_hours(2);
const CANCELLED_TEXT: &str = "【緊急地震速報（警報）】先ほどの緊急地震速報（警報）は取り消されました。";

/// Where the service is and how patiently to talk to it. The defaults are the live service's.
#[derive(Debug, Clone)]
pub struct StreamConfig {
    pub url: String,
    /// Read once after each connect for warnings from the last two minutes; `None` turns that off.
    pub history_url: Option<String>,
    pub min_backoff: Duration,
    pub max_backoff: Duration,
    pub ping_every: Duration,
    pub pong_wait: Duration,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            url: STREAM_URL.to_owned(),
            history_url: Some(HISTORY_URL.to_owned()),
            min_backoff: MIN_BACKOFF,
            max_backoff: MAX_BACKOFF,
            ping_every: PING_EVERY,
            pong_wait: PONG_WAIT,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StreamError {
    #[error("the connection could not be made in time")]
    HandshakeTimeout,
    #[error("the WebSocket failed")]
    WebSocket(#[source] tokio_tungstenite::tungstenite::Error),
    #[error("the service went silent")]
    Silent,
    #[error("the service closed the connection")]
    Closed,
}

#[derive(Debug, thiserror::Error)]
enum HistoryError {
    #[error("the request failed")]
    Request(#[source] reqwest::Error),
    #[error("the service answered {0}")]
    Status(u16),
    #[error("the answer is too large")]
    TooLarge,
    #[error("the answer is not a list of messages")]
    Json(#[source] serde_json::Error),
}

/// How the connection is doing, shared with whoever shows it.
#[derive(Debug, Default)]
pub struct StreamStatus {
    inner: Mutex<StatusInner>,
}

#[derive(Debug, Default, Clone, Copy)]
struct StatusInner {
    connected: bool,
    ever_connected: bool,
    changed: Option<Timestamp>,
}

impl StreamStatus {
    pub fn health(&self, now: Timestamp) -> Health {
        judge(self.read(), now)
    }

    /// One line about the connection, for the heartbeat and the settings window. Setting up the first connection
    /// takes a few seconds, so for the first half minute it says "connecting" rather than raising an alarm.
    pub fn line(&self, now: Timestamp) -> String {
        let inner = self.read();
        let Some(changed) = inner.changed else {
            return "Early-warning stream: not connected yet".to_owned();
        };
        match judge(inner, now) {
            Health::Up => format!("Early-warning stream: connected since {}", in_jst(changed)),
            Health::Starting => "Early-warning stream: connecting…".to_owned(),
            Health::Down => format!("Early-warning stream: NOT connected since {}", in_jst(changed)),
        }
    }

    fn read(&self) -> StatusInner {
        *self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, connected: bool, at: Timestamp) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.connected = connected;
        inner.ever_connected |= connected;
        inner.changed = Some(at);
    }
}

fn judge(inner: StatusInner, now: Timestamp) -> Health {
    match inner.changed {
        _ if inner.connected => Health::Up,
        None => Health::Starting,
        Some(changed) if !inner.ever_connected && now.duration_since(changed) < CONNECTING_GRACE => Health::Starting,
        Some(_) => Health::Down,
    }
}

/// Japan has no daylight saving time, so its time is a fixed nine hours ahead.
fn in_jst(at: Timestamp) -> String {
    let jst = jiff::tz::TimeZone::fixed(jiff::tz::Offset::constant(9));
    format!("{} JST", at.to_zoned(jst).strftime("%Y-%m-%d %H:%M"))
}

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

#[derive(Debug, Default)]
struct Memory {
    events: HashMap<String, Event>,
    last_fill: Option<Timestamp>,
}

#[derive(Debug)]
struct Event {
    prefectures: Vec<Prefecture>,
    seen: Timestamp,
}

/// The early-warning stream.
#[derive(Debug)]
pub struct EewStream<S, C> {
    config: StreamConfig,
    sink: S,
    clock: C,
    http: reqwest::Client,
    tls: Arc<rustls::ClientConfig>,
    memory: Mutex<Memory>,
    status: Arc<StreamStatus>,
}

impl<S: AlertSink, C: Clock> EewStream<S, C> {
    /// `tls` is the same rustls settings the HTTP client uses.
    pub fn new(config: StreamConfig, http: reqwest::Client, tls: rustls::ClientConfig, sink: S, clock: C) -> Self {
        Self {
            config,
            sink,
            clock,
            http,
            tls: Arc::new(tls),
            memory: Mutex::default(),
            status: Arc::default(),
        }
    }

    pub fn status(&self) -> Arc<StreamStatus> {
        Arc::clone(&self.status)
    }

    /// Keeps the connection up until `stop` is cancelled. Whatever goes wrong, it reconnects: the service re-sends
    /// nothing after an outage, so being connected is the only protection there is.
    pub async fn run(&self, stop: CancellationToken) {
        let mut backoff = self.config.min_backoff;
        self.status.set(false, self.clock.now());
        while !stop.is_cancelled() {
            let started = self.clock.now();
            let ended = self.session(&stop).await;
            if stop.is_cancelled() {
                return;
            }
            if self.clock.now().duration_since(started) >= STABLE_AFTER {
                backoff = self.config.min_backoff;
            }
            let reason = ended.err().map(|error| describe(&error)).unwrap_or_default();
            tracing::warn!(
                error = reason,
                wait_ms = backoff.as_millis(),
                "early-warning stream lost, reconnecting"
            );
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(backoff) => {}
            }
            backoff = (backoff * 2).min(self.config.max_backoff);
        }
    }

    /// One connection, from the handshake to the first failure. `Ok` when it ended because of the stop.
    async fn session(&self, stop: &CancellationToken) -> Result<(), StreamError> {
        let socket = tokio::select! {
            () = stop.cancelled() => return Ok(()),
            connected = self.connect() => connected?,
        };
        tracing::info!("early-warning stream connected");
        self.status.set(true, self.clock.now());
        let result = self.converse(socket, stop).await;
        self.status.set(false, self.clock.now());
        result
    }

    async fn connect(&self) -> Result<Socket, StreamError> {
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        let mut request = self
            .config
            .url
            .as_str()
            .into_client_request()
            .map_err(StreamError::WebSocket)?;
        request.headers_mut().insert(
            reqwest::header::USER_AGENT,
            reqwest::header::HeaderValue::from_static(concat!("japan-disaster-alerts/", env!("CARGO_PKG_VERSION"))),
        );
        let limits = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
            .max_message_size(Some(MAX_FRAME_BYTES))
            .max_frame_size(Some(MAX_FRAME_BYTES));
        let connector = tokio_tungstenite::Connector::Rustls(Arc::clone(&self.tls));
        let handshake = tokio_tungstenite::connect_async_tls_with_config(request, Some(limits), false, Some(connector));
        let (socket, _) = tokio::time::timeout(HANDSHAKE_TIMEOUT, handshake)
            .await
            .map_err(|_elapsed| StreamError::HandshakeTimeout)?
            .map_err(StreamError::WebSocket)?;
        Ok(socket)
    }

    /// Reads frames, pings, and reads the history once, until the connection fails or the stop comes. Any frame,
    /// or the answer to a ping, proves the connection alive; silence for the pong wait does not.
    async fn converse(&self, socket: Socket, stop: &CancellationToken) -> Result<(), StreamError> {
        let (mut write, mut read) = socket.split();
        let mut pings = tokio::time::interval_at(
            tokio::time::Instant::now() + self.config.ping_every,
            self.config.ping_every,
        );
        let silence = tokio::time::sleep(self.config.pong_wait);
        tokio::pin!(silence);
        let catch_up = self.catch_up();
        tokio::pin!(catch_up);
        let mut caught_up = false;
        loop {
            tokio::select! {
                biased;
                () = stop.cancelled() => {
                    if let Err(error) = write.send(Message::Close(None)).await {
                        tracing::debug!(error = %error, "the early-warning stream did not close politely");
                    }
                    return Ok(());
                }
                frame = read.next() => {
                    silence.as_mut().reset(tokio::time::Instant::now() + self.config.pong_wait);
                    match frame {
                        Some(Ok(Message::Text(text))) => self.take(text.as_bytes()).await,
                        Some(Ok(Message::Binary(data))) => self.take(&data).await,
                        Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                        Some(Ok(Message::Close(_))) | None => return Err(StreamError::Closed),
                        Some(Err(error)) => return Err(StreamError::WebSocket(error)),
                    }
                }
                () = &mut catch_up, if !caught_up => caught_up = true,
                _ = pings.tick() => {
                    tokio::time::timeout(WRITE_WAIT, write.send(Message::Ping(Vec::new().into())))
                        .await
                        .map_err(|_elapsed| StreamError::Silent)?
                        .map_err(StreamError::WebSocket)?;
                }
                () = &mut silence => return Err(StreamError::Silent),
            }
        }
    }

    /// Reads the service's latest warnings once and relays those issued in the last two minutes: the live stream
    /// re-sends nothing after a drop, so this covers the seconds between the drop and the reconnect. It never fails
    /// the connection; without history the live stream carries on alone.
    async fn catch_up(&self) {
        let Some(url) = &self.config.history_url else { return };
        let now = self.clock.now();
        if self
            .memory()
            .last_fill
            .is_some_and(|last| now.duration_since(last) < MIN_FILL_GAP)
        {
            return;
        }
        let recent = self.recent(url).await;
        self.memory().last_fill = Some(now);
        let messages = match recent {
            Ok(messages) => messages,
            Err(error) => {
                tracing::warn!(error = %describe(&error), "recent early warnings could not be read");
                return;
            }
        };
        // The service lists the newest first; the oldest go first, so a cancellation follows its warning.
        for message in messages.iter().rev() {
            match decode(message.to_string().as_bytes()) {
                Decoded::Frame(frame) | Decoded::FrameDespite(frame, _)
                    if frame
                        .issued()
                        .is_some_and(|issued| now.duration_since(issued) <= GAP_WINDOW) =>
                {
                    self.dispatch(frame).await;
                }
                Decoded::Frame(_) | Decoded::FrameDespite(..) | Decoded::Ignored | Decoded::Refused(_) => {}
            }
        }
    }

    async fn recent(&self, url: &str) -> Result<Vec<serde_json::Value>, HistoryError> {
        let mut response = self
            .http
            .get(url)
            .timeout(HISTORY_TIMEOUT)
            .send()
            .await
            .map_err(HistoryError::Request)?;
        if !response.status().is_success() {
            return Err(HistoryError::Status(response.status().as_u16()));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(HistoryError::Request)? {
            if body.len() + chunk.len() > MAX_HISTORY_BYTES {
                return Err(HistoryError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&body).map_err(HistoryError::Json)
    }

    /// One message from the stream or its history: a warning or cancellation is handed on; nothing in a message can
    /// stop the stream.
    pub(crate) async fn take(&self, data: &[u8]) {
        match decode(data) {
            Decoded::Frame(frame) => self.dispatch(frame).await,
            Decoded::FrameDespite(frame, error) => {
                tracing::warn!(error = %describe(&error), "early-warning message not read cleanly, relayed");
                self.dispatch(frame).await;
            }
            Decoded::Ignored => {}
            Decoded::Refused(error) => tracing::warn!(error = %describe(&error), "early-warning message not relayed"),
        }
    }

    async fn dispatch(&self, frame: Frame) {
        let Some(alert) = self.alert_for(&frame) else { return };
        let id = alert.id().as_str().to_owned();
        if let Err(error) = self.sink.offer(alert).await {
            tracing::error!(id, error = %describe(&error), "early warning not delivered");
        }
    }

    /// One id for every update of an event, so the filter sends the first message that reaches a person's
    /// prefecture, not a new message each second as the forecast is refined. A cancellation goes to every
    /// prefecture the warning reached.
    fn alert_for(&self, frame: &Frame) -> Option<Alert> {
        let now = self.clock.now();
        let mut memory = self.memory();
        memory
            .events
            .retain(|_, event| now.duration_since(event.seen) < EVENT_MEMORY);
        let issued = frame.issued().unwrap_or(now);
        let (id, prefectures, text) = if frame.is_cancellation() {
            let Some(known) = memory.events.get(frame.event_id()) else {
                tracing::info!(event = frame.event_id(), "cancellation of an unknown warning ignored");
                return None;
            };
            (
                format!("{}-cancel", frame.event_id()),
                known.prefectures.clone(),
                CANCELLED_TEXT.to_owned(),
            )
        } else {
            let event = memory.events.entry(frame.event_id().to_owned()).or_insert(Event {
                prefectures: Vec::new(),
                seen: now,
            });
            event.seen = now;
            let new: Vec<Prefecture> = frame
                .prefectures()
                .iter()
                .filter(|p| !event.prefectures.contains(p))
                .copied()
                .collect();
            event.prefectures.extend(new);
            (
                frame.event_id().to_owned(),
                frame.prefectures().to_vec(),
                frame.text().to_owned(),
            )
        };
        drop(memory);
        let areas = prefectures.into_iter().map(Area::new).collect();
        let alert =
            AlertId::new(&id).and_then(|id| Alert::new(id, AlertKind::EarlyWarning, issued, areas, text, false));
        alert
            .map_err(|error| tracing::warn!(error = %error, "early warning has nothing to relay"))
            .ok()
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests;
