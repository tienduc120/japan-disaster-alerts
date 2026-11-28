use std::sync::Arc;

use alerts_domain::{Alert, AlertId, AlertKind, Area, Filter, Intensity, Location, Prefecture};
use jiff::Timestamp;
use platform_clock::FixedClock;

use super::Relay;
use crate::testing::{CallLog, FakeHistory, FakeNotifier, calls};
use crate::{ActivityLog, Channels, Outcome};

const TOKYO: u8 = 13;
const OSAKA: u8 = 27;

fn now() -> Timestamp {
    "2026-10-18T03:00:30Z".parse().unwrap()
}

fn tsunami(id: &str, code: u8) -> Alert {
    let area = Area::new(Prefecture::from_code(code).unwrap());
    Alert::new(
        AlertId::new(id).unwrap(),
        AlertKind::Tsunami,
        now(),
        vec![area],
        "津波警報".to_owned(),
        false,
    )
    .unwrap()
}

fn in_tokyo() -> Filter {
    Filter::new(
        Location::of([Prefecture::from_code(TOKYO).unwrap()]).unwrap(),
        Intensity::FiveLower,
    )
}

type TestRelay = Relay<FakeNotifier, FakeNotifier, FakeHistory, FixedClock>;

fn relay(popup: FakeNotifier, webhook: FakeNotifier, history: FakeHistory, activity: &Arc<ActivityLog>) -> TestRelay {
    Relay::new(
        in_tokyo(),
        Channels::new(Some(popup), Some(webhook)),
        history,
        FixedClock(now()),
        Arc::clone(activity),
    )
}

fn working(log: &CallLog) -> TestRelay {
    relay(
        FakeNotifier::working("pop-up", log),
        FakeNotifier::working("webhook", log),
        FakeHistory::default(),
        &Arc::default(),
    )
}

#[tokio::test]
async fn a_relevant_alert_is_sent_once_and_a_repeat_is_not() {
    let log = CallLog::default();
    let relay = working(&log);

    relay.handle(tsunami("t-1", TOKYO)).await.unwrap();
    relay.handle(tsunami("t-1", TOKYO)).await.unwrap();

    assert_eq!(calls(&log), ["pop-up: t-1", "webhook: t-1"], "told once, pop-up first");
    assert_eq!(relay.sent(), 1);
}

#[tokio::test]
async fn an_alert_for_elsewhere_is_not_sent_and_is_not_an_error() {
    let log = CallLog::default();
    let relay = working(&log);

    let handled = relay.handle(tsunami("t-1", OSAKA)).await;

    assert!(handled.is_ok(), "holding an alert back is not a failure");
    assert_eq!(calls(&log), Vec::<String>::new(), "nobody was told");
    assert_eq!(relay.sent(), 0);
}

#[tokio::test]
async fn a_failed_send_is_reported_and_the_alert_can_be_offered_again() {
    let log = CallLog::default();
    let activity = Arc::default();
    let broken = relay(
        FakeNotifier::failing("pop-up", &log),
        FakeNotifier::failing("webhook", &log),
        FakeHistory::default(),
        &activity,
    );

    let error = broken.handle(tsunami("t-1", TOKYO)).await.unwrap_err();
    let again = broken.handle(tsunami("t-1", TOKYO)).await.unwrap_err();

    assert_eq!(error.to_string(), "alert t-1 could not be sent");
    assert_eq!(
        calls(&log).len(),
        4,
        "the second offer was tried, not dropped as a repeat of a lost alert"
    );
    assert_eq!(again.to_string(), error.to_string());
}

#[tokio::test]
async fn a_sent_alert_is_remembered_in_the_history_with_the_time() {
    let history = FakeHistory::default();
    let log = CallLog::default();
    let relay = relay(
        FakeNotifier::working("pop-up", &log),
        FakeNotifier::working("webhook", &log),
        history,
        &Arc::default(),
    );

    relay.handle(tsunami("t-1", TOKYO)).await.unwrap();

    assert_eq!(relay.history.marked(), [("t-1".to_owned(), now())]);
}

#[tokio::test]
async fn failing_to_save_the_history_never_stops_an_alert() {
    let log = CallLog::default();
    let relay = relay(
        FakeNotifier::working("pop-up", &log),
        FakeNotifier::working("webhook", &log),
        FakeHistory::failing(),
        &Arc::default(),
    );

    relay.handle(tsunami("t-1", TOKYO)).await.unwrap();
    relay.handle(tsunami("t-2", TOKYO)).await.unwrap();

    assert_eq!(
        relay.sent(),
        2,
        "both alerts went out though the history could not be saved"
    );
}

#[tokio::test]
async fn recent_activity_shows_what_was_sent_what_was_not_and_what_failed() {
    let log = CallLog::default();
    let activity = Arc::default();
    let sending = relay(
        FakeNotifier::working("pop-up", &log),
        FakeNotifier::failing("webhook", &log),
        FakeHistory::default(),
        &activity,
    );
    let failing = relay(
        FakeNotifier::failing("pop-up", &log),
        FakeNotifier::failing("webhook", &log),
        FakeHistory::default(),
        &activity,
    );

    sending.handle(tsunami("sent", TOKYO)).await.unwrap();
    sending.handle(tsunami("elsewhere", OSAKA)).await.unwrap();
    failing.handle(tsunami("lost", TOKYO)).await.unwrap_err();

    let outcomes: Vec<Outcome> = activity.list().into_iter().map(|a| a.outcome).collect();
    assert_eq!(
        outcomes,
        [
            Outcome::CouldNotSend {
                reason: "the pop-up failed: it is down; the webhook failed: it is down".to_owned()
            },
            Outcome::NotSent {
                reason: "outside the chosen places",
                elsewhere: true
            },
            Outcome::Sent,
        ],
        "newest first, and the activity log outlives one relay"
    );
}

#[tokio::test]
async fn a_source_offers_its_alerts_to_the_relay() {
    use crate::AlertSink;
    let log = CallLog::default();
    let relay = working(&log);

    relay.offer(tsunami("t-1", TOKYO)).await.unwrap();

    assert_eq!(calls(&log), ["pop-up: t-1", "webhook: t-1"]);
}
