//! System fonts for the window. egui draws no text without a font, and the Japanese fonts it could bundle are under
//! licenses this repository does not take in, so the window borrows fonts Windows already has.
//!
//! Segoe UI draws Latin, and a Japanese UI face draws what Segoe UI lacks. Both UI faces share Segoe UI's line
//! height; Yu Gothic and Meiryo themselves add half an em of line gap below the text, which egui puts under the
//! glyphs, so text in them sits high in every row and button.

use std::path::{Path, PathBuf};

/// The Latin font: Segoe UI, the font of Windows itself.
const LATIN: (&str, u32) = ("segoeui.ttf", 0);

/// The Japanese faces in order of preference, each a file and a face in it: Yu Gothic UI (Windows 10 and later, in
/// both Yu Gothic files), then Meiryo UI and MS Gothic.
const JAPANESE: [(&str, u32); 4] = [
    ("YuGothM.ttc", 1),
    ("YuGothR.ttc", 1),
    ("meiryo.ttc", 2),
    ("msgothic.ttc", 0),
];

#[derive(Debug, thiserror::Error)]
pub enum FontError {
    #[error("no font for the window could be read from {}", .folder.display())]
    NoneLoaded { folder: PathBuf },
}

/// One font read from the system's fonts.
#[derive(Debug)]
pub(crate) struct SystemFont {
    pub(crate) file: String,
    pub(crate) face: u32,
    pub(crate) bytes: Vec<u8>,
}

/// Installs Segoe UI and the first readable Japanese face, in that order, as the proportional and monospace fonts.
pub fn install_system_font(ctx: &egui::Context, fonts_dir: &Path) -> Result<(), FontError> {
    let mut fonts = egui::FontDefinitions::empty();
    for font in read_fonts(fonts_dir)? {
        let name = format!("{}#{}", font.file, font.face);
        let mut data = egui::FontData::from_owned(font.bytes);
        data.index = font.face;
        fonts.font_data.insert(name.clone(), std::sync::Arc::new(data));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push(name.clone());
        }
    }
    ctx.set_fonts(fonts);
    Ok(())
}

/// Segoe UI when it can be read, then the first Japanese face that can. Either alone still draws a window.
pub(crate) fn read_fonts(fonts_dir: &Path) -> Result<Vec<SystemFont>, FontError> {
    // A font that is missing or unreadable is not an error: the next candidate is tried.
    let read = |(file, face): (&str, u32)| {
        let bytes = std::fs::read(fonts_dir.join(file)).ok()?;
        Some(SystemFont {
            file: file.to_owned(),
            face,
            bytes,
        })
    };
    let fonts: Vec<SystemFont> = read(LATIN)
        .into_iter()
        .chain(JAPANESE.into_iter().find_map(read))
        .collect();
    if fonts.is_empty() {
        return Err(FontError::NoneLoaded {
            folder: fonts_dir.to_path_buf(),
        });
    }
    Ok(fonts)
}

#[cfg(test)]
mod tests;
