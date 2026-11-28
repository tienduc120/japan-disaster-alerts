use alerts_application::{Language, Settings, SettingsStore, SettingsStoreError};

use super::SettingsFile;
use crate::test_folder::TestFolder;

fn changed() -> Settings {
    Settings {
        webhook: "https://example.com/hook/secret".to_owned(),
        everywhere: true,
        prefectures: vec![13, 27],
        min_intensity: "6-".to_owned(),
        popup: false,
        tray_icon: false,
        heartbeat_hours: 24,
        language: Language::Japanese,
    }
}

#[tokio::test]
async fn nothing_saved_yet_is_none_not_an_error() {
    let folder = TestFolder::new();

    let loaded = SettingsFile::new(folder.file("settings.json")).load().await.unwrap();

    assert_eq!(loaded, None);
}

#[tokio::test]
async fn saved_settings_come_back_after_a_restart() {
    let folder = TestFolder::new();
    let path = folder.file("nested").join("settings.json");

    SettingsFile::new(path.clone()).save(&changed()).await.unwrap();
    let loaded = SettingsFile::new(path).load().await.unwrap();

    assert_eq!(
        loaded,
        Some(changed()),
        "the folder is made when missing, and every field round-trips"
    );
}

#[tokio::test]
async fn the_file_is_readable_json_with_stable_names() {
    let folder = TestFolder::new();
    let path = folder.file("settings.json");

    SettingsFile::new(path.clone()).save(&changed()).await.unwrap();
    let text = std::fs::read_to_string(path).unwrap();

    for name in [
        "\"webhook_url\"",
        "\"everywhere\"",
        "\"prefectures\"",
        "\"min_intensity\"",
        "\"language\": \"ja\"",
    ] {
        assert!(text.contains(name), "{name} in {text}");
    }
}

#[tokio::test]
async fn a_setting_the_file_leaves_out_takes_its_default_and_an_unknown_one_is_ignored() {
    let folder = TestFolder::new();
    let path = folder.file("settings.json");
    std::fs::write(&path, r#"{"min_intensity": "4", "from_a_newer_version": 1}"#).unwrap();

    let loaded = SettingsFile::new(path).load().await.unwrap();

    assert_eq!(
        loaded,
        Some(Settings {
            min_intensity: "4".to_owned(),
            ..Settings::default()
        })
    );
}

#[tokio::test]
async fn a_file_with_a_byte_order_mark_is_still_read() {
    let folder = TestFolder::new();
    let path = folder.file("settings.json");
    std::fs::write(&path, b"\xef\xbb\xbf{\"popup\": false}").unwrap();

    let loaded = SettingsFile::new(path).load().await.unwrap();

    assert_eq!(loaded.map(|s| s.popup), Some(false));
}

#[tokio::test]
async fn a_damaged_file_is_reported_as_damaged() {
    let folder = TestFolder::new();
    let path = folder.file("settings.json");
    std::fs::write(&path, "{not json").unwrap();

    let loaded = SettingsFile::new(path).load().await;

    assert!(matches!(loaded, Err(SettingsStoreError::Damaged(_))), "{loaded:?}");
}

#[tokio::test]
async fn saving_leaves_no_partial_file_or_litter() {
    let folder = TestFolder::new();
    let file = SettingsFile::new(folder.file("settings.json"));

    file.save(&Settings::default()).await.unwrap();
    file.save(&changed()).await.unwrap();

    assert_eq!(folder.names(), ["settings.json"]);
}

#[tokio::test]
async fn a_place_that_cannot_be_written_is_an_error() {
    let folder = TestFolder::new();
    std::fs::write(folder.file("blocker"), "a file where a folder should be").unwrap();
    let file = SettingsFile::new(folder.file("blocker").join("settings.json"));

    let saved = file.save(&Settings::default()).await;

    assert!(matches!(saved, Err(SettingsStoreError::Unwritable(_))), "{saved:?}");
    assert!(folder.path().join("blocker").is_file());
}
