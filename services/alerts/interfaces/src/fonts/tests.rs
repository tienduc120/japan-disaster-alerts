use std::path::PathBuf;

use super::{FontError, read_first_font};

fn folder(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("jda-fonts-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn the_first_japanese_font_found_is_used() {
    let fonts = folder("found");
    std::fs::write(fonts.join("meiryo.ttc"), b"meiryo").unwrap();
    std::fs::write(fonts.join("msgothic.ttc"), b"gothic").unwrap();

    let (name, bytes) = read_first_font(&fonts).unwrap();
    std::fs::remove_dir_all(&fonts).unwrap();

    assert_eq!(
        (name.as_str(), bytes.as_slice()),
        ("meiryo.ttc", b"meiryo".as_slice()),
        "Meiryo comes before MS Gothic"
    );
}

#[test]
fn a_folder_without_a_japanese_font_is_an_error() {
    let fonts = folder("none");
    std::fs::write(fonts.join("arial.ttf"), b"latin only").unwrap();

    let read = read_first_font(&fonts);
    std::fs::remove_dir_all(&fonts).unwrap();

    assert!(matches!(read, Err(FontError::NoneLoaded { .. })));
}
