//! Watches JMA's feeds once a minute and hands new, relevant alerts to the relay. A good guest of JMA: feeds are asked
//! for with `If-None-Match`, a telegram is never downloaded twice, and nothing is downloaded from outside JMA's data
//! address.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use alerts_application::{AlertSink, Health};
use alerts_domain::Alert;
use jiff::{SignedDuration, Timestamp};
use platform_clock::Clock;
use tokio_util::sync::CancellationToken;

use super::{Decoded, Entry, FeedError, decode, parse_feed, wanted};
use crate::errors::describe;

const FEED_BASE: &str = "https://www.data.jma.go.jp/developer/xml/feed/";
const DATA_BASE: &str = "https://www.data.jma.go.jp/developer/xml/data/";
/// How often JMA updates the feeds and how long its CDN caches them; never poll faster.
const INTERVAL: Duration = Duration::from_secs(60);
/// The long feeds are large, so a request may take longer than a webhook's.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_FEED_BYTES: usize = 8 << 20;
const MAX_TELEGRAM_BYTES: usize = 4 << 20;
/// Longer than the ten minutes a high-frequency feed keeps an entry, so a telegram is never seen twice.
const REMEMBER_SEEN: SignedDuration = SignedDuration::from_hours(1);
/// How long the feeds may go unread before the poller assumes it missed something and catches up.
const STALE_AFTER: SignedDuration = SignedDuration::from_mins(5);
/// How far back catching up goes: news from yesterday is not worth a message.
const MAX_CATCH_UP: SignedDuration = SignedDuration::from_hours(12);
/// How many times the large long feeds are read for one gap when a telegram keeps failing.
const MAX_CATCH_UP_TRIES: u32 = 5;

/// Where the feeds are and which to read. The defaults are JMA's own.
#[derive(Debug, Clone)]
pub struct PollerConfig {
    pub feed_base: String,
    /// A telegram is only downloaded from under this address, so a feed cannot send the program elsewhere.
    pub data_base: String,
    /// Read every interval: the high-frequency earthquake and volcano feed, and the "extra" one.
    pub feeds: Vec<String>,
    /// The long feeds, read when catching up; they hold the last few days.
    pub replay_feeds: Vec<String>,
    pub interval: Duration,
    /// When an earlier run last read the feeds in full; anything published after it is relayed, marked late.
    /// `None` is a first run, which relays nothing from the past.
    pub catch_up_since: Option<Timestamp>,
}

impl Default for PollerConfig {
    fn default() -> Self {
        Self {
            feed_base: FEED_BASE.to_owned(),
            data_base: DATA_BASE.to_owned(),
            feeds: vec!["eqvol.xml".to_owned(), "extra.xml".to_owned()],
            replay_feeds: vec!["eqvol_l.xml".to_owned(), "extra_l.xml".to_owned()],
            interval: INTERVAL,
            catch_up_since: None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PollError {
    #[error("feed {feed} could not be downloaded")]
    Download {
        feed: String,
        #[source]
        source: DownloadError,
    },
    #[error("feed {feed} could not be read")]
    Feed {
        feed: String,
        #[source]
        source: FeedError,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("the request failed")]
    Request(#[source] reqwest::Error),
    #[error("JMA answered {0}")]
    Status(u16),
    #[error("the answer is larger than {0} bytes")]
    TooLarge(usize),
}

/// How the feeds are doing, shared with whoever shows it.
#[derive(Debug, Default)]
pub struct FeedStatus {
    inner: Mutex<StatusInner>,
}

#[derive(Debug, Default, Clone, Copy)]
struct StatusInner {
    horizon: Option<Timestamp>,
    started: Option<Timestamp>,
}

impl FeedStatus {
    /// When every feed was last read in full: the point up to which nothing can have been missed.
    pub fn horizon(&self) -> Option<Timestamp> {
        self.read().horizon
    }

    pub fn health(&self, now: Timestamp) -> Health {
        judge(self.read(), now)
    }

    /// One line about the feeds, for the heartbeat and the settings window.
    pub fn line(&self, now: Timestamp) -> String {
        let inner = self.read();
        match (judge(inner, now), inner.horizon) {
            (Health::Starting, _) => "JMA feeds: not read yet".to_owned(),
            (_, None) => format!(
                "JMA feeds: NOT read yet, trying since {}",
                in_jst(inner.started.unwrap_or(now))
            ),
            (Health::Down, Some(horizon)) => format!("JMA feeds: NOT read since {}", in_jst(horizon)),
            (Health::Up, Some(horizon)) => match now.duration_since(horizon).as_mins() {
                0 => "JMA feeds: OK, last read in full less than a minute ago".to_owned(),
                minutes => format!("JMA feeds: OK, last read in full {minutes} minutes ago"),
            },
        }
    }

    fn read(&self) -> StatusInner {
        *self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_horizon(&self, at: Timestamp) {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).horizon = Some(at);
    }

    fn mark_started(&self, at: Timestamp) {
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .started
            .get_or_insert(at);
    }
}

/// Feeds never read count from the start, so a network that never lets them through (a hotel's login page) turns the
/// light red instead of leaving it waiting.
fn judge(inner: StatusInner, now: Timestamp) -> Health {
    match inner.horizon {
        None if inner
            .started
            .is_none_or(|started| now.duration_since(started) <= STALE_AFTER) =>
        {
            Health::Starting
        }
        None => Health::Down,
        Some(horizon) if now.duration_since(horizon) > STALE_AFTER => Health::Down,
        Some(_) => Health::Up,
    }
}

/// Japan has no daylight saving time, so its time is a fixed nine hours ahead.
fn in_jst(at: Timestamp) -> String {
    let jst = jiff::tz::TimeZone::fixed(jiff::tz::Offset::constant(9));
    format!("{} JST", at.to_zoned(jst).strftime("%Y-%m-%d %H:%M"))
}

/// What a feed request found.
enum Fetched {
    Unchanged,
    Changed(Vec<Entry>, Option<String>),
}

enum Download {
    NotModified,
    Body(Vec<u8>, Option<String>),
}

/// The state of catching up on one gap, so the large long feeds are read once per gap, and only a few times when a
/// telegram keeps failing.
#[derive(Debug, Default)]
struct Episode {
    done: bool,
    tries: u32,
    finished_feeds: HashSet<String>,
}

/// Polls JMA's feeds until stopped.
#[derive(Debug)]
pub struct JmaPoller<S, C> {
    client: reqwest::Client,
    config: PollerConfig,
    sink: S,
    clock: C,
    status: Arc<FeedStatus>,
    etags: HashMap<String, String>,
    primed: HashSet<String>,
    seen: HashMap<String, Timestamp>,
    episode: Episode,
}

impl<S: AlertSink, C: Clock> JmaPoller<S, C> {
    pub fn new(client: reqwest::Client, config: PollerConfig, sink: S, clock: C) -> Self {
        let status = FeedStatus::default();
        status.inner.lock().unwrap_or_else(PoisonError::into_inner).horizon = config.catch_up_since;
        Self {
            client,
            config,
            sink,
            clock,
            status: Arc::new(status),
            etags: HashMap::new(),
            primed: HashSet::new(),
            seen: HashMap::new(),
            episode: Episode::default(),
        }
    }

    pub fn status(&self) -> Arc<FeedStatus> {
        Arc::clone(&self.status)
    }

    /// Polls until `stop` is cancelled, which is a clean shutdown. A feed that cannot be reached is logged and tried
    /// again on the next poll; it never stops the loop.
    pub async fn run(mut self, stop: CancellationToken) {
        while !stop.is_cancelled() {
            tokio::select! {
                () = stop.cancelled() => return,
                () = self.cycle() => {}
            }
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(self.config.interval) => {}
            }
        }
    }

    /// One round: catch up if the feeds have gone unread for too long, read every feed, and when all went well move
    /// the horizon to now. On a first run the first good read of each feed is only a baseline: what it already holds
    /// was published before the program was watching.
    pub async fn cycle(&mut self) {
        let now = self.clock.now();
        self.status.mark_started(now);
        let horizon = self.status.horizon();
        let mut complete = true;
        if let Some(horizon) = horizon
            && now.duration_since(horizon) > STALE_AFTER
            && !self.episode.done
        {
            self.episode.tries += 1;
            let since = horizon.max(now.checked_sub(MAX_CATCH_UP).unwrap_or(horizon));
            if self.catch_up(since).await || self.episode.tries >= MAX_CATCH_UP_TRIES {
                self.episode.done = true;
            } else {
                complete = false;
            }
        }
        for feed in self.config.feeds.clone() {
            if let Err(error) = self.poll_feed(&feed, horizon).await {
                complete = false;
                tracing::warn!(feed, error = %describe(&error), "feed poll failed");
            }
        }
        if complete {
            self.status.set_horizon(now);
            // A new gap can only open after this moment.
            self.episode = Episode::default();
        }
    }

    /// Reads the long feeds once, oldest first, and hands every relevant telegram on, whatever was seen before, so a
    /// person can check what the program would have done over the last few days.
    pub async fn replay(&self) -> Result<(), PollError> {
        for feed in self.config.replay_feeds.clone() {
            let Fetched::Changed(mut entries, _) = self.read_feed(&feed, None).await? else {
                continue;
            };
            sort_oldest_first(&mut entries);
            for entry in entries.iter().filter(|entry| wanted(entry)) {
                self.deliver(entry).await;
            }
        }
        Ok(())
    }

    /// Reads the long feeds for telegrams published after `since` and hands them on. True when nothing is left to
    /// retry; a feed already finished is not read again for the same gap.
    async fn catch_up(&mut self, since: Timestamp) -> bool {
        let mut finished = true;
        for feed in self.config.replay_feeds.clone() {
            if !self.episode.finished_feeds.contains(&feed) && !self.catch_up_feed(&feed, since).await {
                finished = false;
            }
        }
        finished
    }

    /// One long feed; true when everything it held for the gap was delivered.
    async fn catch_up_feed(&mut self, feed: &str, since: Timestamp) -> bool {
        let entries = match self.read_feed(feed, None).await {
            Ok(Fetched::Changed(entries, _)) => entries,
            Ok(Fetched::Unchanged) => return false,
            Err(error) => {
                tracing::warn!(feed, error = %describe(&error), "catching up could not read a feed, will retry");
                return false;
            }
        };
        let delivered = self.relay_missed(entries, since).await;
        if delivered {
            self.episode.finished_feeds.insert(feed.to_owned());
        }
        delivered
    }

    /// Hands on the wanted entries published after `since` that were not seen, oldest first; true when every one
    /// was delivered.
    async fn relay_missed(&mut self, mut entries: Vec<Entry>, since: Timestamp) -> bool {
        sort_oldest_first(&mut entries);
        let mut delivered = true;
        for entry in entries {
            let missed = wanted(&entry) && entry.updated().is_some_and(|updated| updated > since);
            if !missed || self.seen.contains_key(entry.id()) {
                continue;
            }
            if self.deliver(&entry).await {
                self.seen.insert(entry.id().to_owned(), self.clock.now());
            } else {
                delivered = false;
            }
        }
        delivered
    }

    async fn poll_feed(&mut self, feed: &str, horizon: Option<Timestamp>) -> Result<(), PollError> {
        let etag = self.etags.get(feed).cloned();
        let Fetched::Changed(entries, new_etag) = self.read_feed(feed, etag.as_deref()).await? else {
            return Ok(());
        };
        let retry = self.process(feed, entries, horizon).await;
        match new_etag {
            // Something must be offered again, so the next poll must read the feed in full, not hear "unchanged".
            Some(etag) if !retry => {
                self.etags.insert(feed.to_owned(), etag);
            }
            _ => {
                self.etags.remove(feed);
            }
        }
        Ok(())
    }

    /// Handles the entries not seen yet; true when any must be tried again. On a feed's first read, entries from
    /// before the horizon are only remembered; with no horizon, which is a first run, all of them are.
    async fn process(&mut self, feed: &str, mut entries: Vec<Entry>, horizon: Option<Timestamp>) -> bool {
        let now = self.clock.now();
        sort_oldest_first(&mut entries);
        let baseline = self.primed.insert(feed.to_owned());
        let mut retry = false;
        for entry in entries {
            if self.seen.contains_key(entry.id()) {
                continue;
            }
            let before_horizon = horizon.is_none_or(|horizon| entry.updated().is_none_or(|updated| updated <= horizon));
            if !wanted(&entry) || (baseline && before_horizon) || self.deliver(&entry).await {
                self.seen.insert(entry.id().to_owned(), now);
            } else {
                retry = true;
            }
        }
        self.seen.retain(|_, at| now.duration_since(*at) < REMEMBER_SEEN);
        retry
    }

    /// Downloads one telegram, decodes it, and hands it on; false when it should be tried again.
    async fn deliver(&self, entry: &Entry) -> bool {
        let name = entry.name().unwrap_or_default();
        if !entry.id().starts_with(&self.config.data_base) {
            tracing::warn!(name, "telegram outside JMA's data address ignored");
            return true;
        }
        let data = match self.get(entry.id(), None, MAX_TELEGRAM_BYTES).await {
            Ok(Download::Body(data, _)) => data,
            Ok(Download::NotModified) => return true,
            Err(error) => {
                tracing::warn!(name, error = %describe(&error), "telegram download failed, will retry");
                return false;
            }
        };
        match decode(entry, &data, self.clock.now()) {
            Decoded::Relay(alert) => self.hand_on(alert).await,
            Decoded::RelayDespite(alert, error) => {
                tracing::warn!(name, error = %describe(&error), "telegram not read cleanly, relayed from the feed summary");
                self.hand_on(alert).await
            }
            Decoded::Skip => true,
            Decoded::Refused(error) => {
                tracing::error!(name, error = %describe(&error), "telegram not relayed");
                true
            }
        }
    }

    async fn hand_on(&self, alert: Alert) -> bool {
        let id = alert.id().as_str().to_owned();
        match self.sink.offer(alert).await {
            Ok(()) => true,
            Err(error) => {
                tracing::error!(id, error = %describe(&error), "alert not delivered, will retry");
                false
            }
        }
    }

    async fn read_feed(&self, feed: &str, etag: Option<&str>) -> Result<Fetched, PollError> {
        let address = format!("{}{feed}", self.config.feed_base);
        let download = self
            .get(&address, etag, MAX_FEED_BYTES)
            .await
            .map_err(|source| PollError::Download {
                feed: feed.to_owned(),
                source,
            })?;
        match download {
            Download::NotModified => Ok(Fetched::Unchanged),
            Download::Body(data, etag) => {
                let entries = parse_feed(&data).map_err(|source| PollError::Feed {
                    feed: feed.to_owned(),
                    source,
                })?;
                Ok(Fetched::Changed(entries, etag))
            }
        }
    }

    async fn get(&self, address: &str, etag: Option<&str>, limit: usize) -> Result<Download, DownloadError> {
        let mut request = self.client.get(address).timeout(REQUEST_TIMEOUT);
        if let Some(etag) = etag {
            request = request.header(reqwest::header::IF_NONE_MATCH, etag);
        }
        let mut response = request.send().await.map_err(DownloadError::Request)?;
        match response.status() {
            reqwest::StatusCode::NOT_MODIFIED => return Ok(Download::NotModified),
            reqwest::StatusCode::OK => {}
            status => return Err(DownloadError::Status(status.as_u16())),
        }
        let etag = response
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(DownloadError::Request)? {
            if body.len() + chunk.len() > limit {
                return Err(DownloadError::TooLarge(limit));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Download::Body(body, etag))
    }
}

fn sort_oldest_first(entries: &mut [Entry]) {
    entries.sort_by_key(Entry::updated);
}

#[cfg(test)]
mod tests;
