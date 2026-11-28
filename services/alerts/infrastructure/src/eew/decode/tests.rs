use alerts_domain::Prefecture;
use jiff::Timestamp;

use super::{Decoded, EewError, Frame, decode};

fn testdata(name: &str) -> String {
    std::fs::read_to_string(format!("{}/testdata/eew/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn prefecture(code: u8) -> Prefecture {
    Prefecture::from_code(code).unwrap()
}

fn frame(decoded: Decoded) -> Frame {
    match decoded {
        Decoded::Frame(frame) => frame,
        other @ (Decoded::FrameDespite(..) | Decoded::Ignored | Decoded::Refused(_)) => {
            panic!("want a clean frame, got {other:?}")
        }
    }
}

fn one_region(name: &str) -> String {
    format!(
        r#"{{"code":556,"cancelled":false,"issue":{{"eventId":"E1","serial":"1","time":"2026/10/18 14:00:24"}},
        "earthquake":{{"originTime":"2026/10/18 14:00:03","hypocenter":{{"name":"x","magnitude":5.0,"depth":10}}}},
        "areas":[{{"pref":"{name}","name":"a","scaleFrom":45,"scaleTo":45,"kindCode":"10"}}]}}"#
    )
}

fn with_range(from: i64, to: i64) -> String {
    format!(
        r#"{{"code":556,"cancelled":false,"issue":{{"eventId":"E1","serial":"1","time":"2026/10/18 14:00:24"}},
        "earthquake":{{"originTime":"2026/10/18 14:00:03","hypocenter":{{"name":"x","magnitude":-1,"depth":-1}}}},
        "areas":[{{"pref":"東京","name":"a","scaleFrom":{from},"scaleTo":{to},"kindCode":"10"}}]}}"#
    )
}

#[test]
fn a_warning_becomes_a_frame_with_prefectures_and_jmas_fields() {
    let warning = frame(decode(testdata("warning_chiba.json").as_bytes()));

    assert_eq!(
        warning.text(),
        "【緊急地震速報（警報）】\n\
         震央地名：千葉県東方沖\n\
         マグニチュード：6.4\n\
         深さ：40km\n\
         地震発生時刻：2026/10/18 14:00:03\n\
         予測震度：\n\
         千葉：震度5強～6弱\n\
         東京：震度4～5強\n\
         神奈川：震度4\n\
         伊豆諸島：震度5弱程度以上"
    );
    assert_eq!(
        warning.prefectures(),
        [prefecture(12), prefecture(13), prefecture(14)],
        "the Izu Islands belong to Tokyo and do not repeat it"
    );
    assert_eq!(
        (warning.event_id(), warning.is_cancellation()),
        ("20261018140005", false)
    );
    assert_eq!(
        warning.issued(),
        Some("2026-10-18T14:00:24+09:00".parse::<Timestamp>().unwrap()),
        "the service writes Japan time without a zone"
    );
}

#[test]
fn a_cancellation_names_the_event_and_warns_no_region() {
    let cancel = frame(decode(testdata("cancel.json").as_bytes()));

    assert!(cancel.is_cancellation());
    assert_eq!(
        (cancel.event_id(), cancel.prefectures(), cancel.text()),
        ("20261018140005", [].as_slice(), "")
    );
}

#[test]
fn every_prefecture_name_in_the_service_maps_to_its_number() {
    for prefecture in Prefecture::all() {
        // The service names a region by the prefecture without 都, 府 or 県; Hokkaido it splits in four.
        let short = if prefecture.code() == 1 {
            "北海道道央"
        } else {
            prefecture.japanese().trim_end_matches(['都', '府', '県'])
        };

        let warning = frame(decode(one_region(short).as_bytes()));

        assert_eq!(warning.prefectures(), [prefecture], "{short}");
    }
}

#[test]
fn island_regions_map_to_their_prefecture() {
    let cases = [
        ("北海道道北", 1),
        ("北海道道東", 1),
        ("北海道道南", 1),
        ("伊豆諸島", 13),
        ("小笠原諸島", 13),
        ("種子島・屋久島", 46),
        ("奄美群島", 46),
        ("沖縄本島", 47),
        ("大東島", 47),
        ("宮古島", 47),
        ("八重山", 47),
    ];
    for (name, code) in cases {
        assert_eq!(
            frame(decode(one_region(name).as_bytes())).prefectures(),
            [prefecture(code)],
            "{name}"
        );
    }
}

#[test]
fn a_region_we_do_not_know_warns_everyone_and_says_so() {
    match decode(one_region("未知の地域").as_bytes()) {
        Decoded::FrameDespite(warning, error) => {
            assert_eq!(warning.prefectures().len(), 47);
            assert!(matches!(error, EewError::UnknownRegion { .. }));
            assert!(
                error.to_string().contains("未知の地域"),
                "the error names the region so it can be added: {error}"
            );
        }
        other @ (Decoded::Frame(_) | Decoded::Ignored | Decoded::Refused(_)) => {
            panic!("want a warning for everyone with an error, got {other:?}")
        }
    }
}

#[test]
fn test_messages_and_other_codes_are_not_warnings() {
    let as_test =
        testdata("warning_chiba.json").replacen(r#""cancelled": false,"#, r#""cancelled": false, "test": true,"#, 1);
    let cases = [
        as_test.as_str(),
        r#"{"code":551,"id":"x"}"#,
        r#"{"code":555,"areas":[{"id":10,"peer":3}]}"#,
        r#"{"code":554,"type":"Full"}"#,
    ];

    for message in cases {
        assert!(matches!(decode(message.as_bytes()), Decoded::Ignored), "{message}");
    }
}

#[test]
fn a_message_that_is_not_json_is_refused() {
    assert!(matches!(decode(b"not json"), Decoded::Refused(EewError::Json(_))));
}

#[test]
fn a_warning_without_an_event_id_is_refused() {
    let message = r#"{"code":556,"cancelled":false,"issue":{"eventId":"","time":"2026/10/18 14:00:24"},"areas":[]}"#;

    assert!(matches!(
        decode(message.as_bytes()),
        Decoded::Refused(EewError::NoEventId)
    ));
}

#[test]
fn forecast_ranges_read_the_way_jma_writes_them() {
    let cases = [
        (45, 45, "震度5弱"),
        (40, 50, "震度4～5強"),
        (45, 99, "震度5弱程度以上"),
        (-1, 50, "震度5強以下"),
        (-1, -1, "震度不明"),
        (0, 30, "震度0～3"),
    ];
    for (from, to, want) in cases {
        let warning = frame(decode(with_range(from, to).as_bytes()));

        assert!(
            warning.text().contains(&format!("東京：{want}")),
            "{from}..{to}: {}",
            warning.text()
        );
    }
}

#[test]
fn an_unknown_magnitude_and_depth_are_left_out() {
    let warning = frame(decode(with_range(45, 45).as_bytes()));

    assert!(
        !warning.text().contains("マグニチュード") && !warning.text().contains("深さ"),
        "{}",
        warning.text()
    );
}
