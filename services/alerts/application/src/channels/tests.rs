use alerts_domain::{Alert, AlertId, AlertKind};
use jiff::Timestamp;

use super::{Channels, DeliveryError};
use crate::testing::{CallLog, FakeNotifier, calls};

fn alert() -> Alert {
    let issued: Timestamp = "2026-10-18T03:00:00Z".parse().unwrap();
    Alert::new(
        AlertId::new("eq-1").unwrap(),
        AlertKind::EarlyWarning,
        issued,
        vec![],
        "緊急地震速報".to_owned(),
        false,
    )
    .unwrap()
}

#[tokio::test]
async fn the_popup_is_told_before_the_webhook() {
    let log = CallLog::default();
    let channels = Channels::new(
        Some(FakeNotifier::working("pop-up", &log)),
        Some(FakeNotifier::working("webhook", &log)),
    );

    channels.deliver(&alert()).await.unwrap();

    assert_eq!(
        calls(&log),
        ["pop-up: eq-1", "webhook: eq-1"],
        "a slow webhook must never hold up the pop-up"
    );
}

#[tokio::test]
async fn an_alert_counts_as_delivered_when_any_channel_carried_it() {
    let log = CallLog::default();
    let dead_webhook = Channels::new(
        Some(FakeNotifier::working("pop-up", &log)),
        Some(FakeNotifier::failing("webhook", &log)),
    );
    let no_screen = Channels::new(
        Some(FakeNotifier::failing("pop-up", &log)),
        Some(FakeNotifier::working("webhook", &log)),
    );

    assert!(dead_webhook.deliver(&alert()).await.is_ok(), "the pop-up carried it");
    assert!(no_screen.deliver(&alert()).await.is_ok(), "the webhook carried it");
}

#[tokio::test]
async fn an_alert_is_lost_only_when_every_channel_fails_and_the_error_says_why() {
    let log = CallLog::default();
    let channels = Channels::new(
        Some(FakeNotifier::failing("pop-up", &log)),
        Some(FakeNotifier::failing("webhook", &log)),
    );

    let error = channels.deliver(&alert()).await.unwrap_err();

    assert!(matches!(&error, DeliveryError::AllFailed { failures } if failures.len() == 2));
    assert_eq!(
        error.to_string(),
        "the pop-up failed: it is down; the webhook failed: it is down"
    );
}

#[tokio::test]
async fn a_channel_that_is_turned_off_is_skipped_not_failed() {
    let log = CallLog::default();
    let webhook_only = Channels::new(None::<FakeNotifier>, Some(FakeNotifier::working("webhook", &log)));

    webhook_only.deliver(&alert()).await.unwrap();

    assert_eq!(calls(&log), ["webhook: eq-1"]);
}

#[tokio::test]
async fn with_no_channel_at_all_delivering_is_an_error() {
    let nobody = Channels::new(None::<FakeNotifier>, None::<FakeNotifier>);

    let error = nobody.deliver(&alert()).await.unwrap_err();

    assert!(matches!(error, DeliveryError::NoChannel), "{error}");
}
