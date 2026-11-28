//! The JMA seismic intensity scale (shindo).

use alloc::string::String;
use core::fmt;

/// One level of the JMA scale. JMA splits 5 and 6 into a lower and an upper level. The levels are ordered, so a
/// threshold is a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Intensity {
    Zero,
    One,
    Two,
    Three,
    Four,
    FiveLower,
    FiveUpper,
    SixLower,
    SixUpper,
    Seven,
}

/// The text was not a level of the scale.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{text:?} is not a JMA seismic intensity; use 0 to 4, 5-, 5+, 6-, 6+ or 7")]
pub struct IntensityError {
    text: String,
}

impl Intensity {
    /// Every level, weakest first.
    pub const ALL: [Self; 10] = [
        Self::Zero,
        Self::One,
        Self::Two,
        Self::Three,
        Self::Four,
        Self::FiveLower,
        Self::FiveUpper,
        Self::SixLower,
        Self::SixUpper,
        Self::Seven,
    ];

    /// Reads the notation JMA uses in its data (`5-`, `5+`) and the Japanese one (`5弱`, `5強`). Real telegrams carry
    /// stray whitespace (`"4 "`), so it is trimmed.
    pub fn parse(text: &str) -> Result<Self, IntensityError> {
        let trimmed = text.trim();
        Self::ALL
            .into_iter()
            .find(|level| trimmed == level.as_str() || trimmed == level.japanese())
            .ok_or_else(|| IntensityError {
                text: String::from(text),
            })
    }

    /// JMA's own notation, such as `5-` for the lower 5.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Zero => "0",
            Self::One => "1",
            Self::Two => "2",
            Self::Three => "3",
            Self::Four => "4",
            Self::FiveLower => "5-",
            Self::FiveUpper => "5+",
            Self::SixLower => "6-",
            Self::SixUpper => "6+",
            Self::Seven => "7",
        }
    }

    /// How the level is said and written in Japanese, such as `5弱` for the lower 5.
    pub const fn japanese(self) -> &'static str {
        match self {
            Self::FiveLower => "5弱",
            Self::FiveUpper => "5強",
            Self::SixLower => "6弱",
            Self::SixUpper => "6強",
            Self::Zero | Self::One | Self::Two | Self::Three | Self::Four | Self::Seven => self.as_str(),
        }
    }
}

impl fmt::Display for Intensity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests;
