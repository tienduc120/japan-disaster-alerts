use std::path::PathBuf;

use super::{FontError, read_fonts};

fn folder(tag: &str, files: &[&str]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("jda-fonts-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    for name in files {
        std::fs::write(path.join(name), name.as_bytes()).unwrap();
    }
    path
}

fn remove(folder: &std::path::Path) {
    std::fs::remove_dir_all(folder).unwrap();
}

/// The file and face of each font read, in the order the window tries them for a character.
fn chain(tag: &str, files: &[&str]) -> Result<Vec<(String, u32)>, FontError> {
    let fonts = folder(tag, files);
    let read = read_fonts(&fonts);
    remove(&fonts);
    read.map(|fonts| fonts.into_iter().map(|font| (font.file, font.face)).collect())
}

#[test]
fn segoe_ui_draws_latin_and_yu_gothic_ui_draws_japanese() {
    let read = chain("both", &["segoeui.ttf", "YuGothM.ttc", "meiryo.ttc"]).unwrap();

    assert_eq!(
        read,
        [("segoeui.ttf".to_owned(), 0), ("YuGothM.ttc".to_owned(), 1)],
        "Yu Gothic UI is the second face of YuGothM.ttc, with Segoe UI's line height"
    );
}

#[test]
fn japanese_faces_are_tried_in_order() {
    let read = chain("order", &["segoeui.ttf", "meiryo.ttc", "msgothic.ttc"]).unwrap();

    assert_eq!(
        read,
        [("segoeui.ttf".to_owned(), 0), ("meiryo.ttc".to_owned(), 2)],
        "Meiryo UI, the third face of meiryo.ttc, comes before MS Gothic"
    );
}

#[test]
fn without_segoe_ui_the_japanese_face_draws_latin_too() {
    let read = chain("japanese-only", &["YuGothM.ttc"]).unwrap();

    assert_eq!(read, [("YuGothM.ttc".to_owned(), 1)]);
}

#[test]
fn without_a_japanese_face_the_window_still_draws_latin() {
    let read = chain("latin-only", &["segoeui.ttf"]).unwrap();

    assert_eq!(read, [("segoeui.ttf".to_owned(), 0)]);
}

#[test]
fn a_folder_without_any_of_the_fonts_is_an_error() {
    let read = chain("none", &["arial.ttf"]);

    assert!(matches!(read, Err(FontError::NoneLoaded { .. })), "{read:?}");
}
