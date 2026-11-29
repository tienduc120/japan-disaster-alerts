use alerts_application::Theme;

use super::WindowFile;
use crate::test_folder::TestFolder;

#[test]
fn a_window_never_themed_follows_windows() {
    let folder = TestFolder::new();

    let theme = WindowFile::new(folder.file("window.json")).theme().unwrap();

    assert_eq!(theme, None);
}

#[test]
fn the_picked_theme_is_kept() {
    let folder = TestFolder::new();
    let file = WindowFile::new(folder.file("window.json"));

    for theme in [Theme::Dark, Theme::Light] {
        file.set_theme(theme).unwrap();
        assert_eq!(file.theme().unwrap(), Some(theme));
    }
}

#[test]
fn a_damaged_or_unknown_look_follows_windows_rather_than_failing() {
    let folder = TestFolder::new();
    let path = folder.file("window.json");
    let file = WindowFile::new(path.clone());

    for contents in ["{not json", r#"{"theme":"purple"}"#, "{}"] {
        std::fs::write(&path, contents).unwrap();
        assert_eq!(file.theme().unwrap(), None, "{contents}");
    }
}

#[test]
fn a_file_saved_by_an_editor_with_a_byte_order_mark_is_read() {
    let folder = TestFolder::new();
    let path = folder.file("window.json");
    std::fs::write(&path, "\u{feff}{\"theme\":\"dark\"}").unwrap();

    assert_eq!(WindowFile::new(path).theme().unwrap(), Some(Theme::Dark));
}
