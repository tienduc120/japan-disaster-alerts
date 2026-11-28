use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::{Location, LocationError};
use crate::Prefecture;

fn prefecture(code: u8) -> Prefecture {
    Prefecture::from_code(code).unwrap()
}

const TOKYO: u8 = 13;
const KANAGAWA: u8 = 14;
const OSAKA: u8 = 27;

#[test]
fn a_location_covers_exactly_its_prefectures() {
    let location = Location::of([prefecture(TOKYO), prefecture(KANAGAWA)]).unwrap();

    let covered: Vec<u8> = Prefecture::all()
        .filter(|p| location.covers(*p))
        .map(Prefecture::code)
        .collect();

    assert_eq!(covered, vec![TOKYO, KANAGAWA]);
    assert!(!location.is_everywhere());
}

#[test]
fn the_whole_country_covers_every_prefecture() {
    let location = Location::everywhere();

    assert!(location.is_everywhere());
    assert!(Prefecture::all().all(|p| location.covers(p)));
    assert_eq!(location.prefectures().count(), 47);
}

#[test]
fn no_prefectures_is_refused_rather_than_meaning_all_japan() {
    assert_eq!(Location::of([]), Err(LocationError::Empty));
}

#[test]
fn order_and_repeats_in_a_list_do_not_matter() {
    let one = Location::of([prefecture(OSAKA), prefecture(TOKYO), prefecture(OSAKA)]).unwrap();
    let other = Location::of([prefecture(TOKYO), prefecture(OSAKA)]).unwrap();

    assert_eq!(one, other);
    assert_eq!(
        one.prefectures().map(Prefecture::code).collect::<Vec<_>>(),
        vec![TOKYO, OSAKA]
    );
}

#[test]
fn a_location_prints_where_it_is() {
    let list = Location::of([prefecture(KANAGAWA), prefecture(TOKYO)]).unwrap();

    assert_eq!(list.to_string(), "Tokyo, Kanagawa", "code order, English names");
    assert_eq!(Location::everywhere().to_string(), "all Japan");
}

#[test]
fn a_written_setting_takes_names_in_either_language_and_numbers() {
    let parsed = Location::parse(" Tokyo, 14 ,大阪府,").unwrap();

    assert_eq!(
        parsed,
        Location::of([prefecture(TOKYO), prefecture(KANAGAWA), prefecture(OSAKA)]).unwrap()
    );
}

#[test]
fn all_alone_is_the_whole_country_in_any_case() {
    for text in ["all", "ALL", " All "] {
        assert_eq!(Location::parse(text), Ok(Location::everywhere()), "{text:?}");
    }
}

#[test]
fn all_with_prefectures_is_refused() {
    assert_eq!(Location::parse("all,Tokyo"), Err(LocationError::AllWithOthers));
}

#[test]
fn a_setting_with_no_place_is_refused() {
    for text in ["", " ", ",", " , ,"] {
        assert_eq!(Location::parse(text), Err(LocationError::Empty), "{text:?}");
    }
}

#[test]
fn every_unknown_name_is_reported_at_once() {
    let error = Location::parse("Tokyo,Edo,48,Osaka,Kyouto").unwrap_err();

    assert_eq!(
        error,
        LocationError::Unknown {
            names: vec![String::from("Edo"), String::from("48"), String::from("Kyouto")]
        }
    );
    assert!(
        error
            .to_string()
            .starts_with("\"Edo\", \"48\" and \"Kyouto\" are not prefectures; "),
        "the message names them all: {error}"
    );
}

#[test]
fn one_unknown_name_reads_as_one() {
    let error = Location::parse("Edo").unwrap_err();

    assert!(
        error.to_string().starts_with("\"Edo\" is not a prefecture; "),
        "{error}"
    );
}
