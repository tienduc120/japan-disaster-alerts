use alerts_application::Settings;
use alerts_domain::AlertId;
use jiff::Timestamp;

use super::{OldHistory, OldProgram, OldProgramError};
use crate::test_folder::TestFolder;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn nothing_saved_by_the_old_program_is_none() {
    let folder = TestFolder::new();
    let old = OldProgram::new(folder.path().to_path_buf());

    assert_eq!((old.settings().unwrap(), old.history().unwrap()), (None, None));
}

#[test]
fn the_old_settings_become_this_programs() {
    let folder = TestFolder::new();
    std::fs::write(
        folder.file("config.json"),
        r#"{"webhook_url": "https://discord.com/api/webhooks/1/x", "location": "Tokyo,14,大阪府", "min_intensity": "6-", "popup": true}"#,
    )
    .unwrap();

    let settings = OldProgram::new(folder.path().to_path_buf())
        .settings()
        .unwrap()
        .unwrap();

    assert_eq!(
        settings,
        Settings {
            webhook: "https://discord.com/api/webhooks/1/x".to_owned(),
            everywhere: false,
            prefectures: vec![13, 14, 27],
            min_intensity: "6-".to_owned(),
            popup: true,
            ..Settings::default()
        }
    );
}

#[test]
fn all_japan_and_the_old_defaults_come_over_too() {
    let folder = TestFolder::new();
    std::fs::write(folder.file("config.json"), "\u{feff}{\"location\": \"all\"}").unwrap();

    let everywhere = OldProgram::new(folder.path().to_path_buf())
        .settings()
        .unwrap()
        .unwrap();
    std::fs::write(folder.file("config.json"), "{}").unwrap();
    let empty = OldProgram::new(folder.path().to_path_buf())
        .settings()
        .unwrap()
        .unwrap();

    assert!(
        everywhere.everywhere,
        "a byte-order mark is skipped and all means the whole country"
    );
    assert_eq!(
        (empty.prefectures, empty.min_intensity.as_str(), empty.popup),
        (vec![13], "5-", false),
        "the old program's own defaults: Tokyo, 5-, and the pop-up off"
    );
}

#[test]
fn a_location_the_old_program_could_not_have_saved_falls_back_to_tokyo() {
    let folder = TestFolder::new();
    std::fs::write(folder.file("config.json"), r#"{"location": "Edo"}"#).unwrap();

    let settings = OldProgram::new(folder.path().to_path_buf())
        .settings()
        .unwrap()
        .unwrap();

    assert_eq!((settings.everywhere, settings.prefectures), (false, vec![13]));
}

#[test]
fn the_old_history_comes_over_with_its_horizon() {
    let folder = TestFolder::new();
    std::fs::write(
        folder.file("state.json"),
        r#"{"version":1,"horizon":"2026-10-18T21:00:00.123456789+09:00","sent":{"20261018140005":"2026-10-18T14:00:30+09:00"}}"#,
    )
    .unwrap();

    let history = OldProgram::new(folder.path().to_path_buf()).history().unwrap().unwrap();

    assert_eq!(
        history,
        OldHistory {
            horizon: Some(at("2026-10-18T12:00:00.123456789Z")),
            sent: vec![(AlertId::new("20261018140005").unwrap(), at("2026-10-18T05:00:30Z"))],
        }
    );
}

#[test]
fn the_old_programs_never_is_no_horizon() {
    let folder = TestFolder::new();
    std::fs::write(
        folder.file("state.json"),
        r#"{"version":1,"horizon":"0001-01-01T00:00:00Z","sent":{}}"#,
    )
    .unwrap();

    let history = OldProgram::new(folder.path().to_path_buf()).history().unwrap().unwrap();

    assert_eq!(history.horizon, None);
}

#[test]
fn a_damaged_old_file_is_reported() {
    let folder = TestFolder::new();
    std::fs::write(folder.file("config.json"), "{not json").unwrap();

    let read = OldProgram::new(folder.path().to_path_buf()).settings();

    assert!(matches!(read, Err(OldProgramError::Damaged(_))), "{read:?}");
}
