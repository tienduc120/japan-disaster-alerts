//! The engine: the alert sources, the relay, and the jobs around them, run with the saved settings and started again
//! whenever the settings window saves new ones.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use alerts_application::{
    ActivityLog, Channels, Relay, Settings, SettingsKeeper, Snapshot, SourceLine, StatusReport, StatusSender, Watch,
    status_text,
};
use alerts_domain::{Filter, Intensity, Location};
use alerts_infrastructure::eew::{EewStream, StreamConfig, StreamStatus};
use alerts_infrastructure::jma::{FeedStatus, JmaPoller, PollerConfig};
use alerts_infrastructure::{
    HistoryFile, HttpClient, SettingsFile, StatusFile, WebhookSender, http_client, tls_config,
};
use jiff::Timestamp;
use platform_clock::{Clock, SystemClock};
use platform_task::Tasks;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_util::sync::CancellationToken;

use crate::{AppFiles, PopupNotifier};

/// How long the jobs have to stop once told to.
const GRACE: Duration = Duration::from_secs(5);
/// How often the status the window shows is written.
const STATUS_EVERY: Duration = Duration::from_secs(2);
/// How often the point up to which the feeds were read is saved; a crash loses at most this much, and catching up
/// finds the alerts of that minute again and knows them as sent.
const HORIZON_EVERY: Duration = Duration::from_secs(60);

/// What the background process asks the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Watch again with the settings just saved.
    Reload,
    Quit,
}

type AppRelay = Relay<PopupNotifier, WebhookSender, Arc<HistoryFile>, SystemClock>;

/// The engine and what outlives a restart with new settings: the history and the recent activity.
#[derive(Debug)]
pub struct Engine {
    files: AppFiles,
    exe: PathBuf,
    history: Arc<HistoryFile>,
    activity: Arc<ActivityLog>,
    started: Timestamp,
}

impl Engine {
    /// `exe` is this program, which the pop-up helper is a launch of.
    pub fn new(files: AppFiles, exe: PathBuf) -> Self {
        let (history, problem) = HistoryFile::open(files.history.clone());
        if let Some(problem) = problem {
            tracing::warn!(error = %problem, "the history is not used");
        }
        Self {
            files,
            exe,
            history: Arc::new(history),
            activity: Arc::default(),
            started: SystemClock.now(),
        }
    }

    /// Watches with the saved settings until told to quit, and starts again with the saved settings on each reload.
    pub async fn supervise(&self, mut commands: UnboundedReceiver<Command>, stop: &CancellationToken) {
        loop {
            let settings = SettingsKeeper::new(SettingsFile::new(self.files.settings.clone()))
                .load()
                .await
                .settings;
            let watching = stop.child_token();
            let run = self.run(settings, watching.clone());
            tokio::pin!(run);
            let mut finished = false;
            let command = tokio::select! {
                command = commands.recv() => command,
                () = stop.cancelled() => None,
                () = &mut run => {
                    finished = true;
                    commands.recv().await
                }
            };
            watching.cancel();
            if !finished {
                run.await;
            }
            match command {
                Some(Command::Reload) => {}
                Some(Command::Quit) | None => return,
            }
        }
    }

    /// Watches until `stop`, or, when the settings have a problem to fix, says it does not watch and waits.
    async fn run(&self, settings: Settings, stop: CancellationToken) {
        match settings.check() {
            Ok(watch) => self.watch(&watch, stop).await,
            Err(problems) => {
                tracing::info!(problems = problems.len(), "not watching until the settings are fixed");
                self.write_status(&Snapshot {
                    watching: false,
                    sources: Vec::new(),
                    recent: self.activity.list(),
                });
                stop.cancelled().await;
            }
        }
    }

    async fn watch(&self, watch: &Watch, stop: CancellationToken) {
        let (client, tls) = match (http_client(), tls_config()) {
            (Ok(client), Ok(tls)) => (client, tls),
            (Err(error), _) | (_, Err(error)) => {
                tracing::error!(error = %error, "the network could not be set up");
                stop.cancelled().await;
                return;
            }
        };
        let relay = Arc::new(self.relay(watch, &client));
        let config = PollerConfig {
            catch_up_since: self.history.horizon(),
            ..PollerConfig::default()
        };
        let poller = JmaPoller::new(client.clone(), config, Arc::clone(&relay), SystemClock);
        let stream = Arc::new(EewStream::new(
            StreamConfig::default(),
            client.clone(),
            tls,
            Arc::clone(&relay),
            SystemClock,
        ));
        let lights = Lights {
            feeds: poller.status(),
            warnings: stream.status(),
        };
        let mut tasks = Tasks::new(&stop, GRACE);
        tasks.spawn("jma", move |stop| async move {
            poller.run(stop).await;
            Ok(())
        });
        tasks.spawn("eew", move |stop| async move {
            stream.run(stop).await;
            Ok(())
        });
        self.spawn_status(&mut tasks, lights.clone());
        self.spawn_horizon(&mut tasks, Arc::clone(&lights.feeds));
        if let (Some(hours), Some(webhook)) = (watch.heartbeat_hours(), watch.webhook()) {
            match WebhookSender::new(webhook, client) {
                Ok(sender) => {
                    let heartbeat = self.heartbeat(watch, hours.get(), sender, relay, lights);
                    tasks.spawn("heartbeat", move |stop| heartbeat.run(stop));
                }
                Err(error) => tracing::warn!(error = %error, "no heartbeat"),
            }
        }
        if let Err(errors) = tasks.wait().await {
            tracing::error!(error = %errors, "the engine stopped with errors");
        }
    }

    fn relay(&self, watch: &Watch, client: &HttpClient) -> AppRelay {
        let mut filter = Filter::new(watch.location(), watch.threshold());
        let now = SystemClock.now();
        for (id, sent_at) in self.history.sent() {
            filter.remember(id, sent_at, now);
        }
        let popup = watch.popup().then(|| PopupNotifier::new(self.exe.clone()));
        let webhook = watch.webhook().and_then(|webhook| {
            WebhookSender::new(webhook, client.clone())
                .map_err(|error| tracing::warn!(error = %error, "the webhook cannot be used"))
                .ok()
        });
        Relay::new(
            filter,
            Channels::new(popup, webhook),
            Arc::clone(&self.history),
            SystemClock,
            Arc::clone(&self.activity),
        )
    }

    /// Writes the status the window shows every few seconds, and once more, as not watching, at the stop.
    fn spawn_status(&self, tasks: &mut Tasks, lights: Lights) {
        let file = StatusFile::new(self.files.status.clone());
        let activity = Arc::clone(&self.activity);
        tasks.spawn("status", move |stop| async move {
            let mut every = tokio::time::interval(STATUS_EVERY);
            let snapshot = |watching| Snapshot {
                watching,
                sources: lights.sources(SystemClock.now()),
                recent: activity.list(),
            };
            loop {
                tokio::select! {
                    () = stop.cancelled() => break,
                    _ = every.tick() => write_status(&file, &snapshot(true)),
                }
            }
            write_status(&file, &snapshot(false));
            Ok(())
        });
    }

    /// Saves how far the feeds were read, every minute and once more at the stop. A failure is logged once.
    fn spawn_horizon(&self, tasks: &mut Tasks, feeds: Arc<FeedStatus>) {
        let history = Arc::clone(&self.history);
        tasks.spawn("history", move |stop| async move {
            let mut every = tokio::time::interval(HORIZON_EVERY);
            let mut warned = false;
            loop {
                tokio::select! {
                    () = stop.cancelled() => break,
                    _ = every.tick() => save_horizon(&history, &feeds, &mut warned),
                }
            }
            save_horizon(&history, &feeds, &mut warned);
            Ok(())
        });
    }

    fn heartbeat(
        &self,
        watch: &Watch,
        hours: u32,
        sender: WebhookSender,
        relay: Arc<AppRelay>,
        lights: Lights,
    ) -> Heartbeat {
        Heartbeat {
            every: Duration::from_secs(u64::from(hours) * 3600),
            sender,
            relay,
            lights,
            started: self.started,
            location: watch.location(),
            threshold: watch.threshold(),
        }
    }

    fn write_status(&self, snapshot: &Snapshot) {
        write_status(&StatusFile::new(self.files.status.clone()), snapshot);
    }
}

/// Saves a horizon newer than the one kept; a failure is logged the first time only.
fn save_horizon(history: &HistoryFile, feeds: &FeedStatus, warned: &mut bool) {
    let Some(horizon) = feeds.horizon().filter(|horizon| Some(*horizon) != history.horizon()) else {
        return;
    };
    if let Err(error) = history.set_horizon(horizon)
        && !std::mem::replace(warned, true)
    {
        tracing::warn!(error = %error, "the history could not be saved");
    }
}

fn write_status(file: &StatusFile, snapshot: &Snapshot) {
    if let Err(error) = file.write(snapshot) {
        tracing::debug!(error = %error, "the status could not be written");
    }
}

/// Posts a status message every so often: it is how a silent death is noticed, since the message stops.
#[derive(Debug)]
struct Heartbeat {
    every: Duration,
    sender: WebhookSender,
    relay: Arc<AppRelay>,
    lights: Lights,
    started: Timestamp,
    location: Location,
    threshold: Intensity,
}

impl Heartbeat {
    async fn run(self, stop: CancellationToken) -> Result<(), platform_task::BoxError> {
        let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + self.every, self.every);
        loop {
            tokio::select! {
                () = stop.cancelled() => return Ok(()),
                _ = ticks.tick() => self.beat().await,
            }
        }
    }

    async fn beat(&self) {
        let sources: Vec<String> = self
            .lights
            .sources(SystemClock.now())
            .into_iter()
            .map(|source| source.text)
            .collect();
        let report = StatusReport {
            started: self.started,
            location: self.location,
            threshold: self.threshold,
            sent: self.relay.sent(),
            sources: &sources,
        };
        // One missed heartbeat is not worth retrying: the next one is the retry.
        if let Err(error) = self.sender.send_status(&status_text(&report)).await {
            tracing::warn!(error = %error, "heartbeat not delivered");
        }
    }
}

/// How the two sources are doing.
#[derive(Debug, Clone)]
struct Lights {
    feeds: Arc<FeedStatus>,
    warnings: Arc<StreamStatus>,
}

impl Lights {
    fn sources(&self, now: Timestamp) -> Vec<SourceLine> {
        vec![
            SourceLine {
                health: self.feeds.health(now),
                text: self.feeds.line(now),
            },
            SourceLine {
                health: self.warnings.health(now),
                text: self.warnings.line(now),
            },
        ]
    }
}

#[cfg(test)]
mod tests;
