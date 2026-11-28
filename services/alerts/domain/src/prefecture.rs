//! The 47 prefectures, and the eight regions the settings group them in.

use alloc::string::String;
use core::fmt;
use core::ops::RangeInclusive;

/// One of the 47 prefectures, by its JIS code. Alerts are matched by prefecture, never by distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Prefecture {
    code: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrefectureError {
    #[error("{code} is not a prefecture number; use 1 to 47")]
    NoSuchCode { code: u8 },
    #[error("{name:?} is not a prefecture; use an English or Japanese name, or a number from 1 to 47")]
    UnknownName { name: String },
}

/// English and Japanese names, in JIS code order: the code is the index plus one.
const NAMES: [(&str, &str); 47] = [
    ("Hokkaido", "北海道"),
    ("Aomori", "青森県"),
    ("Iwate", "岩手県"),
    ("Miyagi", "宮城県"),
    ("Akita", "秋田県"),
    ("Yamagata", "山形県"),
    ("Fukushima", "福島県"),
    ("Ibaraki", "茨城県"),
    ("Tochigi", "栃木県"),
    ("Gunma", "群馬県"),
    ("Saitama", "埼玉県"),
    ("Chiba", "千葉県"),
    ("Tokyo", "東京都"),
    ("Kanagawa", "神奈川県"),
    ("Niigata", "新潟県"),
    ("Toyama", "富山県"),
    ("Ishikawa", "石川県"),
    ("Fukui", "福井県"),
    ("Yamanashi", "山梨県"),
    ("Nagano", "長野県"),
    ("Gifu", "岐阜県"),
    ("Shizuoka", "静岡県"),
    ("Aichi", "愛知県"),
    ("Mie", "三重県"),
    ("Shiga", "滋賀県"),
    ("Kyoto", "京都府"),
    ("Osaka", "大阪府"),
    ("Hyogo", "兵庫県"),
    ("Nara", "奈良県"),
    ("Wakayama", "和歌山県"),
    ("Tottori", "鳥取県"),
    ("Shimane", "島根県"),
    ("Okayama", "岡山県"),
    ("Hiroshima", "広島県"),
    ("Yamaguchi", "山口県"),
    ("Tokushima", "徳島県"),
    ("Kagawa", "香川県"),
    ("Ehime", "愛媛県"),
    ("Kochi", "高知県"),
    ("Fukuoka", "福岡県"),
    ("Saga", "佐賀県"),
    ("Nagasaki", "長崎県"),
    ("Kumamoto", "熊本県"),
    ("Oita", "大分県"),
    ("Miyazaki", "宮崎県"),
    ("Kagoshima", "鹿児島県"),
    ("Okinawa", "沖縄県"),
];

/// A prefecture number has one or two plain digits. A number parser would also take `+13` or `013`, and one spelling
/// per prefecture keeps the list people read the whole truth.
const MAX_CODE_DIGITS: usize = 2;

impl Prefecture {
    pub const COUNT: u8 = 47;

    pub fn from_code(code: u8) -> Result<Self, PrefectureError> {
        if (1..=Self::COUNT).contains(&code) {
            Ok(Self { code })
        } else {
            Err(PrefectureError::NoSuchCode { code })
        }
    }

    /// Finds a prefecture by its English name (any case), its full Japanese name, or its number from 1 to 47.
    pub fn lookup(name: &str) -> Result<Self, PrefectureError> {
        let trimmed = name.trim();
        let found = match plain_number(trimmed) {
            Some(code) => Self::from_code(code).ok(),
            None => Self::all().find(|p| p.english().eq_ignore_ascii_case(trimmed) || p.japanese() == trimmed),
        };
        found.ok_or_else(|| PrefectureError::UnknownName {
            name: String::from(name),
        })
    }

    /// All 47, in JIS code order, which runs north to south.
    pub fn all() -> impl Iterator<Item = Self> {
        (1..=Self::COUNT).map(|code| Self { code })
    }

    pub const fn code(self) -> u8 {
        self.code
    }

    pub fn english(self) -> &'static str {
        self.names().0
    }

    pub fn japanese(self) -> &'static str {
        self.names().1
    }

    pub fn region(self) -> Region {
        Region::ALL
            .into_iter()
            .find(|region| region.codes().contains(&self.code))
            .unwrap_or(Region::KyushuOkinawa)
    }

    fn names(self) -> (&'static str, &'static str) {
        // A Prefecture is only made from a code in 1..=47, so the entry is always there.
        NAMES.get(usize::from(self.code) - 1).copied().unwrap_or(("", ""))
    }
}

/// One or two ASCII digits, and nothing else.
fn plain_number(text: &str) -> Option<u8> {
    let digits_only = !text.is_empty() && text.len() <= MAX_CODE_DIGITS && text.bytes().all(|b| b.is_ascii_digit());
    if digits_only { text.parse().ok() } else { None }
}

impl fmt::Display for Prefecture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.english())
    }
}

/// A region of Japan, as the settings group the prefectures. The codes run north to south, so a region is a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Hokkaido,
    Tohoku,
    Kanto,
    Chubu,
    Kansai,
    Chugoku,
    Shikoku,
    KyushuOkinawa,
}

impl Region {
    /// Every region, north to south.
    pub const ALL: [Self; 8] = [
        Self::Hokkaido,
        Self::Tohoku,
        Self::Kanto,
        Self::Chubu,
        Self::Kansai,
        Self::Chugoku,
        Self::Shikoku,
        Self::KyushuOkinawa,
    ];

    pub const fn english(self) -> &'static str {
        match self {
            Self::Hokkaido => "Hokkaido",
            Self::Tohoku => "Tohoku",
            Self::Kanto => "Kanto",
            Self::Chubu => "Chubu",
            Self::Kansai => "Kansai",
            Self::Chugoku => "Chugoku",
            Self::Shikoku => "Shikoku",
            Self::KyushuOkinawa => "Kyushu and Okinawa",
        }
    }

    pub const fn japanese(self) -> &'static str {
        match self {
            Self::Hokkaido => "北海道",
            Self::Tohoku => "東北",
            Self::Kanto => "関東",
            Self::Chubu => "中部",
            Self::Kansai => "近畿",
            Self::Chugoku => "中国",
            Self::Shikoku => "四国",
            Self::KyushuOkinawa => "九州・沖縄",
        }
    }

    /// The region's prefectures, in code order.
    pub fn prefectures(self) -> impl Iterator<Item = Prefecture> {
        self.codes().map(|code| Prefecture { code })
    }

    const fn codes(self) -> RangeInclusive<u8> {
        match self {
            Self::Hokkaido => 1..=1,
            Self::Tohoku => 2..=7,
            Self::Kanto => 8..=14,
            Self::Chubu => 15..=23,
            Self::Kansai => 24..=30,
            Self::Chugoku => 31..=35,
            Self::Shikoku => 36..=39,
            Self::KyushuOkinawa => 40..=47,
        }
    }
}

#[cfg(test)]
mod tests;
