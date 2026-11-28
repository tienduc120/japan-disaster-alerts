use alerts_domain::{Alert, AlertKind, Area, Intensity, Prefecture};
use jiff::Timestamp;

use super::{Decoded, TelegramError, decode, wanted};
use crate::jma::Entry;

const DATA: &str = "https://www.data.jma.go.jp/developer/xml/data/";

const KUMAMOTO: &str = "20261018074002_0_VXSE53_270000.xml";
const STRONG: &str = "20261018050230_0_VXSE53_130000.xml";
const FLASH: &str = "20261018050110_0_VXSE51_130000.xml";
const TSUNAMI: &str = "20261018054959_0_VTSE41_100000.xml";
const ONTAKE: &str = "20261018030012_0_VFVO56_200000.xml";
const HAKONE: &str = "20261018042636_0_VFVO50_140000.xml";
const WARNING: &str = "20261018203000_0_VPWW53_290000.xml";

const SPECIAL_SUMMARY: &str =
    "【奈良県気象特別警報・警報・注意報】【特別警報（大雨）】奈良県では、４日昼過ぎまで土砂災害に警戒して下さい。";

fn testdata(name: &str) -> String {
    let path = format!("{}/testdata/jma/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn updated() -> Timestamp {
    "2026-10-18T07:40:00Z".parse().unwrap()
}

fn received() -> Timestamp {
    "2026-10-18T08:00:00Z".parse().unwrap()
}

fn entry(file: &str, content: &str) -> Entry {
    Entry::new(&format!("{DATA}{file}"), "", content, Some(updated()))
}

fn prefecture(code: u8) -> Prefecture {
    Prefecture::from_code(code).unwrap()
}

fn shaking(code: u8, level: Intensity) -> Area {
    Area::with_intensity(prefecture(code), level)
}

fn every_prefecture() -> Vec<Area> {
    Prefecture::all().map(Area::new).collect()
}

fn relayed(decoded: Decoded) -> Alert {
    match decoded {
        Decoded::Relay(alert) => alert,
        other @ (Decoded::Skip | Decoded::RelayDespite(..) | Decoded::Refused(_)) => {
            panic!("want a relayable alert, got {other:?}")
        }
    }
}

#[test]
fn a_quake_report_carries_each_prefectures_intensity_and_jmas_fields() {
    let content = "【震源・震度情報】１８日１６時３７分ころ、地震がありました。";

    let alert = relayed(decode(
        &entry(KUMAMOTO, content),
        testdata("VXSE53_kumamoto.xml").as_bytes(),
        received(),
    ));

    assert_eq!(
        alert.text(),
        "【震源・震度情報】１８日１６時３７分ころ、地震がありました。\n\
         震央地名：熊本県天草・芦北地方\n\
         北緯３２．６度　東経１３０．６度　深さ　１０ｋｍ\n\
         Ｍ３．０\n\
         最大震度：1\n\
         長崎県：震度1\n\
         熊本県：震度1\n\
         この地震による津波の心配はありません。"
    );
    assert_eq!(
        (alert.id().as_str(), alert.kind()),
        ("20261018074002_0_VXSE53_270000", AlertKind::EarthquakeReport)
    );
    assert_eq!(
        alert.areas(),
        [shaking(42, Intensity::One), shaking(43, Intensity::One)]
    );
    assert_eq!(alert.issued(), updated(), "the telegram's own report time");
}

#[test]
fn a_strong_report_keeps_the_order_and_tolerates_stray_whitespace() {
    let alert = relayed(decode(
        &entry(STRONG, ""),
        testdata("VXSE53_strong.xml").as_bytes(),
        received(),
    ));

    assert_eq!(
        alert.areas(),
        [
            shaking(13, Intensity::FiveLower),
            shaking(14, Intensity::Four),
            shaking(12, Intensity::Three)
        ],
        "the telegram says \"4 \" with a space for Kanagawa"
    );
    assert_eq!(
        alert.text(),
        "【震源・震度情報】１８日１３時５９分ころ、地震がありました。\n\
         震央地名：東京湾\n\
         北緯３５．５度　東経１３９．８度　深さ　４０ｋｍ\n\
         Ｍ５．８\n\
         最大震度：5弱\n\
         東京都：震度5弱\n\
         神奈川県：震度4\n\
         千葉県：震度3\n\
         この地震による津波の心配はありません。"
    );
}

#[test]
fn a_flash_report_has_intensities_but_no_epicentre() {
    let alert = relayed(decode(
        &entry(FLASH, ""),
        testdata("VXSE51_flash.xml").as_bytes(),
        received(),
    ));

    assert_eq!(
        alert.text(),
        "【震度速報】＜震度速報＞　１８日１３時５９分ころ、強い揺れを感じた地域があります。\n\
         最大震度：5強\n\
         静岡県：震度5強\n\
         東京都：震度4"
    );
    assert_eq!(
        alert.areas(),
        [shaking(22, Intensity::FiveUpper), shaking(13, Intensity::Four)]
    );
}

#[test]
fn a_major_tsunami_warning_goes_to_every_prefecture() {
    let alert = relayed(decode(
        &entry(TSUNAMI, ""),
        testdata("VTSE41_major.xml").as_bytes(),
        received(),
    ));

    assert_eq!(alert.kind(), AlertKind::Tsunami);
    assert_eq!(
        alert.areas(),
        every_prefecture(),
        "the forecast zones are not prefectures"
    );
    assert_eq!(
        alert.text(),
        "【大津波警報・津波警報・津波注意報・津波予報】東日本大震災クラスの津波が来襲します。\n\
         大津波警報・津波警報を発表しました。\n\
         ただちに避難してください。\n\
         大津波警報：東北地方太平洋沿岸\n\
         津波警報：北海道太平洋沿岸中部、茨城県"
    );
}

#[test]
fn a_tsunami_advisory_alone_is_not_relayed() {
    let decoded = decode(
        &entry("20261018031000_0_VTSE41_100000.xml", ""),
        testdata("VTSE41_advisory.xml").as_bytes(),
        received(),
    );

    assert!(
        matches!(decoded, Decoded::Skip),
        "a resident's phone does not alert for an advisory: {decoded:?}"
    );
}

#[test]
fn a_volcano_flash_goes_to_the_prefectures_of_the_affected_towns() {
    let alert = relayed(decode(
        &entry(ONTAKE, ""),
        testdata("VFVO56_ontake.xml").as_bytes(),
        received(),
    ));

    assert_eq!(alert.kind(), AlertKind::Volcano);
    assert_eq!(
        alert.areas(),
        [Area::new(prefecture(20)), Area::new(prefecture(21))],
        "Nagano and Gifu once each"
    );
    assert_eq!(
        alert.text(),
        "【火山名　御嶽山　噴火速報】＜御嶽山で噴火が発生＞\n御嶽山で、平成２６年９月２７日１１時５３分頃、噴火が発生しました。"
    );
}

#[test]
fn an_eruption_warning_for_residential_areas_is_relayed_but_a_crater_one_is_not() {
    let alert = relayed(decode(
        &entry(HAKONE, ""),
        testdata("VFVO50_hakone.xml").as_bytes(),
        received(),
    ));
    let crater = decode(
        &entry("20200522040000_0_VFVO50_100000.xml", ""),
        testdata("VFVO50_crater.xml").as_bytes(),
        received(),
    );

    assert_eq!(alert.areas(), [Area::new(prefecture(14))], "Kanagawa only");
    for want in [
        "【火山名  箱根山  噴火警報（居住地域）】",
        "噴火警戒レベル５、避難",
        "噴火が発生しました",
    ] {
        assert!(alert.text().contains(want), "{want:?} in {}", alert.text());
    }
    assert!(
        matches!(crater, Decoded::Skip),
        "only residential-area warnings reach phones: {crater:?}"
    );
}

#[test]
fn a_special_warning_is_relayed_for_its_prefecture_with_jmas_own_summary() {
    let alert = relayed(decode(
        &entry(WARNING, SPECIAL_SUMMARY),
        testdata("VPWW53_special.xml").as_bytes(),
        received(),
    ));

    assert_eq!(alert.kind(), AlertKind::SpecialWarning);
    assert_eq!(
        alert.areas(),
        [Area::new(prefecture(29))],
        "Nara, read from the file name"
    );
    assert_eq!(alert.text(), SPECIAL_SUMMARY, "JMA's own summary, unchanged");
}

#[test]
fn a_special_warning_with_an_unreadable_area_code_goes_to_every_prefecture() {
    let entry = entry("20261018203000_0_VPWW53_000000.xml", SPECIAL_SUMMARY);

    let alert = relayed(decode(&entry, testdata("VPWW53_special.xml").as_bytes(), received()));

    assert_eq!(alert.areas(), every_prefecture(), "when unsure, warn");
}

#[test]
fn a_drill_or_test_telegram_is_never_relayed() {
    let cases = [
        ("VXSE53_kumamoto.xml", KUMAMOTO, ""),
        ("VXSE51_flash.xml", FLASH, ""),
        ("VTSE41_major.xml", TSUNAMI, ""),
        ("VFVO56_ontake.xml", ONTAKE, ""),
        ("VFVO50_hakone.xml", HAKONE, ""),
        ("VPWW53_special.xml", WARNING, SPECIAL_SUMMARY),
    ];
    for (file, name, content) in cases {
        for status in ["訓練", "試験"] {
            let data = testdata(file).replacen("<Status>通常</Status>", &format!("<Status>{status}</Status>"), 1);

            let decoded = decode(&entry(name, content), data.as_bytes(), received());

            assert!(
                matches!(decoded, Decoded::Skip),
                "{file} as {status}: a drill must never look real: {decoded:?}"
            );
        }
    }
}

#[test]
fn an_unreadable_telegram_fails_open_for_every_kind_except_earthquakes() {
    let garbage = b"<Report><Control>";

    for name in [TSUNAMI, ONTAKE, HAKONE] {
        match decode(&entry(name, "JMAの要約"), garbage, received()) {
            Decoded::RelayDespite(alert, _) => {
                assert_eq!(
                    (alert.text(), alert.areas()),
                    ("JMAの要約", every_prefecture().as_slice()),
                    "{name}"
                );
            }
            other @ (Decoded::Relay(_) | Decoded::Skip | Decoded::Refused(_)) => {
                panic!("{name}: want relayed with an error to log, got {other:?}")
            }
        }
    }
    match decode(&entry(WARNING, SPECIAL_SUMMARY), garbage, received()) {
        Decoded::RelayDespite(alert, _) => {
            assert_eq!(
                (alert.text(), alert.areas()),
                (SPECIAL_SUMMARY, [Area::new(prefecture(29))].as_slice())
            );
        }
        other @ (Decoded::Relay(_) | Decoded::Skip | Decoded::Refused(_)) => {
            panic!("special warning: want the summary for Nara, got {other:?}")
        }
    }
    let earthquake = decode(&entry(KUMAMOTO, ""), garbage, received());
    assert!(
        matches!(earthquake, Decoded::Refused(TelegramError::Unreadable { .. })),
        "never guessed: {earthquake:?}"
    );
}

#[test]
fn an_unreadable_intensity_is_an_error_not_a_guess() {
    let data = testdata("VXSE53_kumamoto.xml").replace("<MaxInt>1</MaxInt>", "<MaxInt>x</MaxInt>");

    let decoded = decode(&entry(KUMAMOTO, ""), data.as_bytes(), received());

    assert!(
        matches!(decoded, Decoded::Refused(TelegramError::BadIntensity { .. })),
        "{decoded:?}"
    );
}

#[test]
fn a_telegram_type_we_do_not_relay_is_an_error() {
    let decoded = decode(
        &entry("20261018110033_0_VFVO53_010000.xml", ""),
        b"<Report/>",
        received(),
    );

    assert!(
        matches!(decoded, Decoded::Refused(TelegramError::NotRelayed { .. })),
        "{decoded:?}"
    );
}

#[test]
fn wanted_picks_the_telegrams_worth_downloading() {
    let cases = [
        ("20261018074002_0_VXSE53_270000.xml", "", true),
        ("20261018050110_0_VXSE51_130000.xml", "", true),
        ("20261018054959_0_VTSE41_100000.xml", "", true),
        ("20261018030012_0_VFVO56_200000.xml", "", true),
        ("20261018042636_0_VFVO50_140000.xml", "", true),
        ("20261018203000_0_VPWW53_290000.xml", SPECIAL_SUMMARY, true),
        (
            "20261018203000_0_VPWW53_290000.xml",
            "【奈良県気象警報・注意報】注意報を解除します。",
            false,
        ),
        ("20261018110033_0_VFVO53_010000.xml", "", false),
        ("20261018081200_0_VFVO52_400000.xml", "", false),
        ("20261018074002_0_VXSE52_270000.xml", "", false),
        ("not-a-telegram.xml", "", false),
    ];
    for (name, content, want) in cases {
        assert_eq!(wanted(&entry(name, content)), want, "{name} {content:?}");
    }
}

#[test]
fn without_any_time_the_receipt_time_is_the_issue_time() {
    let undated = Entry::new(&format!("{DATA}{WARNING}"), "", SPECIAL_SUMMARY, None);

    let alert = relayed(decode(
        &undated,
        b"<Report><Control><Status>\xe9\x80\x9a\xe5\xb8\xb8</Status></Control></Report>",
        received(),
    ));

    assert_eq!(alert.issued(), received());
}

#[test]
fn a_telegram_received_more_than_ten_minutes_after_it_was_published_is_late() {
    let data = testdata("VXSE53_strong.xml");
    let on_time = "2026-10-18T07:45:00Z".parse().unwrap();

    let late = relayed(decode(&entry(STRONG, ""), data.as_bytes(), received()));
    let fresh = relayed(decode(&entry(STRONG, ""), data.as_bytes(), on_time));

    assert_eq!(
        (late.is_late(), fresh.is_late()),
        (true, false),
        "published 07:40, received 08:00 and 07:45"
    );
}
