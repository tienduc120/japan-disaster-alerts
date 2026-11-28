use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{Prefecture, PrefectureError, Region};

fn tokyo() -> Prefecture {
    Prefecture::from_code(13).unwrap()
}

#[test]
fn there_are_forty_seven_prefectures_with_unique_codes_and_names() {
    let all: Vec<Prefecture> = Prefecture::all().collect();

    let codes: Vec<u8> = all.iter().map(|p| p.code()).collect();
    let english: BTreeSet<&str> = all.iter().map(|p| p.english()).collect();
    let japanese: BTreeSet<&str> = all.iter().map(|p| p.japanese()).collect();

    assert_eq!(codes, (1..=47).collect::<Vec<u8>>(), "JIS codes 1 to 47, in order");
    assert_eq!((english.len(), japanese.len()), (47, 47), "every name is different");
    assert!(
        english.iter().all(|name| !name.is_empty()),
        "every prefecture has an English name"
    );
}

#[test]
fn a_code_outside_one_to_forty_seven_is_refused() {
    for code in [0, 48, 255] {
        assert_eq!(Prefecture::from_code(code), Err(PrefectureError::NoSuchCode { code }));
    }
    assert_eq!(Prefecture::from_code(47).map(Prefecture::english), Ok("Okinawa"));
}

#[test]
fn lookup_finds_a_prefecture_by_either_language_or_its_number() {
    for name in ["Tokyo", "tokyo", "TOKYO", " Tokyo ", "東京都", "13"] {
        assert_eq!(Prefecture::lookup(name), Ok(tokyo()), "{name:?} names Tokyo");
    }
    assert_eq!(Prefecture::lookup("1").map(Prefecture::english), Ok("Hokkaido"));
    assert_eq!(Prefecture::lookup("大阪府").map(Prefecture::code), Ok(27));
}

#[test]
fn lookup_refuses_unknown_names_and_numbers_written_another_way() {
    for name in ["", "Edo", "東京", "0", "48", "013", "+13", "1e1", " ", "13.0"] {
        assert_eq!(
            Prefecture::lookup(name),
            Err(PrefectureError::UnknownName {
                name: String::from(name)
            }),
            "{name:?} is not one plain spelling of a prefecture"
        );
    }
}

#[test]
fn a_prefecture_displays_as_its_english_name() {
    assert_eq!(tokyo().to_string(), "Tokyo");
    assert_eq!(tokyo().japanese(), "東京都");
}

#[test]
fn the_regions_cover_every_prefecture_once_in_code_order() {
    let codes: Vec<u8> = Region::ALL
        .iter()
        .flat_map(|region| region.prefectures())
        .map(Prefecture::code)
        .collect();

    assert_eq!(codes, (1..=47).collect::<Vec<u8>>());
}

#[test]
fn each_prefecture_knows_its_region() {
    for region in Region::ALL {
        for prefecture in region.prefectures() {
            assert_eq!(prefecture.region(), region, "{prefecture} is in {}", region.english());
        }
    }
    assert_eq!(tokyo().region(), Region::Kanto);
    assert_eq!(
        Prefecture::lookup("Okinawa").map(Prefecture::region),
        Ok(Region::KyushuOkinawa)
    );
}

#[test]
fn regions_have_names_in_both_languages() {
    assert_eq!(
        Region::ALL.map(Region::english),
        [
            "Hokkaido",
            "Tohoku",
            "Kanto",
            "Chubu",
            "Kansai",
            "Chugoku",
            "Shikoku",
            "Kyushu and Okinawa"
        ]
    );
    assert_eq!(
        Region::ALL.map(Region::japanese),
        ["北海道", "東北", "関東", "中部", "近畿", "中国", "四国", "九州・沖縄"]
    );
}
