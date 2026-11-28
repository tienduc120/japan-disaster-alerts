//! A system font that covers Japanese. egui draws no text without a font, and the Japanese fonts it could bundle are
//! under licenses this repository does not take in, so the window borrows one Windows already has.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

/// In order of preference: Yu Gothic (Windows 10 and later), then Meiryo and MS Gothic. All cover Latin as well.
const CANDIDATES: [&str; 4] = ["YuGothM.ttc", "YuGothR.ttc", "meiryo.ttc", "msgothic.ttc"];

#[derive(Debug, thiserror::Error)]
pub enum FontError {
    #[error("no font that covers Japanese could be read from {}", .folder.display())]
    NoneLoaded { folder: PathBuf },
}

/// Installs the first readable system font as the proportional and monospace font.
pub fn install_system_font(ctx: &egui::Context, fonts_dir: &Path) -> Result<(), FontError> {
    let (name, bytes) = read_first_font(fonts_dir)?;
    let mut fonts = FontDefinitions::empty();
    fonts
        .font_data
        .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.entry(family).or_default().push(name.clone());
    }
    ctx.set_fonts(fonts);
    Ok(())
}

/// The name and bytes of the first candidate that can be read.
pub(crate) fn read_first_font(fonts_dir: &Path) -> Result<(String, Vec<u8>), FontError> {
    CANDIDATES
        .iter()
        .find_map(|name| {
            // A font that is missing or unreadable is not an error: the next candidate is tried.
            let bytes = std::fs::read(fonts_dir.join(name)).ok()?;
            Some(((*name).to_owned(), bytes))
        })
        .ok_or_else(|| FontError::NoneLoaded {
            folder: fonts_dir.to_path_buf(),
        })
}

#[cfg(test)]
mod tests;
