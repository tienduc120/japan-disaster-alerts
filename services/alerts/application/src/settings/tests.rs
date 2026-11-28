use std::num::NonZeroU32;

use alerts_domain::{Intensity, Location, LocationError, Prefecture};

use super::{Language, SaveSettingsError, Settings, SettingsKeeper, SettingsProblem, SettingsStoreError, Webhook};
use crate::testing::{FakeSettingsStore, StoreBehaviour};

const SECRET: &str = "https://discord.com/api/webhooks/123/very-secret-token";

fn tokyo() -> Prefecture {
    Prefecture::from_code(13).unwrap()
}

fn with_webhook() -> Settings {
    Settings {
        webhook: SECRET.to_owned(),
        popup: false,
        ..Settings::default()
    }
}

#[test]
fn a_new_install_watches_tokyo_from_5_lower_with_the_popup_and_works_without_a_webhook() {
    let watch = Settings::default().check().unwrap();

    assert_eq!(watch.location(), Location::of([tokyo()]).unwrap());
    assert_eq!(watch.threshold(), Intensity::FiveLower);
    assert!(watch.popup());
    assert_eq!(watch.webhook(), None);
    assert_eq!(watch.heartbeat_hours(), None, "the heartbeat is off by default");
    assert_eq!(
        (Settings::default().tray_icon, Settings::default().language),
        (true, Language::English)
    );
}

#[test]
fn a_webhook_is_needed_unless_the_popup_is_on() {
    let neither = Settings {
        popup: false,
        ..Settings::default()
    };

    assert_eq!(neither.check(), Err(vec![SettingsProblem::WebhookMissing]));
    assert_eq!(
        with_webhook().check().map(|w| w.popup()),
        Ok(false),
        "the webhook alone is enough"
    );
}

#[test]
fn a_webhook_must_be_an_http_or_https_address_with_a_host() {
    for raw in [
        "discord.com/api/webhooks/1",
        "ftp://example.com/x",
        "https://",
        "https:///path",
        "https://exa mple.com/",
    ] {
        assert_eq!(Webhook::parse(raw), Err(SettingsProblem::WebhookNotHttp), "{raw:?}");
    }
    for raw in [SECRET, " http://192.168.1.10:8080/hook ", "HTTPS://Example.com"] {
        assert!(Webhook::parse(raw).is_ok(), "{raw:?}");
    }
}

#[test]
fn a_webhook_address_is_kept_trimmed_but_never_printed() {
    let webhook = Webhook::parse(&format!("  {SECRET} ")).unwrap();
    let settings = with_webhook();

    assert_eq!(webhook.as_str(), SECRET);
    assert_eq!(webhook.host(), "discord.com");
    assert!(!format!("{webhook:?}").contains("very-secret-token"), "{webhook:?}");
    assert!(!format!("{settings:?}").contains("very-secret-token"), "{settings:?}");
    let watch = settings.check().unwrap();
    assert!(!format!("{watch:?}").contains("very-secret-token"), "{watch:?}");
}

#[test]
fn the_whole_country_keeps_the_chosen_prefectures_for_later() {
    let everywhere = Settings {
        everywhere: true,
        prefectures: vec![13, 14],
        ..Settings::default()
    };

    assert_eq!(everywhere.check().map(|w| w.location()), Ok(Location::everywhere()));
}

#[test]
fn every_problem_is_reported_at_once() {
    let broken = Settings {
        webhook: "not a url".to_owned(),
        everywhere: false,
        prefectures: vec![],
        min_intensity: "8".to_owned(),
        heartbeat_hours: 169,
        ..Settings::default()
    };

    let problems = broken.check().unwrap_err();

    assert_eq!(problems.len(), 4, "{problems:?}");
    assert!(problems.contains(&SettingsProblem::WebhookNotHttp));
    assert!(problems.contains(&SettingsProblem::Location(LocationError::Empty)));
    assert!(problems.contains(&SettingsProblem::Heartbeat));
    assert!(problems.iter().any(|p| matches!(p, SettingsProblem::Intensity(_))));
}

#[test]
fn a_prefecture_number_outside_the_list_is_a_problem() {
    let settings = Settings {
        prefectures: vec![13, 48],
        ..Settings::default()
    };

    assert_eq!(
        settings.check(),
        Err(vec![SettingsProblem::Location(LocationError::Unknown {
            names: vec!["48".to_owned()]
        })])
    );
}

#[test]
fn a_heartbeat_is_a_whole_number_of_hours_up_to_a_week() {
    let weekly = Settings {
        heartbeat_hours: 168,
        ..Settings::default()
    };

    assert_eq!(
        weekly.check().unwrap().heartbeat_hours().map(NonZeroU32::get),
        Some(168)
    );
}

#[tokio::test]
async fn nothing_saved_yet_loads_the_defaults() {
    let keeper = SettingsKeeper::new(FakeSettingsStore::new(StoreBehaviour::Empty));

    let loaded = keeper.load().await;

    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded.problem.is_none());
}

#[tokio::test]
async fn saved_settings_load_as_they_were_saved() {
    let keeper = SettingsKeeper::new(FakeSettingsStore::new(StoreBehaviour::Holding(with_webhook())));

    assert_eq!(keeper.load().await.settings, with_webhook());
}

#[tokio::test]
async fn a_damaged_file_loads_the_defaults_and_says_why() {
    let keeper = SettingsKeeper::new(FakeSettingsStore::new(StoreBehaviour::Damaged));

    let loaded = keeper.load().await;

    assert_eq!(loaded.settings, Settings::default());
    assert!(matches!(loaded.problem, Some(SettingsStoreError::Damaged(_))));
}

#[tokio::test]
async fn good_settings_are_saved_and_come_back_checked() {
    let keeper = SettingsKeeper::new(FakeSettingsStore::new(StoreBehaviour::Empty));

    let watch = keeper.save(&with_webhook()).await.unwrap();

    assert_eq!(watch.webhook().map(Webhook::host), Some("discord.com"));
    assert_eq!(keeper.store.saved(), vec![with_webhook()]);
}

#[tokio::test]
async fn refused_settings_leave_the_file_as_it_was() {
    let keeper = SettingsKeeper::new(FakeSettingsStore::new(StoreBehaviour::Holding(with_webhook())));
    let cleared = Settings {
        webhook: String::new(),
        popup: false,
        ..with_webhook()
    };

    let refused = keeper.save(&cleared).await;

    assert!(matches!(refused, Err(SaveSettingsError::Invalid(ref p)) if p == &[SettingsProblem::WebhookMissing]));
    assert_eq!(keeper.store.saved(), Vec::<Settings>::new(), "nothing was written");
}

#[tokio::test]
async fn a_store_that_cannot_write_is_reported() {
    let keeper = SettingsKeeper::new(FakeSettingsStore::new(StoreBehaviour::ReadOnly));

    let failed = keeper.save(&with_webhook()).await;

    assert!(matches!(
        failed,
        Err(SaveSettingsError::Store(SettingsStoreError::Unwritable(_)))
    ));
}
