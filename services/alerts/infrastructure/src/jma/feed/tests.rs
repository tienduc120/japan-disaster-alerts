use jiff::Timestamp;

use super::{Entry, FeedError, parse_feed};

pub(crate) const DATA: &str = "https://www.data.jma.go.jp/developer/xml/data/";

#[test]
fn every_entry_of_a_feed_is_read() {
    let entries = parse_feed(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testdata/jma/feed_sample.xml"
    )))
    .unwrap();

    assert_eq!(entries.len(), 3);
    let last = &entries[2];
    assert_eq!(last.id(), format!("{DATA}20261018074002_0_VXSE53_270000.xml"));
    assert_eq!(last.title(), "震源・震度に関する情報");
    assert_eq!(
        last.content(),
        "【震源・震度情報】１８日１６時３７分ころ、地震がありました。"
    );
    assert_eq!(
        last.updated(),
        Some("2026-10-18T07:40:02Z".parse::<Timestamp>().unwrap())
    );
    assert!(
        entries[1].content().contains('\n'),
        "the line breaks of the original are kept"
    );
}

#[test]
fn what_is_not_a_feed_is_refused() {
    assert!(matches!(parse_feed(b"this is not xml"), Err(FeedError::NotAFeed)));
    assert!(matches!(parse_feed(b"<feed><entry>"), Err(FeedError::Xml(_))));
}

#[test]
fn an_entry_names_its_telegram() {
    let entry = Entry::new(&format!("{DATA}20261018074002_0_VXSE53_270000.xml"), "", "", None);

    assert_eq!(
        (entry.name(), entry.type_code(), entry.area_code()),
        (Some("20261018074002_0_VXSE53_270000"), Some("VXSE53"), Some("270000"))
    );
}

#[test]
fn an_entry_with_an_odd_id_has_no_type() {
    for id in [
        "",
        "not a url",
        &format!("{DATA}weird.xml"),
        &format!("{DATA}a_b_c.xml"),
        &format!("{DATA}a_b_c_d_e.xml"),
    ] {
        assert_eq!(Entry::new(id, "", "", None).type_code(), None, "{id:?}");
    }
}
