//! The settings window's state, as plain data: what each control holds, which help is open, and what the window says.
//! The window draws it, and a test reads it.

use alerts_application::{Language, Settings, SettingsProblem, region_choices};

/// A control whose `?` explains it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Help {
    Webhook,
    Strength,
    Popup,
    TrayIcon,
    Places,
    StartWithWindows,
    Heartbeat,
}

/// What the window says under its controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Saved,
    /// Every problem to fix, each in the interface language.
    Problems(Vec<String>),
    /// Saving failed for a reason the person cannot fix in the form.
    Failed(String),
}

/// How a test of the webhook or the pop-up went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestState {
    Idle,
    Testing,
    Passed,
    Failed(String),
}

/// The form's controls and what it remembers between frames.
#[derive(Debug, Clone)]
pub struct SettingsForm {
    /// The settings as the controls hold them; the prefectures are in `chosen` instead.
    pub draft: Settings,
    /// One box per prefecture, by code from 1; the chosen ones are kept while the whole country is ticked.
    pub chosen: [bool; 47],
    pub start_with_windows: bool,
    pub help: Option<Help>,
    pub notice: Option<Notice>,
    pub webhook_test: TestState,
    pub popup_test: TestState,
    saved: Settings,
    saved_start: bool,
}

impl SettingsForm {
    pub fn new(settings: Settings, start_with_windows: bool) -> Self {
        let mut chosen = [false; 47];
        for code in &settings.prefectures {
            if let Some(index) = usize::from(*code).checked_sub(1)
                && let Some(chosen) = chosen.get_mut(index)
            {
                *chosen = true;
            }
        }
        Self {
            draft: settings.clone(),
            chosen,
            start_with_windows,
            help: None,
            notice: None,
            webhook_test: TestState::Idle,
            popup_test: TestState::Idle,
            saved: settings,
            saved_start: start_with_windows,
        }
    }

    /// The settings the controls hold now.
    pub fn settings(&self) -> Settings {
        Settings {
            webhook: self.draft.webhook.trim().to_owned(),
            prefectures: (1_u8..)
                .zip(self.chosen)
                .filter(|(_, chosen)| *chosen)
                .map(|(code, _)| code)
                .collect(),
            ..self.draft.clone()
        }
    }

    pub const fn language(&self) -> Language {
        self.draft.language
    }

    /// Whether anything differs from what was saved, so Save is offered only then.
    pub fn has_changes(&self) -> bool {
        self.settings() != self.saved || self.start_with_windows != self.saved_start
    }

    /// The controls' settings were saved.
    pub fn mark_saved(&mut self) {
        self.saved = self.settings();
        self.saved_start = self.start_with_windows;
        self.notice = Some(Notice::Saved);
    }

    /// The controls' settings were refused, for these problems; Save stays offered, so the same values can be tried
    /// again.
    pub fn refuse(&mut self, problems: &[SettingsProblem]) {
        let texts = problems
            .iter()
            .map(|problem| problem_text(problem, self.language()))
            .collect();
        self.notice = Some(Notice::Problems(texts));
    }

    /// Opens a control's help, or closes it when it is open.
    pub fn toggle_help(&mut self, help: Help) {
        self.help = if self.help == Some(help) { None } else { Some(help) };
    }

    /// The chosen places in a few words, for the folded "Where are you?" line.
    pub fn place_summary(&self) -> String {
        let japanese = self.language() == Language::Japanese;
        if self.draft.everywhere {
            return if japanese { "日本全国" } else { "Whole Japan" }.to_owned();
        }
        let names: Vec<&str> = region_choices()
            .into_iter()
            .flat_map(|region| region.prefectures)
            .filter(|prefecture| {
                self.chosen
                    .get(usize::from(prefecture.code) - 1)
                    .copied()
                    .unwrap_or(false)
            })
            .map(|prefecture| {
                if japanese {
                    prefecture.japanese
                } else {
                    prefecture.english
                }
            })
            .collect();
        match (names.is_empty(), japanese) {
            (true, true) => "未選択".to_owned(),
            (true, false) => "none chosen".to_owned(),
            (false, true) => names.join("、"),
            (false, false) => names.join(", "),
        }
    }
}

/// A problem in the interface language.
pub fn problem_text(problem: &SettingsProblem, language: Language) -> String {
    let (english, japanese) = match problem {
        SettingsProblem::WebhookMissing => (
            "A webhook address is needed, unless the pop-up is on.",
            "ポップアップがオフの場合は、Webhookのアドレスが必要です。",
        ),
        SettingsProblem::WebhookNotHttp => (
            "The webhook address must start with https:// or http://.",
            "Webhookのアドレスは https:// か http:// で始まる必要があります。",
        ),
        SettingsProblem::Location(_) => (
            "Choose at least one prefecture, or Whole Japan.",
            "都道府県を1つ以上、または日本全国を選んでください。",
        ),
        SettingsProblem::Intensity(_) => ("Choose an earthquake strength.", "震度を選んでください。"),
        SettingsProblem::Heartbeat => (
            "The heartbeat must be from 0 (off) to 168 hours.",
            "動作確認の間隔は0（オフ）から168時間までです。",
        ),
    };
    match language {
        Language::English => english,
        Language::Japanese => japanese,
    }
    .to_owned()
}

#[cfg(test)]
mod tests;
