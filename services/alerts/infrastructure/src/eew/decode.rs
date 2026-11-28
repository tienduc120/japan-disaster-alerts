//! One message of P2P Quake's stream: a warning, the cancellation of one, or something this program ignores.

use alerts_domain::{Intensity, Prefecture};
use jiff::Timestamp;
use serde::Deserialize;

/// The stream's code for an early-warning (警報) message; other codes carry quake reports and the like.
const WARNING_CODE: i64 = 556;
/// In a forecast's upper bound, "or more".
const OVER_CODE: i64 = 99;

/// A warning, or the cancellation of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    event_id: String,
    cancelled: bool,
    issued: Option<Timestamp>,
    prefectures: Vec<Prefecture>,
    text: String,
}

impl Frame {
    pub fn event_id(&self) -> &str {
        &self.event_id
    }

    pub const fn is_cancellation(&self) -> bool {
        self.cancelled
    }

    pub const fn issued(&self) -> Option<Timestamp> {
        self.issued
    }

    /// The prefectures the warning covers, once each. A cancellation has none.
    pub fn prefectures(&self) -> &[Prefecture] {
        &self.prefectures
    }

    /// JMA's warning data laid out for a person. A cancellation has none.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// What a message turned out to be.
#[derive(Debug)]
pub enum Decoded {
    Frame(Frame),
    /// A warning naming a region this program does not know: sent to every prefecture, with the error to log.
    FrameDespite(Frame, EewError),
    /// Another kind of message, or a test.
    Ignored,
    Refused(EewError),
}

#[derive(Debug, thiserror::Error)]
pub enum EewError {
    #[error("the early-warning message could not be read")]
    Json(#[source] serde_json::Error),
    #[error("the early-warning message has no event id")]
    NoEventId,
    #[error("early-warning region {regions} is not a prefecture this program knows; warning everyone")]
    UnknownRegion { regions: String },
}

#[derive(Debug, Deserialize)]
struct Message {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    test: bool,
    #[serde(default)]
    cancelled: bool,
    earthquake: Option<Quake>,
    #[serde(default)]
    issue: Issue,
    areas: Option<Vec<ForecastArea>>,
}

#[derive(Debug, Default, Deserialize)]
struct Quake {
    #[serde(rename = "originTime", default)]
    origin_time: String,
    #[serde(default)]
    hypocenter: Hypocenter,
}

#[derive(Debug, Default, Deserialize)]
struct Hypocenter {
    #[serde(default)]
    name: String,
    depth: Option<f64>,
    magnitude: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
struct Issue {
    #[serde(default)]
    time: String,
    #[serde(rename = "eventId", default)]
    event_id: String,
}

#[derive(Debug, Deserialize)]
struct ForecastArea {
    #[serde(default)]
    pref: String,
    /// The service's intensity codes are whole numbers; anything else reads as unknown.
    #[serde(rename = "scaleFrom")]
    scale_from: Option<serde_json::Number>,
    #[serde(rename = "scaleTo")]
    scale_to: Option<serde_json::Number>,
}

/// A forecast region, such as `東京` or `北海道道東`, with the lowest and highest intensity code across its areas.
#[derive(Debug)]
struct RegionRange {
    name: String,
    from: i64,
    to: i64,
}

/// Reads one message. A warning naming a region this program does not know is still a warning, for every prefecture:
/// when unsure, warn.
pub fn decode(data: &[u8]) -> Decoded {
    let message: Message = match serde_json::from_slice(data) {
        Ok(message) => message,
        Err(error) => return Decoded::Refused(EewError::Json(error)),
    };
    if message.code != WARNING_CODE || message.test {
        return Decoded::Ignored;
    }
    let event_id = message.issue.event_id.trim().to_owned();
    if event_id.is_empty() {
        return Decoded::Refused(EewError::NoEventId);
    }
    let issued = japan_time(&message.issue.time);
    if message.cancelled {
        return Decoded::Frame(Frame {
            event_id,
            cancelled: true,
            issued,
            prefectures: Vec::new(),
            text: String::new(),
        });
    }
    let mut regions: Vec<RegionRange> = Vec::new();
    let mut prefectures = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for area in message.areas.iter().flatten() {
        widen(&mut regions, area);
        match prefecture_of(&area.pref) {
            Some(prefecture) if !prefectures.contains(&prefecture) => prefectures.push(prefecture),
            None if !unknown.contains(&area.pref) => unknown.push(area.pref.clone()),
            Some(_) | None => {}
        }
    }
    let text = text(message.earthquake.as_ref(), &regions);
    if unknown.is_empty() {
        return Decoded::Frame(Frame {
            event_id,
            cancelled: false,
            issued,
            prefectures,
            text,
        });
    }
    let everyone = Frame {
        event_id,
        cancelled: false,
        issued,
        prefectures: Prefecture::all().collect(),
        text,
    };
    Decoded::FrameDespite(
        everyone,
        EewError::UnknownRegion {
            regions: unknown.join(", "),
        },
    )
}

/// Widens a region's forecast range as more of its areas are seen.
fn widen(regions: &mut Vec<RegionRange>, area: &ForecastArea) {
    let code = |number: Option<&serde_json::Number>| number.and_then(serde_json::Number::as_i64).unwrap_or(-1);
    let (from, to) = (code(area.scale_from.as_ref()), code(area.scale_to.as_ref()));
    let Some(region) = regions.iter_mut().find(|region| region.name == area.pref) else {
        regions.push(RegionRange {
            name: area.pref.clone(),
            from,
            to,
        });
        return;
    };
    if from >= 0 && (region.from < 0 || from < region.from) {
        region.from = from;
    }
    region.to = region.to.max(to);
}

fn text(quake: Option<&Quake>, regions: &[RegionRange]) -> String {
    let mut lines = vec!["【緊急地震速報（警報）】".to_owned()];
    if let Some(quake) = quake {
        let hypocenter = &quake.hypocenter;
        if !hypocenter.name.trim().is_empty() {
            lines.push(format!("震央地名：{}", hypocenter.name.trim()));
        }
        if let Some(magnitude) = hypocenter.magnitude.filter(|m| *m >= 0.0) {
            lines.push(format!("マグニチュード：{magnitude:.1}"));
        }
        if let Some(depth) = hypocenter.depth.filter(|d| *d >= 0.0) {
            lines.push(format!("深さ：{depth:.0}km"));
        }
        if !quake.origin_time.is_empty() {
            lines.push(format!("地震発生時刻：{}", quake.origin_time));
        }
    }
    if !regions.is_empty() {
        lines.push("予測震度：".to_owned());
    }
    lines.extend(
        regions
            .iter()
            .map(|r| format!("{}：震度{}", r.name, range_text(r.from, r.to))),
    );
    lines.join("\n")
}

/// A forecast the way JMA words it: 5弱, 4～5強, 5弱程度以上.
fn range_text(from: i64, to: i64) -> String {
    match (scale_text(from), scale_text(to)) {
        (None, _) if to == OVER_CODE => "不明".to_owned(),
        (Some(low), _) if to == OVER_CODE => format!("{low}程度以上"),
        (None, None) => "不明".to_owned(),
        (None, Some(high)) => format!("{high}以下"),
        (Some(low), None) => format!("{low}以上"),
        (Some(_), Some(high)) if from == to => high.to_owned(),
        (Some(low), Some(high)) => format!("{low}～{high}"),
    }
}

/// The service's intensity code (10 is 震度1, 45 is 震度5弱, and so on) in JMA's wording; `None` means unknown.
fn scale_text(code: i64) -> Option<&'static str> {
    let level = match code {
        0 => Intensity::Zero,
        10 => Intensity::One,
        20 => Intensity::Two,
        30 => Intensity::Three,
        40 => Intensity::Four,
        45 => Intensity::FiveLower,
        50 => Intensity::FiveUpper,
        55 => Intensity::SixLower,
        60 => Intensity::SixUpper,
        70 => Intensity::Seven,
        _ => return None,
    };
    Some(level.japanese())
}

/// Maps one of the service's forecast regions to a prefecture. Most are the prefecture's name without 都, 府 or 県;
/// Hokkaido is split in four, and a few island groups have names of their own.
fn prefecture_of(name: &str) -> Option<Prefecture> {
    let name = name.trim();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| name.starts_with(prefix));
    let code = if starts(&["北海道"]) {
        1
    } else if starts(&["伊豆", "小笠原"]) {
        13
    } else if starts(&["種子島", "屋久島", "奄美"]) {
        46
    } else if starts(&["大東", "宮古", "八重山", "沖縄"]) {
        47
    } else {
        return Prefecture::all().find(|p| p.japanese().trim_end_matches(['都', '府', '県']) == name);
    };
    Prefecture::from_code(code).ok()
}

/// The service writes Japan time without a zone. An unreadable one gives `None`.
fn japan_time(text: &str) -> Option<Timestamp> {
    let civil = jiff::civil::DateTime::strptime("%Y/%m/%d %H:%M:%S", text.trim()).ok()?;
    let jst = jiff::tz::TimeZone::fixed(jiff::tz::Offset::constant(9));
    civil.to_zoned(jst).ok().map(|zoned| zoned.timestamp())
}

#[cfg(test)]
mod tests;
