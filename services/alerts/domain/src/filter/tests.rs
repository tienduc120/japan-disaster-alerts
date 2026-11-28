use alloc::collections::BTreeSet;
use alloc::string::String;

use jiff::{SignedDuration, Timestamp};

use super::{Decision, Filter, REMEMBER_FOR};
use crate::{Alert, AlertId, AlertKind, Area, Intensity, Location, Prefecture};

const HOKKAIDO: u8 = 1;
const TOKYO: u8 = 13;
const KANAGAWA: u8 = 14;
const OSAKA: u8 = 27;
const OKINAWA: u8 = 47;

fn now() -> Timestamp {
    "2026-10-18T12:00:00Z".parse().unwrap()
}

fn prefecture(code: u8) -> Prefecture {
    Prefecture::from_code(code).unwrap()
}

fn in_tokyo() -> Filter {
    Filter::new(Location::of([prefecture(TOKYO)]).unwrap(), Intensity::FiveLower)
}

fn everywhere() -> Filter {
    Filter::new(Location::everywhere(), Intensity::FiveLower)
}

fn id(raw: &str) -> AlertId {
    AlertId::new(raw).unwrap()
}

/// Any alert that is not an earthquake report, covering the given prefectures.
fn warning(raw_id: &str, kind: AlertKind, codes: &[u8]) -> Alert {
    let areas = codes.iter().map(|code| Area::new(prefecture(*code))).collect();
    Alert::new(id(raw_id), kind, now(), areas, String::from("text"), false).unwrap()
}

fn report(raw_id: &str, shaking: &[(u8, Intensity)]) -> Alert {
    let areas = shaking
        .iter()
        .map(|(code, level)| Area::with_intensity(prefecture(*code), *level))
        .collect();
    Alert::new(
        id(raw_id),
        AlertKind::EarthquakeReport,
        now(),
        areas,
        String::from("text"),
        false,
    )
    .unwrap()
}

#[test]
fn every_kind_of_warning_for_the_watched_prefecture_is_sent() {
    for kind in [
        AlertKind::EarlyWarning,
        AlertKind::Tsunami,
        AlertKind::SpecialWarning,
        AlertKind::Volcano,
    ] {
        let mut filter = in_tokyo();

        assert_eq!(
            filter.decide(&warning("a", kind, &[TOKYO]), now()),
            Decision::Send,
            "{kind:?}"
        );
    }
}

#[test]
fn an_alert_for_other_prefectures_only_is_dropped() {
    let decision = in_tokyo().decide(&warning("a", AlertKind::Tsunami, &[OSAKA, OKINAWA]), now());

    assert_eq!(decision, Decision::OutsideLocation);
}

#[test]
fn one_matching_area_among_several_is_enough() {
    let decision = in_tokyo().decide(&warning("a", AlertKind::Tsunami, &[OSAKA, TOKYO, KANAGAWA]), now());

    assert_eq!(decision, Decision::Send);
}

#[test]
fn an_alert_with_no_areas_is_dropped_for_chosen_prefectures() {
    assert_eq!(
        in_tokyo().decide(&warning("a", AlertKind::Volcano, &[]), now()),
        Decision::OutsideLocation
    );
}

#[test]
fn a_report_below_the_threshold_here_is_dropped_even_if_strong_elsewhere() {
    let alert = report("a", &[(TOKYO, Intensity::Four), (OSAKA, Intensity::SixUpper)]);

    assert_eq!(in_tokyo().decide(&alert, now()), Decision::BelowThreshold);
}

#[test]
fn a_report_at_or_above_the_threshold_here_is_sent() {
    for level in [Intensity::FiveLower, Intensity::Seven] {
        let decision = in_tokyo().decide(&report("a", &[(TOKYO, level)]), now());

        assert_eq!(decision, Decision::Send, "{level} meets a 5- threshold");
    }
}

#[test]
fn a_report_for_another_prefecture_is_a_mismatch_of_place_not_strength() {
    let decision = in_tokyo().decide(&report("a", &[(OSAKA, Intensity::Seven)]), now());

    assert_eq!(decision, Decision::OutsideLocation);
}

#[test]
fn all_japan_sends_a_warning_for_any_prefecture_even_without_areas() {
    let mut filter = everywhere();

    let with_area = filter.decide(&warning("a", AlertKind::Tsunami, &[OKINAWA]), now());
    let without = filter.decide(&warning("b", AlertKind::Volcano, &[]), now());

    assert_eq!((with_area, without), (Decision::Send, Decision::Send));
}

#[test]
fn all_japan_judges_a_report_by_the_strongest_shaking_anywhere() {
    let mut filter = everywhere();

    let weak = filter.decide(
        &report("weak", &[(OKINAWA, Intensity::Three), (HOKKAIDO, Intensity::Four)]),
        now(),
    );
    let strong = filter.decide(
        &report(
            "strong",
            &[(OKINAWA, Intensity::Three), (HOKKAIDO, Intensity::FiveUpper)],
        ),
        now(),
    );
    let empty = filter.decide(&report("empty", &[]), now());

    assert_eq!(
        (weak, strong, empty),
        (Decision::BelowThreshold, Decision::Send, Decision::BelowThreshold)
    );
}

#[test]
fn the_same_alert_is_sent_once() {
    let mut filter = in_tokyo();
    let alert = warning("same", AlertKind::Tsunami, &[TOKYO]);

    let first = filter.decide(&alert, now());
    let second = filter.decide(&alert, now());

    assert_eq!((first, second), (Decision::Send, Decision::AlreadySent));
}

#[test]
fn a_repeat_is_sent_again_once_the_memory_expires() {
    let mut filter = in_tokyo();
    let alert = warning("same", AlertKind::Tsunami, &[TOKYO]);
    filter.decide(&alert, now());

    let still_remembered = filter.decide(&alert, now() + REMEMBER_FOR - SignedDuration::from_mins(1));
    let forgotten = filter.decide(&alert, now() + REMEMBER_FOR + SignedDuration::from_mins(1));

    assert_eq!((still_remembered, forgotten), (Decision::AlreadySent, Decision::Send));
}

#[test]
fn a_dropped_alert_is_not_remembered_so_an_update_can_still_arrive() {
    let mut filter = in_tokyo();

    let first = filter.decide(&warning("event", AlertKind::EarlyWarning, &[HOKKAIDO]), now());
    let update = filter.decide(&warning("event", AlertKind::EarlyWarning, &[HOKKAIDO, TOKYO]), now());

    assert_eq!(
        (first, update),
        (Decision::OutsideLocation, Decision::Send),
        "the warning grew to cover us"
    );
}

#[test]
fn forget_lets_an_alert_that_failed_to_send_be_tried_again() {
    let mut filter = in_tokyo();
    let alert = warning("same", AlertKind::Tsunami, &[TOKYO]);
    let first = filter.decide(&alert, now());

    filter.forget(&id("same"));
    filter.forget(&id("never-seen"));
    let second = filter.decide(&alert, now());

    assert_eq!(
        (first, second),
        (Decision::Send, Decision::Send),
        "a lost alert is not remembered as sent"
    );
    assert_eq!(filter.remembered(), 1);
}

#[test]
fn remember_makes_an_alert_an_earlier_run_sent_count_as_sent() {
    let mut filter = in_tokyo();

    filter.remember(id("sent-before"), now() - SignedDuration::from_hours(1), now());
    filter.remember(
        id("too-old"),
        now() - REMEMBER_FOR - SignedDuration::from_mins(1),
        now(),
    );

    let restarted = filter.decide(&warning("sent-before", AlertKind::Tsunami, &[TOKYO]), now());
    let past_memory = filter.decide(&warning("too-old", AlertKind::Tsunami, &[TOKYO]), now());

    assert_eq!((restarted, past_memory), (Decision::AlreadySent, Decision::Send));
}

#[test]
fn the_memory_does_not_grow_without_limit() {
    let mut filter = in_tokyo();
    for i in 0..100 {
        filter.decide(&warning(&alloc::format!("{i}"), AlertKind::Tsunami, &[TOKYO]), now());
    }
    assert_eq!(filter.remembered(), 100);

    filter.decide(
        &warning("fresh", AlertKind::Tsunami, &[TOKYO]),
        now() + REMEMBER_FOR + SignedDuration::from_mins(1),
    );

    assert_eq!(filter.remembered(), 1, "expired alerts are dropped from memory");
}

#[test]
fn every_decision_has_a_distinct_reason_for_the_log() {
    let all = [
        Decision::Send,
        Decision::OutsideLocation,
        Decision::BelowThreshold,
        Decision::AlreadySent,
    ];

    let reasons: BTreeSet<&str> = all.iter().map(|d| d.reason()).collect();

    assert_eq!(reasons.len(), all.len());
    assert!(reasons.iter().all(|reason| !reason.is_empty()));
    assert_eq!(Decision::AlreadySent.reason(), "already sent");
}
