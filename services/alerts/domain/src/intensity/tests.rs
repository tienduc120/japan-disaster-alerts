use alloc::string::ToString;

use super::Intensity;

#[test]
fn every_level_parses_from_jma_notation_and_from_japanese() {
    let cases = [
        ("0", Intensity::Zero),
        ("1", Intensity::One),
        ("2", Intensity::Two),
        ("3", Intensity::Three),
        ("4", Intensity::Four),
        ("5-", Intensity::FiveLower),
        ("5弱", Intensity::FiveLower),
        ("5+", Intensity::FiveUpper),
        ("5強", Intensity::FiveUpper),
        ("6-", Intensity::SixLower),
        ("6弱", Intensity::SixLower),
        ("6+", Intensity::SixUpper),
        ("6強", Intensity::SixUpper),
        ("7", Intensity::Seven),
    ];

    for (text, want) in cases {
        assert_eq!(Intensity::parse(text), Ok(want), "{text:?} is a level of the scale");
    }
}

#[test]
fn stray_whitespace_from_real_telegrams_is_ignored() {
    assert_eq!(
        Intensity::parse("4 "),
        Ok(Intensity::Four),
        "JMA writes \"4 \" in some telegrams"
    );
    assert_eq!(Intensity::parse(" 5弱\n"), Ok(Intensity::FiveLower));
}

#[test]
fn what_is_not_a_level_is_refused_and_named_in_the_error() {
    for text in ["", "8", "5", "6", "-1", "5 -", "five", "5弱弱"] {
        let error = Intensity::parse(text).unwrap_err();

        assert!(
            error.to_string().contains(&alloc::format!("{text:?}")),
            "the error names what was given: {error}"
        );
    }
}

#[test]
fn the_scale_is_ordered_so_a_threshold_is_a_comparison() {
    assert!(Intensity::Four < Intensity::FiveLower);
    assert!(Intensity::FiveLower < Intensity::FiveUpper);
    assert!(Intensity::SixUpper < Intensity::Seven);
    assert!(Intensity::ALL.is_sorted(), "ALL runs weakest first");
}

#[test]
fn jma_notation_and_japanese_both_parse_back_to_the_same_level() {
    for level in Intensity::ALL {
        assert_eq!(
            Intensity::parse(level.as_str()),
            Ok(level),
            "{level} written in JMA notation"
        );
        assert_eq!(
            Intensity::parse(level.japanese()),
            Ok(level),
            "{level} written in Japanese"
        );
        assert_eq!(level.to_string(), level.as_str(), "display is JMA notation");
    }
}

#[test]
fn japanese_says_lower_and_upper_in_words() {
    assert_eq!(
        [
            Intensity::FiveLower,
            Intensity::FiveUpper,
            Intensity::SixLower,
            Intensity::SixUpper
        ]
        .map(Intensity::japanese),
        ["5弱", "5強", "6弱", "6強"]
    );
    assert_eq!(Intensity::Seven.japanese(), "7");
}
