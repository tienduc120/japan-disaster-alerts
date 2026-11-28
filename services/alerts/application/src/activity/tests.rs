use alerts_domain::{Alert, AlertId, AlertKind};
use jiff::Timestamp;

use super::{Activity, ActivityLog, MAX_ACTIVITY, Outcome};

fn issued() -> Timestamp {
    "2026-10-18T03:00:00Z".parse().unwrap()
}

fn alert(id: &str, text: &str) -> Alert {
    Alert::new(
        AlertId::new(id).unwrap(),
        AlertKind::Tsunami,
        issued(),
        vec![],
        text.to_owned(),
        false,
    )
    .unwrap()
}

fn elsewhere() -> Outcome {
    Outcome::NotSent {
        reason: "outside the chosen places",
        elsewhere: true,
    }
}

#[test]
fn an_activity_shows_the_label_the_first_line_and_the_whole_text() {
    let activity = Activity::of(&alert("t-1", "  津波警報を発表\n東京湾内湾"), Outcome::Sent);

    assert_eq!(
        activity,
        Activity {
            when: issued(),
            label: "Tsunami warning".to_owned(),
            title: "津波警報を発表".to_owned(),
            text: "  津波警報を発表\n東京湾内湾".to_owned(),
            outcome: Outcome::Sent,
        }
    );
}

#[test]
fn a_long_first_line_is_cut_for_the_list() {
    let long = "震".repeat(150);

    let activity = Activity::of(&alert("t-1", &long), Outcome::Sent);

    assert_eq!(
        activity.title,
        format!("{}…", "震".repeat(100)),
        "cut at 100 characters, not bytes"
    );
}

#[test]
fn the_newest_comes_first() {
    let log = ActivityLog::default();

    log.add(Activity::of(&alert("old", "a"), Outcome::Sent));
    log.add(Activity::of(&alert("new", "b"), Outcome::Sent));

    assert_eq!(
        log.list().iter().map(|a| a.text.as_str()).collect::<Vec<_>>(),
        ["b", "a"]
    );
}

#[test]
fn the_list_keeps_thirty_and_alerts_for_elsewhere_make_room_first() {
    let log = ActivityLog::default();
    log.add(Activity::of(&alert("mine", "mine"), Outcome::Sent));
    for i in 0..MAX_ACTIVITY {
        log.add(Activity::of(
            &alert(&format!("other-{i}"), &format!("other-{i}")),
            elsewhere(),
        ));
    }

    let list = log.list();

    assert_eq!(list.len(), MAX_ACTIVITY);
    assert!(
        list.iter().any(|a| a.text == "mine"),
        "the person's own alert outlasts alerts about someone else"
    );
    assert!(
        !list.iter().any(|a| a.text == "other-0"),
        "the oldest alert for elsewhere made room"
    );
}

#[test]
fn when_nothing_is_for_elsewhere_the_oldest_goes_but_the_newest_always_stays() {
    let log = ActivityLog::default();
    for i in 0..=MAX_ACTIVITY {
        log.add(Activity::of(
            &alert(&format!("a-{i}"), &format!("a-{i}")),
            Outcome::Sent,
        ));
    }
    log.add(Activity::of(&alert("newest", "newest"), elsewhere()));

    let list = log.list();

    assert_eq!(list.len(), MAX_ACTIVITY);
    assert_eq!(
        list.first().map(|a| a.text.as_str()),
        Some("newest"),
        "even an alert for elsewhere, when newest"
    );
    assert!(
        !list.iter().any(|a| a.text == "a-0" || a.text == "a-1"),
        "the oldest made room"
    );
}
