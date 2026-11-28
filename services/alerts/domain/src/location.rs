//! Where alerts matter to the person: some prefectures, or all of Japan.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::Prefecture;

/// Where alerts matter. The prefectures are a bit set, one bit per JIS code, so order and repeats in a list do not
/// matter and two locations that mean the same place are equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    scope: Scope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    Everywhere,
    Prefectures(u64),
}

/// The word for the whole country in a written setting.
const EVERYWHERE: &str = "all";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LocationError {
    /// An empty choice never means the whole country, so it can never send every alert by accident.
    #[error("no prefecture is chosen")]
    Empty,
    #[error("\"all\" already means the whole country, so use it alone")]
    AllWithOthers,
    #[error(
        "{}; use English or Japanese names or numbers 1 to 47, separated by commas, or \"all\"",
        not_prefectures(.names)
    )]
    Unknown { names: Vec<String> },
}

impl Location {
    /// The whole country, for someone moving around.
    pub const fn everywhere() -> Self {
        Self {
            scope: Scope::Everywhere,
        }
    }

    /// Every given prefecture.
    pub fn of(prefectures: impl IntoIterator<Item = Prefecture>) -> Result<Self, LocationError> {
        let mask = prefectures.into_iter().fold(0, |mask, p| mask | bit(p));
        if mask == 0 {
            return Err(LocationError::Empty);
        }
        Ok(Self {
            scope: Scope::Prefectures(mask),
        })
    }

    /// Reads a written setting: `all`, or prefectures by English or Japanese name or number, separated by commas, such
    /// as `Tokyo,14,大阪府`. Every unknown name is reported at once.
    pub fn parse(text: &str) -> Result<Self, LocationError> {
        let places: Vec<&str> = text
            .split(',')
            .map(str::trim)
            .filter(|place| !place.is_empty())
            .collect();
        if places.iter().any(|place| place.eq_ignore_ascii_case(EVERYWHERE)) {
            return if places.len() == 1 {
                Ok(Self::everywhere())
            } else {
                Err(LocationError::AllWithOthers)
            };
        }
        let mut found = Vec::new();
        let mut unknown = Vec::new();
        for place in places {
            match Prefecture::lookup(place) {
                Ok(prefecture) => found.push(prefecture),
                Err(_) => unknown.push(String::from(place)),
            }
        }
        if !unknown.is_empty() {
            return Err(LocationError::Unknown { names: unknown });
        }
        Self::of(found)
    }

    pub const fn is_everywhere(self) -> bool {
        matches!(self.scope, Scope::Everywhere)
    }

    /// Whether an alert for this prefecture matters here.
    pub const fn covers(self, prefecture: Prefecture) -> bool {
        match self.scope {
            Scope::Everywhere => true,
            Scope::Prefectures(mask) => mask & bit(prefecture) != 0,
        }
    }

    /// The chosen prefectures in code order; all 47 when it is the whole country.
    pub fn prefectures(self) -> impl Iterator<Item = Prefecture> {
        Prefecture::all().filter(move |p| self.covers(*p))
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_everywhere() {
            return f.write_str("all Japan");
        }
        for (i, prefecture) in self.prefectures().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str(prefecture.english())?;
        }
        Ok(())
    }
}

const fn bit(prefecture: Prefecture) -> u64 {
    1 << (prefecture.code() - 1)
}

/// `"Edo" is not a prefecture`, or `"Edo", "48" and "Kyouto" are not prefectures`.
fn not_prefectures(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| alloc::format!("{name:?}")).collect();
    match quoted.split_last() {
        Some((only, [])) => alloc::format!("{only} is not a prefecture"),
        Some((last, rest)) => alloc::format!("{} and {last} are not prefectures", rest.join(", ")),
        None => String::from("no name is a prefecture"),
    }
}

#[cfg(test)]
mod tests;
