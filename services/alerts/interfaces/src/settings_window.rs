//! Draws the settings window: the daily controls in rows, each with a `?`, then sections that fold, then the buttons.
//! Drawing changes the form and returns what the person asked for; the desktop root carries it out.

use alerts_application::{Activity, Health, Language, Outcome, Snapshot, region_choices, strength_choices};
use egui::{Align, Color32, Layout, RichText, Ui};
use jiff::tz::{Offset, TimeZone};

use crate::{Help, Notice, SettingsForm, TestState, Texts, texts};

const GREEN: Color32 = Color32::from_rgb(0x2e, 0xa0, 0x43);
const RED: Color32 = Color32::from_rgb(0xd0, 0x3b, 0x3b);
const GREY: Color32 = Color32::from_rgb(0x88, 0x88, 0x88);
const WEBHOOK_WIDTH: f32 = 240.0;
const BUTTON_ROW: f32 = 44.0;

/// What the person asked for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Save,
    TestWebhook,
    TestPopup,
    Exit,
    Close,
    OpenSource,
}

/// The window: its form, the program's last status, and the version it shows.
#[derive(Debug)]
pub struct SettingsWindow {
    pub form: SettingsForm,
    snapshot: Option<Snapshot>,
    version: &'static str,
}

impl SettingsWindow {
    pub const fn new(form: SettingsForm, version: &'static str) -> Self {
        Self {
            form,
            snapshot: None,
            version,
        }
    }

    pub fn show_status(&mut self, snapshot: Option<Snapshot>) {
        self.snapshot = snapshot;
    }

    /// The window's title in its language.
    pub const fn title(&self) -> &'static str {
        texts(self.form.language()).title
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Vec<WindowAction> {
        let mut actions = Vec::new();
        let t = texts(self.form.language());
        let height = (ui.available_height() - BUTTON_ROW).max(0.0);
        egui::ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.header(ui, t);
                self.rows(ui, t, &mut actions);
                self.help(ui, t);
                self.places(ui, t);
                self.system(ui, t);
                self.recent(ui, t);
                self.about(ui, t, &mut actions);
                self.notice(ui, t);
            });
        ui.separator();
        self.buttons(ui, t, &mut actions);
        actions
    }

    fn header(&self, ui: &mut Ui, t: &Texts) {
        ui.heading(format!("{}  {}", t.title, self.version));
        let Some(snapshot) = &self.snapshot else { return };
        if !snapshot.watching {
            ui.colored_label(RED, t.not_watching);
            return;
        }
        for source in &snapshot.sources {
            ui.horizontal(|ui| {
                ui.colored_label(light(source.health), "●");
                ui.label(&source.text);
            });
        }
    }

    fn rows(&mut self, ui: &mut Ui, t: &Texts, actions: &mut Vec<WindowAction>) {
        egui::Grid::new("rows")
            .num_columns(3)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label(t.webhook);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.form.draft.webhook).desired_width(WEBHOOK_WIDTH));
                    test_button(ui, t, &self.form.webhook_test, WindowAction::TestWebhook, actions);
                });
                help_button(ui, &mut self.form, Help::Webhook);
                ui.end_row();

                ui.label(t.strength);
                strength_box(ui, t, &mut self.form.draft.min_intensity, self.form.draft.language);
                help_button(ui, &mut self.form, Help::Strength);
                ui.end_row();

                ui.label("");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.form.draft.popup, t.popup);
                    test_button(ui, t, &self.form.popup_test, WindowAction::TestPopup, actions);
                });
                help_button(ui, &mut self.form, Help::Popup);
                ui.end_row();

                ui.label("");
                ui.checkbox(&mut self.form.draft.tray_icon, t.tray_icon);
                help_button(ui, &mut self.form, Help::TrayIcon);
                ui.end_row();
            });
        for (label, state) in [(t.webhook, &self.form.webhook_test), (t.popup, &self.form.popup_test)] {
            test_result(ui, t, label, state);
        }
    }

    fn help(&self, ui: &mut Ui, t: &Texts) {
        let Some(help) = self.form.help else { return };
        let text = match help {
            Help::Webhook => t.help_webhook,
            Help::Strength => t.help_strength,
            Help::Popup => t.help_popup,
            Help::TrayIcon => t.help_tray,
            Help::Places => t.help_places,
            Help::StartWithWindows => t.help_start,
            Help::Heartbeat => t.help_heartbeat,
        };
        egui::Frame::group(ui.style()).show(ui, |ui| ui.label(RichText::new(text).weak()));
    }

    fn places(&mut self, ui: &mut Ui, t: &Texts) {
        let title = format!("{}: {}", t.places, self.form.place_summary());
        egui::CollapsingHeader::new(title).id_salt("places").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.form.draft.everywhere, t.whole_japan);
                help_button(ui, &mut self.form, Help::Places);
            });
            for region in region_choices() {
                region_section(ui, &mut self.form, &region);
            }
        });
    }

    fn system(&mut self, ui: &mut Ui, t: &Texts) {
        egui::CollapsingHeader::new(t.system).id_salt("system").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.form.start_with_windows, t.start_with_windows);
                help_button(ui, &mut self.form, Help::StartWithWindows);
            });
            ui.horizontal(|ui| {
                ui.label(t.heartbeat);
                ui.add(egui::DragValue::new(&mut self.form.draft.heartbeat_hours).range(0..=168));
                help_button(ui, &mut self.form, Help::Heartbeat);
            });
            ui.horizontal(|ui| {
                ui.label(t.interface);
                ui.radio_value(&mut self.form.draft.language, Language::English, "English");
                ui.radio_value(&mut self.form.draft.language, Language::Japanese, "日本語");
            });
        });
    }

    fn recent(&self, ui: &mut Ui, t: &Texts) {
        let recent = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.recent.as_slice())
            .unwrap_or_default();
        egui::CollapsingHeader::new(format!("{} ({})", t.recent, recent.len()))
            .id_salt("recent")
            .show(ui, |ui| {
                if recent.is_empty() {
                    ui.label(RichText::new(t.nothing_yet).weak());
                }
                for (index, activity) in recent.iter().enumerate() {
                    egui::CollapsingHeader::new(activity_line(t, activity))
                        .id_salt(("activity", index, activity.when.as_second()))
                        .show(ui, |ui| ui.label(RichText::new(&activity.text).monospace()));
                }
            });
    }

    fn about(&self, ui: &mut Ui, t: &Texts, actions: &mut Vec<WindowAction>) {
        let shown = egui::CollapsingHeader::new(t.about).id_salt("about").show(ui, |ui| {
            ui.label(t.about_text);
            ui.horizontal(|ui| {
                ui.label(format!("Version {}", self.version));
                ui.link(t.source_code).clicked()
            })
            .inner
        });
        if shown.body_returned == Some(true) {
            actions.push(WindowAction::OpenSource);
        }
    }

    fn notice(&self, ui: &mut Ui, t: &Texts) {
        match &self.form.notice {
            None => {}
            Some(Notice::Saved) => {
                ui.colored_label(GREEN, t.saved);
            }
            Some(Notice::Problems(problems)) => {
                for problem in problems {
                    ui.colored_label(RED, problem);
                }
            }
            Some(Notice::Failed(reason)) => {
                ui.colored_label(RED, reason);
            }
        }
    }

    fn buttons(&self, ui: &mut Ui, t: &Texts, actions: &mut Vec<WindowAction>) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(t.close).clicked() {
                actions.push(WindowAction::Close);
            }
            if ui.button(t.exit).clicked() {
                actions.push(WindowAction::Exit);
            }
            if ui
                .add_enabled(self.form.has_changes(), egui::Button::new(t.save))
                .clicked()
            {
                actions.push(WindowAction::Save);
            }
        });
    }
}

const fn light(health: Health) -> Color32 {
    match health {
        Health::Up => GREEN,
        Health::Down => RED,
        Health::Starting => GREY,
    }
}

fn help_button(ui: &mut Ui, form: &mut SettingsForm, help: Help) {
    if ui.small_button("?").clicked() {
        form.toggle_help(help);
    }
}

fn test_button(ui: &mut Ui, t: &Texts, state: &TestState, action: WindowAction, actions: &mut Vec<WindowAction>) {
    let idle = *state != TestState::Testing;
    if ui.add_enabled(idle, egui::Button::new(t.test)).clicked() {
        actions.push(action);
    }
}

fn test_result(ui: &mut Ui, t: &Texts, label: &str, state: &TestState) {
    match state {
        TestState::Idle => {}
        TestState::Testing => {
            ui.label(format!("{label}: {}", t.testing));
        }
        TestState::Passed => {
            ui.colored_label(GREEN, format!("{label}: {}", t.test_passed));
        }
        TestState::Failed(reason) => {
            ui.colored_label(RED, format!("{label}: {reason}"));
        }
    }
}

fn strength_box(ui: &mut Ui, t: &Texts, value: &mut String, language: Language) {
    let wording = |choice: &alerts_application::StrengthChoice| match language {
        Language::English => format!("{} ({}) {}", choice.value, choice.japanese, t.and_above),
        Language::Japanese => format!("{}{}", choice.japanese, t.and_above),
    };
    let choices = strength_choices();
    let selected = choices
        .iter()
        .find(|choice| choice.value == value.as_str())
        .map(wording)
        .unwrap_or_default();
    egui::ComboBox::from_id_salt("strength")
        .selected_text(selected)
        .show_ui(ui, |ui| {
            for choice in &choices {
                ui.selectable_value(value, choice.value.to_owned(), wording(choice));
            }
        });
}

/// One region, folded, with a box per prefecture; the boxes rest while the whole country is ticked.
fn region_section(ui: &mut Ui, form: &mut SettingsForm, region: &alerts_application::RegionChoice) {
    let japanese = form.language() == Language::Japanese;
    let enabled = !form.draft.everywhere;
    let name = if japanese { region.japanese } else { region.english };
    egui::CollapsingHeader::new(name)
        .id_salt(region.english)
        .show(ui, |ui| {
            ui.add_enabled_ui(enabled, |ui| prefecture_boxes(ui, form, &region.prefectures, japanese));
        });
}

fn prefecture_boxes(
    ui: &mut Ui,
    form: &mut SettingsForm,
    prefectures: &[alerts_application::PrefectureChoice],
    japanese: bool,
) {
    egui::Grid::new(("prefectures", prefectures.first().map(|p| p.code)))
        .num_columns(3)
        .show(ui, |ui| {
            for (index, prefecture) in prefectures.iter().enumerate() {
                let name = if japanese {
                    prefecture.japanese
                } else {
                    prefecture.english
                };
                if let Some(chosen) = usize::from(prefecture.code)
                    .checked_sub(1)
                    .and_then(|i| form.chosen.get_mut(i))
                {
                    ui.checkbox(chosen, name);
                }
                if index % 3 == 2 {
                    ui.end_row();
                }
            }
        });
}

/// One line of the recent activity: what became of it, when in Japan, what kind, and its first line.
fn activity_line(t: &Texts, activity: &Activity) -> String {
    let result = match &activity.outcome {
        Outcome::Sent => t.sent.to_owned(),
        Outcome::NotSent { reason, .. } => format!("{}: {reason}", t.not_sent),
        Outcome::CouldNotSend { reason } => format!("{}: {reason}", t.could_not_send),
    };
    let when = activity
        .when
        .to_zoned(TimeZone::fixed(Offset::constant(9)))
        .strftime("%m-%d %H:%M");
    format!("{result} · {when} · {} · {}", activity.label, activity.title)
}
