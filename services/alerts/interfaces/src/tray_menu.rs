//! The tray icon's menu and tooltip, in the interface language.

use alerts_application::Language;

/// What a person can choose from the tray icon's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayChoice {
    OpenSettings,
    TestPopup,
    Exit,
}

/// One entry of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayEntry {
    pub choice: TrayChoice,
    pub label: &'static str,
}

/// The menu, in the order it shows.
pub fn tray_menu(language: Language) -> Vec<TrayEntry> {
    let labels = match language {
        Language::English => ["Open settings", "Test the pop-up", "Exit"],
        Language::Japanese => ["設定を開く", "ポップアップをテスト", "終了"],
    };
    [TrayChoice::OpenSettings, TrayChoice::TestPopup, TrayChoice::Exit]
        .into_iter()
        .zip(labels)
        .map(|(choice, label)| TrayEntry { choice, label })
        .collect()
}

/// What the icon says when the pointer rests on it.
pub const fn tray_tooltip(language: Language) -> &'static str {
    match language {
        Language::English => "Japan Disaster Alerts",
        Language::Japanese => "日本の災害アラート",
    }
}

#[cfg(test)]
mod tests;
