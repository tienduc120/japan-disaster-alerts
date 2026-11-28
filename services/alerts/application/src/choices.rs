use alerts_domain::{Intensity, Prefecture, Region};

/// A region as the settings window groups the prefectures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionChoice {
    pub english: &'static str,
    pub japanese: &'static str,
    pub prefectures: Vec<PrefectureChoice>,
}

/// One prefecture to tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefectureChoice {
    pub code: u8,
    pub english: &'static str,
    pub japanese: &'static str,
}

/// One earthquake strength to choose, by the value the settings keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrengthChoice {
    pub value: &'static str,
    pub japanese: &'static str,
}

/// The eight regions north to south, each with its prefectures.
pub fn region_choices() -> Vec<RegionChoice> {
    Region::ALL
        .into_iter()
        .map(|region| RegionChoice {
            english: region.english(),
            japanese: region.japanese(),
            prefectures: region.prefectures().map(prefecture_choice).collect(),
        })
        .collect()
}

fn prefecture_choice(prefecture: Prefecture) -> PrefectureChoice {
    PrefectureChoice {
        code: prefecture.code(),
        english: prefecture.english(),
        japanese: prefecture.japanese(),
    }
}

/// Every earthquake strength, weakest first.
pub fn strength_choices() -> Vec<StrengthChoice> {
    Intensity::ALL
        .into_iter()
        .map(|level| StrengthChoice {
            value: level.as_str(),
            japanese: level.japanese(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
