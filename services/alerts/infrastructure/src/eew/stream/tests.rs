use std::sync::Arc;
use std::time::Duration;

use alerts_application::Health;
use alerts_application::testing::FakeSink;
use alerts_domain::{AlertKind, Area, Prefecture};
use futures_util::SinkExt;
use jiff::{SignedDuration, Timestamp};
use platform_clock::Clock;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tokio_util::sync::CancellationToken;

use super::{EewStream, StreamConfig};
use crate::http::{http_client, tls_config};
use crate::test_clock::TestClock;
use crate::test_server::{Reply, serve};

/// 14:00:30 in Japan, six seconds after the sample warning was issued.
fn origin() -> Timestamp {
    "2026-10-18T05:00:30Z".parse().unwrap()
}

fn testdata(name: &str) -> String {
    std::fs::read_to_string(format!("{}/testdata/eew/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn warning(event: &str, region: &str) -> String {
    format!(
        r#"{{"code":556,"cancelled":false,"issue":{{"eventId":"{event}","time":"2026/10/18 14:00:24"}},
        "areas":[{{"pref":"{region}","scaleFrom":45,"scaleTo":45}}]}}"#
    )
}

fn cancellation(event: &str) -> String {
    format!(
        r#"{{"code":556,"cancelled":true,"issue":{{"eventId":"{event}","time":"2026/10/18 14:00:50"}},"areas":null}}"#
    )
}

fn prefecture(code: u8) -> Prefecture {
    Prefecture::from_code(code).unwrap()
}

#[expect(clippy::disallowed_methods, reason = "a test is its own composition root")]
fn root_token() -> CancellationToken {
    CancellationToken::new()
}

fn stream(config: StreamConfig, clock: &TestClock) -> (EewStream<Arc<FakeSink>, TestClock>, Arc<FakeSink>) {
    let sink = Arc::new(FakeSink::default());
    let stream = EewStream::new(
        config,
        http_client().unwrap(),
        tls_config().unwrap(),
        Arc::clone(&sink),
        clock.clone(),
    );
    (stream, sink)
}

fn quick(url: String, history_url: Option<String>) -> StreamConfig {
    StreamConfig {
        url,
        history_url,
        min_backoff: Duration::from_millis(20),
        max_backoff: Duration::from_millis(40),
        ping_every: Duration::from_millis(50),
        pong_wait: Duration::from_millis(400),
    }
}

/// Waits until the fake relay has been offered `count` alerts.
async fn offered(sink: &FakeSink, count: usize) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while sink.offered().len() < count {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_warning_reaches_the_relay_with_its_event_id_and_prefectures() {
    let clock = TestClock::at(origin());
    let (stream, sink) = stream(StreamConfig::default(), &clock);

    stream.take(testdata("warning_chiba.json").as_bytes()).await;

    let alerts = sink.offered();
    assert_eq!(alerts.len(), 1);
    assert_eq!(
        (alerts[0].id().as_str(), alerts[0].kind()),
        ("20261018140005", AlertKind::EarlyWarning)
    );
    assert_eq!(
        alerts[0].areas(),
        [
            Area::new(prefecture(12)),
            Area::new(prefecture(13)),
            Area::new(prefecture(14))
        ]
    );
    assert!(alerts[0].text().starts_with("【緊急地震速報（警報）】"));
}

#[tokio::test]
async fn every_update_of_a_warning_keeps_one_id_so_only_the_first_is_sent() {
    let clock = TestClock::at(origin());
    let (stream, sink) = stream(StreamConfig::default(), &clock);

    stream.take(warning("E1", "東京").as_bytes()).await;
    stream.take(warning("E1", "千葉").as_bytes()).await;

    let ids: Vec<String> = sink.offered().iter().map(|a| a.id().as_str().to_owned()).collect();
    assert_eq!(
        ids,
        ["E1", "E1"],
        "the filter sends the first that reaches a person's prefecture"
    );
}

#[tokio::test]
async fn a_cancellation_goes_to_every_prefecture_the_warning_reached() {
    let clock = TestClock::at(origin());
    let (stream, sink) = stream(StreamConfig::default(), &clock);
    stream.take(warning("E1", "東京").as_bytes()).await;
    stream.take(warning("E1", "千葉").as_bytes()).await;

    stream.take(cancellation("E1").as_bytes()).await;

    let cancel = sink.offered().pop().unwrap();
    assert_eq!(cancel.id().as_str(), "E1-cancel");
    assert_eq!(cancel.areas(), [Area::new(prefecture(13)), Area::new(prefecture(12))]);
    assert_eq!(
        cancel.text(),
        "【緊急地震速報（警報）】先ほどの緊急地震速報（警報）は取り消されました。"
    );
}

#[tokio::test]
async fn a_cancellation_of_an_unknown_or_forgotten_warning_is_ignored() {
    let clock = TestClock::at(origin());
    let (stream, sink) = stream(StreamConfig::default(), &clock);
    stream.take(cancellation("never-seen").as_bytes()).await;
    stream.take(warning("E1", "東京").as_bytes()).await;

    clock.advance(SignedDuration::from_hours(3));
    stream.take(cancellation("E1").as_bytes()).await;

    assert_eq!(sink.offered().len(), 1, "only the warning");
}

#[tokio::test]
async fn before_connecting_the_status_says_so_and_raises_no_alarm() {
    let clock = TestClock::at(origin());
    let (stream, _) = stream(StreamConfig::default(), &clock);
    let status = stream.status();

    assert_eq!(status.health(clock.now()), Health::Starting);
    assert!(
        status.line(clock.now()).contains("not connected yet"),
        "{}",
        status.line(clock.now())
    );
}

#[tokio::test]
async fn a_warning_sent_over_the_socket_reaches_the_relay_while_the_stream_shows_connected() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/v2/ws", listener.local_addr().unwrap());
    let clock = TestClock::at(origin());
    let (stream, sink) = stream(quick(url, None), &clock);
    let status = stream.status();
    let stop = root_token();
    let server = async {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(tcp).await.unwrap();
        socket.send(Message::text(warning("E1", "東京"))).await.unwrap();
        offered(&sink, 1).await;
        let connected = (status.health(clock.now()), status.line(clock.now()));
        stop.cancel();
        connected
    };

    let ((), (health, line)) = tokio::join!(stream.run(stop.clone()), server);

    assert_eq!(health, Health::Up);
    assert!(line.contains("connected since"), "{line}");
}

#[tokio::test]
async fn a_dropped_connection_is_made_again() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/v2/ws", listener.local_addr().unwrap());
    let clock = TestClock::at(origin());
    let (stream, sink) = stream(quick(url, None), &clock);
    let stop = root_token();
    let server = async {
        let (first, _) = listener.accept().await.unwrap();
        drop(tokio_tungstenite::accept_async(first).await.unwrap());
        let (second, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(second).await.unwrap();
        socket.send(Message::text(warning("E2", "大阪"))).await.unwrap();
        offered(&sink, 1).await;
        stop.cancel();
    };

    tokio::join!(stream.run(stop.clone()), server);

    assert_eq!(sink.offered()[0].id().as_str(), "E2");
}

#[tokio::test]
async fn a_silent_connection_is_replaced() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/v2/ws", listener.local_addr().unwrap());
    let clock = TestClock::at(origin());
    let (stream, sink) = stream(quick(url, None), &clock);
    let stop = root_token();
    let server = async {
        // The first connection never reads, so the pings go unanswered.
        let (first, _) = listener.accept().await.unwrap();
        let _silent = tokio_tungstenite::accept_async(first).await.unwrap();
        let (second, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(second).await.unwrap();
        socket.send(Message::text(warning("E3", "京都"))).await.unwrap();
        offered(&sink, 1).await;
        stop.cancel();
    };

    tokio::join!(stream.run(stop.clone()), server);

    assert_eq!(sink.offered().len(), 1);
}

#[tokio::test]
async fn after_connecting_recent_warnings_from_history_are_relayed_and_older_ones_are_not() {
    let socket_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let history_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/v2/ws", socket_listener.local_addr().unwrap());
    let history_url = format!("http://{}/v2/history", history_listener.local_addr().unwrap());
    let clock = TestClock::at(origin());
    let (stream, sink) = stream(quick(url, Some(history_url)), &clock);
    let old = warning("OLD", "東京").replace("14:00:24", "13:50:00");
    // Newest first, as the service lists them.
    let history = format!("[{},{}]", warning("RECENT", "東京"), old);
    let stop = root_token();
    let socket_server = async {
        let (tcp, _) = socket_listener.accept().await.unwrap();
        let socket = tokio_tungstenite::accept_async(tcp).await.unwrap();
        offered(&sink, 1).await;
        stop.cancel();
        socket
    };

    tokio::join!(
        stream.run(stop.clone()),
        socket_server,
        serve(history_listener, vec![Reply::status(200).body(&history)])
    );

    let ids: Vec<String> = sink.offered().iter().map(|a| a.id().as_str().to_owned()).collect();
    assert_eq!(ids, ["RECENT"], "ten minutes old is history, not a warning");
}

#[tokio::test]
async fn running_stops_when_told_even_while_connecting() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/v2/ws", listener.local_addr().unwrap());
    let clock = TestClock::at(origin());
    let (stream, _) = stream(quick(url, None), &clock);
    let stop = root_token();
    let stopper = async {
        // The listener never answers the handshake.
        tokio::time::sleep(Duration::from_millis(200)).await;
        stop.cancel();
    };

    let ran = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(stream.run(stop.clone()), stopper)
    })
    .await;

    assert!(ran.is_ok(), "the run ended soon after the stop");
    drop(listener);
}

#[tokio::test]
async fn connecting_for_a_while_without_success_turns_the_light_red() {
    let clock = TestClock::at(origin());
    let (stream, _) = stream(quick("ws://127.0.0.1:9/".to_owned(), None), &clock);
    let status = stream.status();
    let stop = root_token();
    let watcher = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let early = status.health(clock.now());
        clock.advance(SignedDuration::from_mins(1));
        let late = (status.health(clock.now()), status.line(clock.now()));
        stop.cancel();
        (early, late)
    };

    let ((), (early, (late, line))) = tokio::join!(stream.run(stop.clone()), watcher);

    assert_eq!((early, late), (Health::Starting, Health::Down));
    assert!(line.contains("NOT connected since"), "{line}");
}
