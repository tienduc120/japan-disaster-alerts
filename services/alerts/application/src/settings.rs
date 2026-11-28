use std::error::Error;
use std::fmt;
use std::num::NonZeroU32;

use alerts_domain::{Intensity, IntensityError, Location, LocationError, Prefecture};

/// The longest heartbeat, a week.
pub const MAX_HEARTBEAT_HOURS: u32 = 168;

/// The language of the settings window and the tray menu. Alert text is JMA's, whatever this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    English,
    Japanese,
}

/// What the settings window shows and the settings file keeps, before it is checked. The webhook address is a
/// secret, so `Debug` leaves it out.
#[derive(Clone, PartialEq, Eq)]
pub struct Settings {
    pub webhook: String,
    /// The whole country. The chosen prefectures are kept while it is on, so turning it off brings them back.
    pub everywhere: bool,
    pub prefectures: Vec<u8>,
    pub min_intensity: String,
    pub popup: bool,
    pub tray_icon: bool,
    /// Zero is off.
    pub heartbeat_hours: u32,
    pub language: Language,
}

impl Default for Settings {
    /// A new install: Tokyo, earthquake reports from 5-, and the pop-up on, so it works before a webhook is set.
    fn default() -> Self {
        Self {
            webhook: String::new(),
            everywhere: false,
            prefectures: vec![13],
            min_intensity: Intensity::FiveLower.as_str().to_owned(),
            popup: true,
            tray_icon: true,
            heartbeat_hours: 0,
            language: Language::English,
        }
    }
}

impl fmt::Debug for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field(
                "webhook",
                &if self.webhook.trim().is_empty() {
                    "<none>"
                } else {
                    "<set>"
                },
            )
            .field("everywhere", &self.everywhere)
            .field("prefectures", &self.prefectures)
            .field("min_intensity", &self.min_intensity)
            .field("popup", &self.popup)
            .field("tray_icon", &self.tray_icon)
            .field("heartbeat_hours", &self.heartbeat_hours)
            .field("language", &self.language)
            .finish()
    }
}

/// One thing wrong with the settings, said so a person can fix it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsProblem {
    #[error("a webhook address is needed, unless the pop-up is on")]
    WebhookMissing,
    #[error("the webhook address must start with https:// or http://")]
    WebhookNotHttp,
    #[error(transparent)]
    Location(#[from] LocationError),
    #[error(transparent)]
    Intensity(#[from] IntensityError),
    #[error("the heartbeat must be from 0 (off) to 168 hours")]
    Heartbeat,
}

/// A webhook address: an http or https URL with a host. Its path holds the token that lets anyone post to the
/// channel, so `Debug` shows the host only.
#[derive(Clone, PartialEq, Eq)]
pub struct Webhook(String);

impl Webhook {
    pub fn parse(raw: &str) -> Result<Self, SettingsProblem> {
        let address = raw.trim();
        let valid = after_scheme(address).is_some_and(|rest| !host_of(rest).is_empty())
            && !address.chars().any(char::is_whitespace);
        if valid {
            Ok(Self(address.to_owned()))
        } else {
            Err(SettingsProblem::WebhookNotHttp)
        }
    }

    /// The whole address, for the adapter that posts to it and for nothing else.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn host(&self) -> &str {
        after_scheme(&self.0).map(host_of).unwrap_or_default()
    }
}

/// What follows `https://` or `http://`, in any case.
fn after_scheme(address: &str) -> Option<&str> {
    ["https://", "http://"].into_iter().find_map(|scheme| {
        let head = address.get(..scheme.len())?;
        head.eq_ignore_ascii_case(scheme)
            .then(|| address.get(scheme.len()..))
            .flatten()
    })
}

/// The host: up to the port, path, query, or fragment.
fn host_of(rest: &str) -> &str {
    let end = rest.find([':', '/', '?', '#']).unwrap_or(rest.len());
    rest.get(..end).unwrap_or_default()
}

impl fmt::Debug for Webhook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Webhook").field(&self.host()).finish()
    }
}

/// The settings once checked: what the program watches with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watch {
    location: Location,
    threshold: Intensity,
    webhook: Option<Webhook>,
    popup: bool,
    heartbeat_hours: Option<NonZeroU32>,
}

impl Watch {
    pub const fn location(&self) -> Location {
        self.location
    }

    pub const fn threshold(&self) -> Intensity {
        self.threshold
    }

    pub const fn webhook(&self) -> Option<&Webhook> {
        self.webhook.as_ref()
    }

    pub const fn popup(&self) -> bool {
        self.popup
    }

    pub const fn heartbeat_hours(&self) -> Option<NonZeroU32> {
        self.heartbeat_hours
    }
}

impl Settings {
    /// Every problem at once, so the window can show them all.
    pub fn check(&self) -> Result<Watch, Vec<SettingsProblem>> {
        let mut problems = Vec::new();
        let webhook = match self.webhook.trim() {
            "" if self.popup => None,
            "" => {
                problems.push(SettingsProblem::WebhookMissing);
                None
            }
            raw => Webhook::parse(raw).map_err(|problem| problems.push(problem)).ok(),
        };
        let location = self.location().map_err(|problem| problems.push(problem.into())).ok();
        let threshold = Intensity::parse(&self.min_intensity)
            .map_err(|problem| problems.push(problem.into()))
            .ok();
        if self.heartbeat_hours > MAX_HEARTBEAT_HOURS {
            problems.push(SettingsProblem::Heartbeat);
        }
        match (location, threshold) {
            (Some(location), Some(threshold)) if problems.is_empty() => Ok(Watch {
                location,
                threshold,
                webhook,
                popup: self.popup,
                heartbeat_hours: NonZeroU32::new(self.heartbeat_hours),
            }),
            _ => Err(problems),
        }
    }

    fn location(&self) -> Result<Location, LocationError> {
        if self.everywhere {
            return Ok(Location::everywhere());
        }
        let mut chosen = Vec::new();
        let mut unknown = Vec::new();
        for &code in &self.prefectures {
            match Prefecture::from_code(code) {
                Ok(prefecture) => chosen.push(prefecture),
                Err(_) => unknown.push(code.to_string()),
            }
        }
        if !unknown.is_empty() {
            return Err(LocationError::Unknown { names: unknown });
        }
        Location::of(chosen)
    }
}

/// Where the settings are kept.
pub trait SettingsStore: Send + Sync {
    /// `None` when nothing was saved yet.
    fn load(&self) -> impl Future<Output = Result<Option<Settings>, SettingsStoreError>> + Send;
    fn save(&self, settings: &Settings) -> impl Future<Output = Result<(), SettingsStoreError>> + Send;
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsStoreError {
    #[error("the settings file could not be read")]
    Unreadable(#[source] Box<dyn Error + Send + Sync>),
    #[error("the settings file is damaged")]
    Damaged(#[source] Box<dyn Error + Send + Sync>),
    #[error("the settings could not be saved")]
    Unwritable(#[source] Box<dyn Error + Send + Sync>),
}

/// The settings as loaded: usable values, and why the saved ones were not used, if they were not.
#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    /// Set when a settings file exists but could not be used: the defaults are shown, and saving replaces it.
    pub problem: Option<SettingsStoreError>,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveSettingsError {
    #[error("the settings have problems to fix")]
    Invalid(Vec<SettingsProblem>),
    #[error(transparent)]
    Store(#[from] SettingsStoreError),
}

/// Loads the settings, and saves only settings that pass the check, so a refused save leaves the file as it was.
#[derive(Debug)]
pub struct SettingsKeeper<S> {
    store: S,
}

impl<S: SettingsStore> SettingsKeeper<S> {
    pub const fn new(store: S) -> Self {
        Self { store }
    }

    pub async fn load(&self) -> Loaded {
        match self.store.load().await {
            Ok(saved) => Loaded {
                settings: saved.unwrap_or_default(),
                problem: None,
            },
            Err(problem) => {
                tracing::warn!(error = %problem, "the saved settings are not used");
                Loaded {
                    settings: Settings::default(),
                    problem: Some(problem),
                }
            }
        }
    }

    pub async fn save(&self, settings: &Settings) -> Result<Watch, SaveSettingsError> {
        let watch = settings.check().map_err(SaveSettingsError::Invalid)?;
        self.store.save(settings).await?;
        Ok(watch)
    }
}

#[cfg(test)]
mod tests;
