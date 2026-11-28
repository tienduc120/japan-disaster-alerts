use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec;

use jiff::Timestamp;

use super::{Alert, AlertError, AlertId, AlertKind, Area};
use crate::{Intensity, Prefecture};

fn issued() -> Timestamp {
    "2026-10-18T03:00:00Z".parse().unwrap()
}

fn tokyo() -> Prefecture {
    Prefecture::from_code(13).unwrap()
}

#[test]
fn an_alert_keeps_jma_text_exactly_as_received() {
    let text = String::from("  東京都で震度５弱\n");

    let alert = Alert::new(
        AlertId::new("eq-1").unwrap(),
        AlertKind::EarthquakeReport,
        issued(),
        vec![Area::with_intensity(tokyo(), Intensity::FiveLower)],
        text.clone(),
        false,
    )
    .unwrap();

    assert_eq!(alert.text(), text, "relayed unchanged, whitespace included");
    assert_eq!(
        (alert.id().as_str(), alert.kind(), alert.issued(), alert.is_late()),
        ("eq-1", AlertKind::EarthquakeReport, issued(), false)
    );
    assert_eq!(alert.areas(), [Area::with_intensity(tokyo(), Intensity::FiveLower)]);
}

#[test]
fn an_alert_without_text_is_refused() {
    let id = AlertId::new("eq-1").unwrap();

    for text in ["", " \n "] {
        let made = Alert::new(
            id.clone(),
            AlertKind::Tsunami,
            issued(),
            vec![],
            String::from(text),
            false,
        );

        assert_eq!(made, Err(AlertError::EmptyText), "{text:?} is no message to relay");
    }
}

#[test]
fn a_blank_id_is_refused_and_an_id_is_trimmed() {
    assert_eq!(AlertId::new(" "), Err(AlertError::EmptyId));
    assert_eq!(
        AlertId::new(" eq-1 ").map(|id| String::from(id.as_str())),
        Ok(String::from("eq-1"))
    );
}

#[test]
fn restore_rebuilds_a_stored_value_exactly_as_given() {
    let id = AlertId::new("tsunami-1").unwrap();
    let areas = vec![Area::new(tokyo())];

    let restored = Alert::restore(
        id.clone(),
        AlertKind::Tsunami,
        issued(),
        areas.clone(),
        String::from("津波警報"),
        true,
    );

    assert_eq!(
        restored,
        Alert::new(id, AlertKind::Tsunami, issued(), areas, String::from("津波警報"), true).unwrap()
    );
}

#[test]
fn an_area_carries_an_intensity_only_when_one_was_reported() {
    assert_eq!(Area::new(tokyo()).intensity(), None);
    assert_eq!(
        Area::with_intensity(tokyo(), Intensity::Four).intensity(),
        Some(Intensity::Four)
    );
    assert_eq!(Area::new(tokyo()).prefecture(), tokyo());
}

#[test]
fn every_kind_has_a_distinct_slug_and_label() {
    let slugs: BTreeSet<&str> = AlertKind::ALL.iter().map(|kind| kind.slug()).collect();
    let labels: BTreeSet<&str> = AlertKind::ALL.iter().map(|kind| kind.label()).collect();

    assert_eq!((slugs.len(), labels.len()), (5, 5));
    assert_eq!(AlertKind::EarlyWarning.slug(), "early_warning");
    assert_eq!(AlertKind::EarlyWarning.label(), "Earthquake early warning");
    assert_eq!(AlertKind::Tsunami.label(), "Tsunami warning");
}
