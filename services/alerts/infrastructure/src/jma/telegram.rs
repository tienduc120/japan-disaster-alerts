//! How one JMA telegram becomes an alert. The type code in the file name picks the decoder; a drill or test is never
//! relayed; a tsunami warning goes to every prefecture; and an unreadable telegram of any kind but an earthquake still
//! goes out, from JMA's own feed summary.

use alerts_domain::{Alert, AlertError, AlertId, AlertKind, Area, Intensity, IntensityError, Prefecture};
use jiff::{SignedDuration, Timestamp};

use super::Entry;
use super::xml::{Visitor, XmlError, walk};

/// Telegram type codes, as they appear in file names.
const FLASH: &str = "VXSE51"; // seismic intensity flash report
const QUAKE: &str = "VXSE53"; // earthquake and seismic intensity report
const TSUNAMI: &str = "VTSE41"; // tsunami warning, advisory, forecast
const ERUPTION_FLASH: &str = "VFVO56"; // eruption flash report
const ERUPTION_WARNING: &str = "VFVO50"; // eruption warning and forecast
const WEATHER_WARNING: &str = "VPWW53"; // weather warnings and advisories for a prefecture

/// `Control/Status` values that mark a telegram as not real. Only these are refused, so a change in how JMA writes
/// the normal status can never silence a real alert.
const DRILL: &str = "訓練";
const TEST: &str = "試験";

const SPECIAL_WARNING: &str = "特別警報";
const RESIDENTIAL_ERUPTION: &str = "噴火警報（居住地域）";
const TOWN_CODE_TYPE: &str = "市町村";
/// Tsunami kind codes: 51 a warning, 52 a major warning, 53 a major warning in the per-area listing.
const TSUNAMI_WARNING: &str = "51";
const TSUNAMI_MAJOR: &str = "52";
const TSUNAMI_MAJOR_LISTED: &str = "53";
/// How long after JMA published it a telegram must reach us to be marked late.
const LATE_AFTER: SignedDuration = SignedDuration::from_mins(10);

/// What a telegram turned out to be.
#[derive(Debug)]
pub enum Decoded {
    Relay(Alert),
    /// A drill, a tsunami advisory, or a crater-only eruption warning: not for a resident's phone, and not an error.
    Skip,
    /// Unreadable, but of a kind that must not be lost, so the alert carries JMA's feed summary; log the error.
    RelayDespite(Alert, TelegramError),
    /// Unreadable and never guessed, such as an earthquake.
    Refused(TelegramError),
}

#[derive(Debug, thiserror::Error)]
pub enum TelegramError {
    #[error("telegram {name} is not a type this program relays")]
    NotRelayed { name: String },
    #[error("telegram {name} could not be read")]
    Unreadable {
        name: String,
        #[source]
        source: XmlError,
    },
    #[error("prefecture code {code:?} is not 1 to 47")]
    BadPrefecture { code: String },
    #[error("the intensity for {prefecture} could not be read")]
    BadIntensity {
        prefecture: String,
        #[source]
        source: IntensityError,
    },
    #[error("telegram {name} has nothing to relay")]
    Empty {
        name: String,
        #[source]
        source: AlertError,
    },
}

/// Whether a telegram is worth downloading, from its file name's type code and, for weather warnings, JMA's own
/// summary, so the many telegrams nobody wants cost nothing.
pub fn wanted(entry: &Entry) -> bool {
    match entry.type_code() {
        Some(FLASH | QUAKE | TSUNAMI | ERUPTION_FLASH | ERUPTION_WARNING) => true,
        // Ordinary warnings and advisories fill the feed all day; special warnings name themselves.
        Some(WEATHER_WARNING) => entry.content().contains(SPECIAL_WARNING),
        _ => false,
    }
}

/// Turns a downloaded telegram into an alert. `received` is the issue time of last resort, when neither the telegram
/// nor the feed gives one.
pub fn decode(entry: &Entry, data: &[u8], received: Timestamp) -> Decoded {
    let name = entry.name().unwrap_or_default().to_owned();
    if !wanted(entry) {
        return Decoded::Refused(TelegramError::NotRelayed { name });
    }
    let mut fields = Fields::default();
    if let Err(source) = walk(data, &mut fields) {
        return unreadable(entry, received, TelegramError::Unreadable { name, source });
    }
    if matches!(fields.status.trim(), DRILL | TEST) {
        return Decoded::Skip;
    }
    let issued = issued(&fields, entry, received);
    let built = match entry.type_code() {
        Some(FLASH | QUAKE) => earthquake(&fields),
        Some(TSUNAMI) => Ok(tsunami(&fields)),
        Some(ERUPTION_FLASH | ERUPTION_WARNING) => Ok(volcano(&fields, entry.type_code() == Some(ERUPTION_WARNING))),
        _ => Ok(Some((
            AlertKind::SpecialWarning,
            warning_areas(entry),
            entry.content().to_owned(),
        ))),
    };
    match built {
        Ok(Some((kind, areas, text))) => match make(&name, kind, issued, areas, text, is_late(entry, received)) {
            Ok(alert) => Decoded::Relay(alert),
            Err(error) => Decoded::Refused(error),
        },
        Ok(None) => Decoded::Skip,
        Err(error) => Decoded::Refused(error),
    }
}

type Built = Option<(AlertKind, Vec<Area>, String)>;

/// Keeps a warning from being lost to a telegram format we cannot read, by relaying JMA's own summary. An
/// earthquake is never guessed.
fn unreadable(entry: &Entry, received: Timestamp, cause: TelegramError) -> Decoded {
    let (kind, areas) = match entry.type_code() {
        Some(TSUNAMI) => (AlertKind::Tsunami, every_prefecture()),
        Some(ERUPTION_FLASH | ERUPTION_WARNING) => (AlertKind::Volcano, every_prefecture()),
        Some(WEATHER_WARNING) => (AlertKind::SpecialWarning, warning_areas(entry)),
        _ => return Decoded::Refused(cause),
    };
    let name = entry.name().unwrap_or_default();
    let issued = entry.updated().unwrap_or(received);
    match make(
        name,
        kind,
        issued,
        areas,
        entry.content().to_owned(),
        is_late(entry, received),
    ) {
        Ok(alert) => Decoded::RelayDespite(alert, cause),
        Err(_) => Decoded::Refused(cause),
    }
}

fn make(
    name: &str,
    kind: AlertKind,
    issued: Timestamp,
    areas: Vec<Area>,
    text: String,
    late: bool,
) -> Result<Alert, TelegramError> {
    let id = AlertId::new(name).map_err(|source| TelegramError::Empty {
        name: name.to_owned(),
        source,
    })?;
    Alert::new(id, kind, issued, areas, text, late).map_err(|source| TelegramError::Empty {
        name: name.to_owned(),
        source,
    })
}

/// Late when it reached us more than ten minutes after JMA published it, such as one found after a restart or a sleep.
fn is_late(entry: &Entry, received: Timestamp) -> bool {
    entry
        .updated()
        .is_some_and(|published| received.duration_since(published) > LATE_AFTER)
}

fn issued(fields: &Fields, entry: &Entry, received: Timestamp) -> Timestamp {
    [&fields.report_time, &fields.control_time]
        .into_iter()
        .find_map(|raw| raw.trim().parse().ok())
        .or_else(|| entry.updated())
        .unwrap_or(received)
}

/// JMA's own wording and fields, in the order a person wants them, and the per-prefecture intensities the filter
/// needs.
fn earthquake(fields: &Fields) -> Result<Built, TelegramError> {
    let mut lines = vec![fields.headline()];
    if let Some(name) = non_empty(&fields.epicentre) {
        lines.push(format!("震央地名：{name}"));
    }
    lines.extend(
        [&fields.coordinate, &fields.magnitude]
            .into_iter()
            .filter_map(|field| non_empty(field))
            .map(str::to_owned),
    );
    if let Ok(highest) = Intensity::parse(&fields.max_intensity) {
        lines.push(format!("最大震度：{}", highest.japanese()));
    }
    let mut areas = Vec::new();
    for pref in &fields.prefectures {
        let prefecture = whole_prefecture(&pref.code)?;
        let level = Intensity::parse(&pref.max_intensity).map_err(|source| TelegramError::BadIntensity {
            prefecture: pref.name.trim().to_owned(),
            source,
        })?;
        areas.push(Area::with_intensity(prefecture, level));
        lines.push(format!("{}：震度{}", pref.name.trim(), level.japanese()));
    }
    if let Some(comment) = non_empty(&fields.comment) {
        lines.push(comment.to_owned());
    }
    Ok(Some((AlertKind::EarthquakeReport, areas, lines.join("\n"))))
}

/// Warnings and major warnings, not advisories, as a resident's phone does. The forecast zones are coastal strips,
/// not prefectures, so the alert goes to every location: rare, and a miss costs far more than an extra.
fn tsunami(fields: &Fields) -> Built {
    let warned = fields
        .headline_items
        .iter()
        .any(|item| matches!(item.kind_code.trim(), TSUNAMI_WARNING | TSUNAMI_MAJOR))
        || fields
            .forecast_codes
            .iter()
            .any(|code| matches!(code.trim(), TSUNAMI_WARNING | TSUNAMI_MAJOR | TSUNAMI_MAJOR_LISTED));
    if !warned {
        return None;
    }
    let mut lines = vec![fields.headline()];
    for item in &fields.headline_items {
        let names: Vec<&str> = item.areas.iter().filter_map(|(name, _)| non_empty(name)).collect();
        if !names.is_empty() {
            lines.push(format!("{}：{}", item.kind_name.trim(), names.join("、")));
        }
    }
    Some((AlertKind::Tsunami, every_prefecture(), lines.join("\n")))
}

/// Eruption flash reports, and eruption warnings for residential areas. The prefectures come from the affected
/// towns' codes, whose first two digits are the prefecture.
fn volcano(fields: &Fields, is_warning: bool) -> Built {
    if is_warning && !fields.title.contains(RESIDENTIAL_ERUPTION) {
        return None;
    }
    let mut areas: Vec<Area> = Vec::new();
    let towns = fields
        .volcano_items
        .iter()
        .filter(|item| item.code_type.contains(TOWN_CODE_TYPE));
    for (_, code) in towns.flat_map(|item| &item.areas) {
        if let Some(prefecture) = leading_prefecture(code)
            && !areas.iter().any(|area| area.prefecture() == prefecture)
        {
            areas.push(Area::new(prefecture));
        }
    }
    if areas.is_empty() {
        areas = every_prefecture();
    }
    let mut lines = vec![fields.headline()];
    if let Some(activity) = non_empty(&fields.activity) {
        lines.push(activity.to_owned());
    }
    Some((AlertKind::Volcano, areas, lines.join("\n")))
}

/// The prefecture from the file name's forecast area code; when it cannot be read the warning goes everywhere.
fn warning_areas(entry: &Entry) -> Vec<Area> {
    entry
        .area_code()
        .and_then(leading_prefecture)
        .map_or_else(every_prefecture, |p| vec![Area::new(p)])
}

fn every_prefecture() -> Vec<Area> {
    Prefecture::all().map(Area::new).collect()
}

/// A whole code such as `13`.
fn whole_prefecture(code: &str) -> Result<Prefecture, TelegramError> {
    code.trim()
        .parse::<u8>()
        .ok()
        .and_then(|number| Prefecture::from_code(number).ok())
        .ok_or_else(|| TelegramError::BadPrefecture { code: code.to_owned() })
}

/// The first two digits of a longer code, as in a town code or a forecast area code.
fn leading_prefecture(code: &str) -> Option<Prefecture> {
    let digits = code.trim().get(..2)?;
    whole_prefecture(digits).ok()
}

fn non_empty(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty()).then_some(text)
}

/// The few fields of a telegram this program reads, by their path under `Report`.
#[derive(Debug, Default)]
struct Fields {
    status: String,
    control_time: String,
    title: String,
    report_time: String,
    headline_text: String,
    headline_items: Vec<Item>,
    epicentre: String,
    coordinate: String,
    magnitude: String,
    max_intensity: String,
    prefectures: Vec<Pref>,
    comment: String,
    forecast_codes: Vec<String>,
    volcano_items: Vec<Item>,
    activity: String,
}

#[derive(Debug, Default)]
struct Item {
    kind_name: String,
    kind_code: String,
    code_type: String,
    /// Each area's name and code.
    areas: Vec<(String, String)>,
}

#[derive(Debug, Default)]
struct Pref {
    name: String,
    code: String,
    max_intensity: String,
}

impl Fields {
    /// JMA's title in brackets followed by its headline, the same shape as the feed's own summaries.
    fn headline(&self) -> String {
        let (title, text) = (self.title.trim(), self.headline_text.trim());
        if title.is_empty() {
            text.to_owned()
        } else {
            format!("【{title}】{text}")
        }
    }
}

const HEADLINE_ITEM: &str = "Report/Head/Headline/Information/Item";
const VOLCANO_ITEM: &str = "Report/Body/VolcanoInfo/Item";
const PREF: &str = "Report/Body/Intensity/Observation/Pref";

impl Visitor for Fields {
    fn start(&mut self, path: &str, attributes: &[(String, String)]) {
        let attribute = |wanted: &str| {
            attributes
                .iter()
                .find(|(name, _)| name == wanted)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        match path {
            HEADLINE_ITEM => self.headline_items.push(Item::default()),
            VOLCANO_ITEM => self.volcano_items.push(Item::default()),
            PREF => self.prefectures.push(Pref::default()),
            "Report/Head/Headline/Information/Item/Areas/Area" => {
                if let Some(item) = self.headline_items.last_mut() {
                    item.areas.push((String::new(), String::new()));
                }
            }
            "Report/Body/VolcanoInfo/Item/Areas" => {
                if let Some(item) = self.volcano_items.last_mut() {
                    item.code_type = attribute("codeType");
                }
            }
            "Report/Body/VolcanoInfo/Item/Areas/Area" => {
                if let Some(item) = self.volcano_items.last_mut() {
                    item.areas.push((String::new(), String::new()));
                }
            }
            "Report/Body/Earthquake/Hypocenter/Area/Coordinate" => self.coordinate = attribute("description"),
            "Report/Body/Earthquake/Magnitude" => self.magnitude = attribute("description"),
            _ => {}
        }
    }

    fn text(&mut self, path: &str, text: &str) {
        let field = match path {
            "Report/Control/Status" => &mut self.status,
            "Report/Control/DateTime" => &mut self.control_time,
            "Report/Head/Title" => &mut self.title,
            "Report/Head/ReportDateTime" => &mut self.report_time,
            "Report/Head/Headline/Text" => &mut self.headline_text,
            "Report/Body/Earthquake/Hypocenter/Area/Name" => &mut self.epicentre,
            "Report/Body/Intensity/Observation/MaxInt" => &mut self.max_intensity,
            "Report/Body/Comments/ForecastComment/Text" => &mut self.comment,
            "Report/Body/VolcanoInfoContent/VolcanoActivity" => &mut self.activity,
            "Report/Body/Tsunami/Forecast/Item/Category/Kind/Code" => {
                self.forecast_codes.push(text.to_owned());
                return;
            }
            _ => match self.list_field(path) {
                Some(field) => field,
                None => return,
            },
        };
        text.clone_into(field);
    }
}

impl Fields {
    /// A field of the item, area, or prefecture that is open now.
    fn list_field(&mut self, path: &str) -> Option<&mut String> {
        if let Some(rest) = path.strip_prefix(HEADLINE_ITEM) {
            return item_field(self.headline_items.last_mut()?, rest);
        }
        if let Some(rest) = path.strip_prefix(VOLCANO_ITEM) {
            return item_field(self.volcano_items.last_mut()?, rest);
        }
        let pref = self.prefectures.last_mut()?;
        match path.strip_prefix(PREF)? {
            "/Name" => Some(&mut pref.name),
            "/Code" => Some(&mut pref.code),
            "/MaxInt" => Some(&mut pref.max_intensity),
            _ => None,
        }
    }
}

fn item_field<'a>(item: &'a mut Item, rest: &str) -> Option<&'a mut String> {
    match rest {
        "/Kind/Name" => Some(&mut item.kind_name),
        "/Kind/Code" => Some(&mut item.kind_code),
        "/Areas/Area/Name" => item.areas.last_mut().map(|(name, _)| name),
        "/Areas/Area/Code" => item.areas.last_mut().map(|(_, code)| code),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
