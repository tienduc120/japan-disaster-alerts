use alerts_application::{Language, Settings, SettingsProblem};

use super::{Help, Notice, SettingsForm, problem_text};

fn saved() -> Settings {
    Settings {
        webhook: "https://discord.com/api/webhooks/1/x".to_owned(),
        everywhere: false,
        prefectures: vec![13, 14],
        min_intensity: "5+".to_owned(),
        popup: true,
        tray_icon: true,
        heartbeat_hours: 24,
        language: Language::English,
    }
}

#[test]
fn the_form_shows_the_saved_settings_and_gives_them_back() {
    let form = SettingsForm::new(saved(), true);

    assert_eq!(form.settings(), saved());
    assert!(form.start_with_windows);
    assert_eq!(
        (form.chosen[12], form.chosen[13], form.chosen[0]),
        (true, true, false),
        "Tokyo and Kanagawa"
    );
}

#[test]
fn save_is_offered_only_after_a_change_and_not_again_once_saved() {
    let mut form = SettingsForm::new(saved(), false);
    let untouched = form.has_changes();

    form.draft.popup = false;
    let changed = form.has_changes();
    form.mark_saved();

    assert_eq!((untouched, changed, form.has_changes()), (false, true, false));
    assert_eq!(form.notice, Some(Notice::Saved));
}

#[test]
fn starting_with_windows_counts_as_a_change_too() {
    let mut form = SettingsForm::new(saved(), false);

    form.start_with_windows = true;

    assert!(form.has_changes());
}

#[test]
fn a_refused_save_lists_every_problem_and_keeps_save_offered() {
    let mut form = SettingsForm::new(saved(), false);
    form.draft.webhook.clear();
    form.draft.popup = false;

    form.refuse(&[SettingsProblem::WebhookMissing, SettingsProblem::Heartbeat]);

    assert_eq!(
        form.notice,
        Some(Notice::Problems(vec![
            "A webhook address is needed, unless the pop-up is on.".to_owned(),
            "The heartbeat must be from 0 (off) to 168 hours.".to_owned(),
        ]))
    );
    assert!(form.has_changes(), "the same values can be tried again");
}

#[test]
fn problems_speak_the_interface_language() {
    assert_eq!(
        problem_text(&SettingsProblem::WebhookNotHttp, Language::English),
        "The webhook address must start with https:// or http://."
    );
    assert_eq!(
        problem_text(&SettingsProblem::WebhookNotHttp, Language::Japanese),
        "Webhookのアドレスは https:// か http:// で始まる必要があります。"
    );
}

#[test]
fn a_help_opens_and_closes_and_only_one_is_open() {
    let mut form = SettingsForm::new(saved(), false);

    form.toggle_help(Help::Webhook);
    let webhook = form.help;
    form.toggle_help(Help::Popup);
    let popup = form.help;
    form.toggle_help(Help::Popup);

    assert_eq!(
        (webhook, popup, form.help),
        (Some(Help::Webhook), Some(Help::Popup), None)
    );
}

#[test]
fn the_places_line_says_where_in_a_few_words() {
    let mut form = SettingsForm::new(saved(), false);
    let english = form.place_summary();
    form.draft.language = Language::Japanese;
    let japanese = form.place_summary();
    form.draft.everywhere = true;
    let everywhere = form.place_summary();
    form.draft.everywhere = false;
    form.chosen = [false; 47];
    form.draft.language = Language::English;

    assert_eq!(english, "Tokyo, Kanagawa");
    assert_eq!(japanese, "東京都、神奈川県");
    assert_eq!(everywhere, "日本全国");
    assert_eq!(form.place_summary(), "none chosen");
}
