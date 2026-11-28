use alerts_application::Language;

use super::{TrayChoice, tray_menu, tray_tooltip};

#[test]
fn the_menu_opens_the_settings_tests_the_popup_and_exits_in_that_order() {
    let choices: Vec<TrayChoice> = tray_menu(Language::English).iter().map(|entry| entry.choice).collect();

    assert_eq!(
        choices,
        [TrayChoice::OpenSettings, TrayChoice::TestPopup, TrayChoice::Exit]
    );
}

#[test]
fn the_menu_and_tooltip_speak_the_interface_language() {
    let english: Vec<&str> = tray_menu(Language::English).iter().map(|entry| entry.label).collect();
    let japanese: Vec<&str> = tray_menu(Language::Japanese).iter().map(|entry| entry.label).collect();

    assert_eq!(english, ["Open settings", "Test the pop-up", "Exit"]);
    assert_eq!(japanese, ["設定を開く", "ポップアップをテスト", "終了"]);
    assert_eq!(
        (tray_tooltip(Language::English), tray_tooltip(Language::Japanese)),
        ("Japan Disaster Alerts", "日本の災害アラート")
    );
}
