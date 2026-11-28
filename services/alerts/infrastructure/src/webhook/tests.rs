use std::error::Error;
use std::fmt::Write as _;
use std::time::Duration;

use alerts_application::Webhook;
use alerts_domain::{Alert, AlertId, AlertKind};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::{WebhookError, WebhookSender};
use crate::http::http_client;
use crate::message::{TEST_TEXT, WebhookFormat};
use crate::test_server::{Reply, serve};

const SECRET: &str = "very-secret-token";

fn alert(text: &str) -> Alert {
    let issued = "2026-10-18T03:05:00Z".parse().unwrap();
    Alert::new(
        AlertId::new("t-1").unwrap(),
        AlertKind::Tsunami,
        issued,
        vec![],
        text.to_owned(),
        false,
    )
    .unwrap()
}

async fn listener() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").await.unwrap()
}

fn sender_for(listener: &TcpListener) -> WebhookSender {
    let address = format!("http://{}/api/webhooks/1/{SECRET}", listener.local_addr().unwrap());
    WebhookSender::new(&Webhook::parse(&address).unwrap(), http_client().unwrap())
        .unwrap()
        .with_backoff(Duration::from_millis(1))
}

/// The error and every cause under it, as a person would read them.
fn chain(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(inner) = cause {
        write!(text, ": {inner}").unwrap();
        cause = inner.source();
    }
    text
}

#[tokio::test]
async fn a_generic_webhook_gets_one_post_of_structured_json() {
    let listener = listener().await;
    let sender = sender_for(&listener);

    let tsunami = alert("津波警報");
    let (received, sent) = tokio::join!(serve(listener, vec![Reply::status(204)]), sender.send_alert(&tsunami));

    sent.unwrap();
    assert_eq!(sender.format(), WebhookFormat::Json, "127.0.0.1 is not Discord");
    assert_eq!(received.len(), 1);
    assert!(
        received[0].line.starts_with(&format!("POST /api/webhooks/1/{SECRET} ")),
        "{}",
        received[0].line
    );
    assert!(
        received[0]
            .headers
            .to_ascii_lowercase()
            .contains("content-type: application/json")
    );
    assert!(
        received[0].headers.contains("japan-disaster-alerts/"),
        "the user agent names the program"
    );
    let body: Value = serde_json::from_str(&received[0].body).unwrap();
    assert_eq!(
        (body["id"].clone(), body["text"].clone()),
        (json!("t-1"), json!("津波警報"))
    );
}

#[tokio::test]
async fn discord_gets_the_message_in_parts_that_fit() {
    let listener = listener().await;
    let sender = sender_for(&listener).with_format(WebhookFormat::Discord);
    let long = vec!["あ".repeat(900); 5].join("\n");
    let long_alert = alert(&long);

    let (received, sent) = tokio::join!(
        serve(
            listener,
            vec![Reply::status(204), Reply::status(204), Reply::status(204)]
        ),
        sender.send_alert(&long_alert)
    );

    sent.unwrap();
    let contents: Vec<String> = received
        .iter()
        .map(|r| {
            serde_json::from_str::<Value>(&r.body).unwrap()["content"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        contents.len(),
        3,
        "five 900-character lines with the heading and credit are three messages"
    );
    assert!(
        contents.join("\n").contains(&long),
        "the text arrives whole and in order"
    );
}

#[tokio::test]
async fn a_too_many_requests_answer_is_retried_after_the_wait_it_gives() {
    let listener = listener().await;
    let sender = sender_for(&listener);
    let replies = vec![Reply::status(429).header("Retry-After", "0"), Reply::status(204)];

    let x = alert("x");
    let (received, sent) = tokio::join!(serve(listener, replies), sender.send_alert(&x));

    sent.unwrap();
    assert_eq!(received.len(), 2);
}

#[tokio::test]
async fn a_server_error_is_retried_then_given_up() {
    let listener = listener().await;
    let sender = sender_for(&listener);
    let replies = vec![
        Reply::status(500),
        Reply::status(502),
        Reply::status(503).body("down for a moment"),
    ];

    let x = alert("x");
    let (received, sent) = tokio::join!(serve(listener, replies), sender.send_alert(&x));

    assert_eq!(received.len(), 3, "three tries in all");
    assert!(
        matches!(sent, Err(WebhookError::Refused { status: 503, ref body }) if body == "down for a moment"),
        "{sent:?}"
    );
}

#[tokio::test]
async fn a_client_error_is_not_retried() {
    let x = alert("x");
    let listener = listener().await;
    let sender = sender_for(&listener);

    let (received, sent) = tokio::join!(
        serve(listener, vec![Reply::status(404).body("Unknown Webhook")]),
        sender.send_alert(&x)
    );

    assert_eq!(received.len(), 1);
    assert_eq!(
        sent.unwrap_err().to_string(),
        "the webhook answered 404: Unknown Webhook"
    );
}

#[tokio::test]
async fn a_failure_never_quotes_the_webhook_address() {
    let closed = listener().await;
    let sender = sender_for(&closed);
    drop(closed);

    let error = sender.send_alert(&alert("x")).await.unwrap_err();

    assert!(matches!(error, WebhookError::Unreachable(_)), "{error:?}");
    assert!(!chain(&error).contains(SECRET), "{}", chain(&error));
    assert!(!format!("{error:?}").contains(SECRET), "{error:?}");
    assert!(!format!("{sender:?}").contains(SECRET), "{sender:?}");
}

#[tokio::test]
async fn the_test_message_says_it_is_not_an_alert() {
    let listener = listener().await;
    let sender = sender_for(&listener);

    let (received, sent) = tokio::join!(serve(listener, vec![Reply::status(200)]), sender.send_test());

    sent.unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&received[0].body).unwrap(),
        json!({"test": true, "message": TEST_TEXT})
    );
}

#[tokio::test]
async fn a_status_message_is_posted_as_it_is_without_the_alert_wrapper() {
    let listener = listener().await;
    let sender = sender_for(&listener);

    let (received, sent) = tokio::join!(
        serve(listener, vec![Reply::status(200)]),
        sender.send_notice("status", "running")
    );

    sent.unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&received[0].body).unwrap(),
        json!({"status": true, "message": "running"})
    );
}
