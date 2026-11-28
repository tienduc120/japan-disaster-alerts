use super::{region_choices, strength_choices};

#[test]
fn the_window_lists_eight_regions_and_all_forty_seven_prefectures_in_order() {
    let regions = region_choices();

    let codes: Vec<u8> = regions
        .iter()
        .flat_map(|region| region.prefectures.iter().map(|p| p.code))
        .collect();

    assert_eq!(regions.len(), 8);
    assert_eq!(codes, (1..=47).collect::<Vec<u8>>());
    assert_eq!((regions[2].english, regions[2].japanese), ("Kanto", "関東"));
    let tokyo = regions[2].prefectures.iter().find(|p| p.code == 13).unwrap();
    assert_eq!((tokyo.english, tokyo.japanese), ("Tokyo", "東京都"));
}

#[test]
fn every_strength_is_offered_weakest_first_with_its_japanese_wording() {
    let values: Vec<&str> = strength_choices().iter().map(|choice| choice.value).collect();

    assert_eq!(values, ["0", "1", "2", "3", "4", "5-", "5+", "6-", "6+", "7"]);
    assert_eq!(strength_choices()[5].japanese, "5弱");
}
