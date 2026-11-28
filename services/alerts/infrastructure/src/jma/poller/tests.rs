mod fake_jma;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use alerts_application::Health;
use alerts_application::testing::FakeSink;
use jiff::{SignedDuration, Timestamp};
use platform_clock::Clock;
use tokio_util::sync::CancellationToken;

use self::fake_jma::{FakeJma, Item};
use super::{JmaPoller, PollerConfig};
use crate::http::http_client;

const QUAKE_A: &str = "20261018100000_0_VXSE53_270000.xml";
const QUAKE_B: &str = "20261018113000_0_VXSE53_130000.xml";
const QUAKE_C: &str = "20261018080000_0_VXSE53_130000.xml";

/// 21:00 in Japan.
fn origin() -> Timestamp {
    "2026-10-18T12:00:00Z".parse().unwrap()
}

fn minutes(count: i64) -> SignedDuration {
    SignedDuration::from_mins(count)
}

fn testdata(name: &str) -> String {
    std::fs::read_to_string(format!("{}/testdata/jma/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn quake_at(file: &str, updated: Timestamp) -> Item {
    Item {
        file: file.to_owned(),
        id: None,
        content: "【震源・震度情報】地震がありました。".to_owned(),
        updated,
    }
}

/// A clock the test moves.
#[derive(Debug, Clone)]
struct TestClock(Arc<Mutex<Timestamp>>);

impl TestClock {
    fn at(now: Timestamp) -> Self {
        Self(Arc::new(Mutex::new(now)))
    }

    fn advance(&self, by: SignedDuration) {
        let mut now = self.0.lock().unwrap();
        *now += by;
    }
}

impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

struct Harness {
    fake: FakeJma,
    clock: TestClock,
    sink: Arc<FakeSink>,
    poller: JmaPoller<Arc<FakeSink>, TestClock>,
}

impl Harness {
    async fn new(since: Option<Timestamp>) -> Self {
        let fake = FakeJma::start().await;
        let clock = TestClock::at(origin());
        let sink = Arc::new(FakeSink::default());
        let config = PollerConfig {
            feed_base: fake.feed_base(),
            data_base: fake.data_base(),
            catch_up_since: since,
            ..PollerConfig::default()
        };
        let poller = JmaPoller::new(http_client().unwrap(), config, Arc::clone(&sink), clock.clone());
        Self {
            fake,
            clock,
            sink,
            poller,
        }
    }

    /// One poll, with the fake answering while it runs.
    async fn cycle(&mut self) {
        let Self { fake, poller, .. } = self;
        tokio::select! {
            () = fake.serve() => {}
            () = poller.cycle() => {}
        }
    }

    async fn cycles(&mut self, count: usize) {
        for _ in 0..count {
            self.cycle().await;
        }
    }

    fn offered(&self) -> Vec<(String, bool)> {
        self.sink
            .offered()
            .iter()
            .map(|a| (a.id().as_str().to_owned(), a.is_late()))
            .collect()
    }
}

#[tokio::test]
async fn a_new_telegram_is_relayed_but_not_what_the_first_poll_already_held() {
    let mut h = Harness::new(None).await;
    h.fake.put(QUAKE_A, &testdata("VXSE53_kumamoto.xml"));
    h.fake.put(QUAKE_B, &testdata("VXSE53_strong.xml"));
    h.fake.add("eqvol.xml", quake_at(QUAKE_A, origin() - minutes(5)));
    h.cycle().await;

    h.fake.add("eqvol.xml", quake_at(QUAKE_B, origin() - minutes(1)));
    h.cycle().await;

    assert_eq!(h.offered(), [("20261018113000_0_VXSE53_130000".to_owned(), false)]);
    assert_eq!(
        h.fake.hits(&format!("data:{QUAKE_A}")),
        0,
        "what was there before the program watched is never downloaded"
    );
}

#[tokio::test]
async fn the_feed_is_asked_for_conditionally_so_nothing_is_downloaded_again() {
    let mut h = Harness::new(None).await;
    h.fake.add("eqvol.xml", quake_at(QUAKE_A, origin() - minutes(5)));

    h.cycles(3).await;

    assert_eq!(
        (h.fake.hits("feed:eqvol.xml"), h.fake.hits("conditional:eqvol.xml")),
        (3, 2)
    );
}

#[tokio::test]
async fn a_telegram_that_fails_to_download_is_tried_again_on_the_next_poll() {
    let mut h = Harness::new(None).await;
    h.cycle().await;
    h.fake.put(QUAKE_B, &testdata("VXSE53_strong.xml"));
    h.fake.fail_first(QUAKE_B, 1);
    h.fake.add("eqvol.xml", quake_at(QUAKE_B, origin() - minutes(1)));

    h.cycles(2).await;

    assert_eq!(h.offered().len(), 1);
    assert_eq!(h.fake.hits(&format!("data:{QUAKE_B}")), 2);
}

#[tokio::test]
async fn an_alert_the_relay_could_not_send_is_offered_again_on_the_next_poll() {
    let mut h = Harness::new(None).await;
    h.cycle().await;
    h.fake.put(QUAKE_B, &testdata("VXSE53_strong.xml"));
    h.fake.add("eqvol.xml", quake_at(QUAKE_B, origin() - minutes(1)));
    h.sink.refuse_next(1);

    h.cycles(3).await;

    assert_eq!(h.offered().len(), 2, "refused once, then delivered, then never again");
}

#[tokio::test]
async fn a_feed_that_fails_at_first_still_gets_its_baseline_before_anything_is_relayed() {
    let mut h = Harness::new(None).await;
    h.fake.put(QUAKE_A, &testdata("VXSE53_kumamoto.xml"));
    h.fake.add("eqvol.xml", quake_at(QUAKE_A, origin() - minutes(5)));
    h.fake.fail_feeds(2);

    h.cycles(3).await;

    assert_eq!(
        h.offered(),
        Vec::<(String, bool)>::new(),
        "the first good read is only a baseline"
    );
}

#[tokio::test]
async fn an_entry_pointing_away_from_jma_is_never_downloaded() {
    let mut h = Harness::new(None).await;
    h.cycle().await;
    let elsewhere = Item {
        id: Some(format!("https://example.com/{QUAKE_B}")),
        ..quake_at(QUAKE_B, origin())
    };
    h.fake.add("eqvol.xml", elsewhere);

    h.cycle().await;

    assert_eq!(h.offered(), Vec::<(String, bool)>::new());
}

#[tokio::test]
async fn a_telegram_nobody_wants_is_not_downloaded() {
    let mut h = Harness::new(None).await;
    h.cycle().await;
    h.fake
        .add("eqvol.xml", quake_at("20261018113000_0_VXSE52_130000.xml", origin()));

    h.cycle().await;

    assert_eq!(h.fake.hits("data:20261018113000_0_VXSE52_130000.xml"), 0);
}

#[tokio::test]
async fn replay_relays_every_wanted_telegram_in_the_long_feed_oldest_first() {
    let mut h = Harness::new(None).await;
    h.fake.put(QUAKE_A, &testdata("VXSE53_kumamoto.xml"));
    h.fake.put(QUAKE_B, &testdata("VXSE53_strong.xml"));
    h.fake.add("eqvol_l.xml", quake_at(QUAKE_B, origin() - minutes(10)));
    h.fake.add("eqvol_l.xml", quake_at(QUAKE_A, origin() - minutes(90)));

    let Harness { fake, poller, .. } = &mut h;
    let replayed = tokio::select! {
        () = fake.serve() => None,
        result = poller.replay() => Some(result),
    };

    assert!(matches!(replayed, Some(Ok(()))), "{replayed:?}");
    let ids: Vec<String> = h.offered().into_iter().map(|(id, _)| id).collect();
    assert_eq!(
        ids,
        ["20261018100000_0_VXSE53_270000", "20261018113000_0_VXSE53_130000"]
    );
}

#[tokio::test]
async fn running_stops_when_told_even_in_the_middle_of_a_poll() {
    let h = Harness::new(None).await;
    let stop = root_token();
    let stopper = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        stop.cancel();
    };

    // Nobody answers, so the poll would wait for its timeout without the stop.
    let ran = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(h.poller.run(stop.clone()), stopper)
    })
    .await;

    assert!(ran.is_ok(), "the run ended soon after the stop");
}

#[tokio::test]
async fn a_restart_relays_what_was_published_while_the_program_was_off() {
    let mut h = Harness::new(Some(origin() - minutes(60))).await;
    h.fake.put(QUAKE_A, &testdata("VXSE53_kumamoto.xml"));
    h.fake.put(QUAKE_B, &testdata("VXSE53_strong.xml"));
    h.fake.add("eqvol.xml", quake_at(QUAKE_A, origin() - minutes(90)));
    h.fake.add("eqvol.xml", quake_at(QUAKE_B, origin() - minutes(30)));

    h.cycles(3).await;

    assert_eq!(
        h.offered(),
        [("20261018113000_0_VXSE53_130000".to_owned(), true)],
        "marked late"
    );
    assert_eq!(
        h.fake.hits(&format!("data:{QUAKE_A}")),
        0,
        "published before the program stopped"
    );
}

#[tokio::test]
async fn catching_up_reads_the_long_feed_for_what_the_short_one_no_longer_holds() {
    let mut h = Harness::new(Some(origin() - minutes(180))).await;
    h.fake.put(QUAKE_A, &testdata("VXSE53_kumamoto.xml"));
    h.fake.put(QUAKE_C, &testdata("VXSE53_strong.xml"));
    h.fake.add("eqvol_l.xml", quake_at(QUAKE_C, origin() - minutes(240)));
    h.fake.add("eqvol_l.xml", quake_at(QUAKE_A, origin() - minutes(120)));

    h.cycles(3).await;

    assert_eq!(h.offered(), [("20261018100000_0_VXSE53_270000".to_owned(), true)]);
}

#[tokio::test]
async fn catching_up_never_goes_back_further_than_twelve_hours() {
    let mut h = Harness::new(Some(origin() - minutes(30 * 60))).await;
    h.fake.put(QUAKE_A, &testdata("VXSE53_kumamoto.xml"));
    h.fake.put(QUAKE_C, &testdata("VXSE53_strong.xml"));
    h.fake
        .add("eqvol_l.xml", quake_at(QUAKE_C, origin() - minutes(20 * 60)));
    h.fake.add("eqvol_l.xml", quake_at(QUAKE_A, origin() - minutes(5 * 60)));

    h.cycles(3).await;

    assert_eq!(
        h.offered(),
        [("20261018100000_0_VXSE53_270000".to_owned(), true)],
        "older news is not worth a message"
    );
}

#[tokio::test]
async fn a_fresh_install_relays_nothing_from_the_past() {
    let mut h = Harness::new(None).await;
    h.fake.put(QUAKE_A, &testdata("VXSE53_kumamoto.xml"));
    h.fake.add("eqvol.xml", quake_at(QUAKE_A, origin() - minutes(1)));
    h.fake.add("eqvol_l.xml", quake_at(QUAKE_A, origin() - minutes(1)));

    h.cycles(3).await;

    assert_eq!(h.offered(), Vec::<(String, bool)>::new());
    assert_eq!(
        h.fake.hits("feed:eqvol_l.xml"),
        0,
        "with no history there is nothing to catch up on"
    );
}

#[tokio::test]
async fn a_gap_while_running_is_caught_up_once() {
    let mut h = Harness::new(None).await;
    h.fake.put(QUAKE_B, &testdata("VXSE53_strong.xml"));
    h.cycle().await;

    h.fake.add("eqvol_l.xml", quake_at(QUAKE_B, origin() + minutes(30)));
    h.clock.advance(minutes(120));
    h.cycles(4).await;

    assert_eq!(
        h.offered(),
        [("20261018113000_0_VXSE53_130000".to_owned(), true)],
        "from during the sleep, late"
    );
    assert_eq!(h.fake.hits("feed:eqvol_l.xml"), 1, "the long feed is big: once per gap");
}

#[tokio::test]
async fn catching_up_retries_a_failed_download_but_gives_up() {
    let mut h = Harness::new(Some(origin() - minutes(60))).await;
    h.fake.add("eqvol_l.xml", quake_at(QUAKE_B, origin() - minutes(30)));

    h.cycles(10).await;

    let reads = h.fake.hits("feed:eqvol_l.xml");
    assert!((2..=5).contains(&reads), "a few retries, then no more: {reads}");
    assert_eq!(h.offered(), Vec::<(String, bool)>::new());
}

#[tokio::test]
async fn an_alert_on_time_is_not_marked_late() {
    let mut h = Harness::new(None).await;
    h.fake.put(QUAKE_B, &testdata("VXSE53_strong.xml"));
    h.cycle().await;

    h.fake.add("eqvol.xml", quake_at(QUAKE_B, origin() - minutes(1)));
    h.cycle().await;

    assert_eq!(h.offered(), [("20261018113000_0_VXSE53_130000".to_owned(), false)]);
}

#[tokio::test]
async fn the_horizon_is_the_last_time_every_feed_was_read_in_full() {
    let mut h = Harness::new(None).await;
    let status = h.poller.status();
    h.cycle().await;
    let read = (
        status.horizon(),
        status.line(h.clock.now()),
        status.health(h.clock.now()),
    );

    h.fake.fail_feeds(1000);
    h.clock.advance(minutes(10));
    h.cycles(2).await;

    assert_eq!(read.0, Some(origin()));
    assert!(read.1.contains("OK"), "{}", read.1);
    assert_eq!(read.2, Health::Up);
    assert_eq!(status.horizon(), Some(origin()), "nothing newer was read");
    let line = status.line(h.clock.now());
    assert!(line.contains("NOT read since") && line.contains("21:00"), "{line}");
    assert_eq!(status.health(h.clock.now()), Health::Down);
}

#[tokio::test]
async fn before_anything_is_read_the_status_says_so_and_raises_no_alarm() {
    let h = Harness::new(None).await;
    let status = h.poller.status();

    assert!(
        status.line(origin()).contains("not read yet"),
        "{}",
        status.line(origin())
    );
    assert_eq!(status.health(origin()), Health::Starting);
}

#[tokio::test]
async fn feeds_that_were_never_reached_turn_the_light_red_after_a_while() {
    let mut h = Harness::new(None).await;
    h.fake.fail_feeds(1000);
    let status = h.poller.status();
    h.cycle().await;
    let early = status.health(h.clock.now());

    h.clock.advance(minutes(10));

    assert_eq!(
        (early, status.health(h.clock.now())),
        (Health::Starting, Health::Down),
        "such as hotel Wi-Fi"
    );
    let line = status.line(h.clock.now());
    assert!(line.contains("NOT read yet") && line.contains("21:00"), "{line}");
}

#[expect(clippy::disallowed_methods, reason = "a test is its own composition root")]
fn root_token() -> CancellationToken {
    CancellationToken::new()
}
