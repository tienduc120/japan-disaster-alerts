//! Draws the settings window: how each source is doing at the top, with the theme button beside it; the controls used
//! every day on a card, and cards that fold for the rest, scrolling between the top and the button bar along the
//! bottom. The window keeps one size: what does not fit scrolls. Drawing changes the form and returns what the person
//! asked for; the desktop root carries it out.

use alerts_application::{
    Activity, Health, Language, Outcome, PrefectureChoice, RegionChoice, Snapshot, StrengthChoice, Theme,
    region_choices, strength_choices,
};
use egui::{Align, Color32, Layout, Rect, RichText, TextStyle, Ui, UiBuilder, Vec2, pos2, vec2};
use jiff::tz::{Offset, TimeZone};

use crate::texts::EVERY_LANGUAGE;
use crate::theme::{self, BUTTON_SIZE};
use crate::widgets::{self, MARK_SIZE, ThemeIcon};
use crate::{Notice, SettingsForm, TestState, Texts, texts};

/// The window's inner size: short enough for a small screen, wide enough for a webhook address; what does not fit
/// scrolls.
pub const WINDOW_SIZE: Vec2 = vec2(520.0, 486.0);

/// The side of the square theme button in the top-right corner.
const THEME_BUTTON_SIZE: f32 = 30.0;

/// The room between a row's label, its controls, and its `?`.
const COLUMN_GAP: f32 = 14.0;

/// Who made the app, as the bar shows it.
const AUTHOR: &str = "@Tien Duc";

/// What the person asked for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Save,
    TestWebhook,
    TestPopup,
    Exit,
    Close,
    OpenSource,
    OpenAuthor,
    /// The person picked this theme with the theme button; the window already shows it.
    SetTheme(Theme),
}

/// The window: its form, the program's last status, the version it shows, and the theme picked, if any.
#[derive(Debug)]
pub struct SettingsWindow {
    pub form: SettingsForm,
    snapshot: Option<Snapshot>,
    version: &'static str,
    theme: Option<Theme>,
}

impl SettingsWindow {
    /// A window for `form`, in `theme`, or in Windows' own theme when none was picked.
    pub const fn new(form: SettingsForm, version: &'static str, theme: Option<Theme>) -> Self {
        Self {
            form,
            snapshot: None,
            version,
            theme,
        }
    }

    pub fn show_status(&mut self, snapshot: Option<Snapshot>) {
        self.snapshot = snapshot;
    }

    /// The window's title in its language, for the title bar: the window does not repeat it.
    pub const fn title(&self) -> &'static str {
        texts(self.form.language()).title
    }

    /// The theme picked, or `None` while the window follows Windows.
    pub const fn theme(&self) -> Option<Theme> {
        self.theme
    }

    /// Draws the window into `ui`, the root ui of its viewport, and returns what the person asked for this frame.
    pub fn show(&mut self, ui: &mut Ui) -> Vec<WindowAction> {
        theme::set_theme(ui.ctx(), self.theme);
        let mut actions = Vec::new();
        let frame = egui::Frame::central_panel(ui.style()).inner_margin(ui.spacing().window_margin);
        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| self.contents(ui, &mut actions));
        actions
    }

    /// The status at the top, the bar pinned along the bottom, and between them the cards, which scroll, over the
    /// last notice.
    fn contents(&mut self, ui: &mut Ui, actions: &mut Vec<WindowAction>) {
        let t = texts(self.form.language());
        let area = ui.max_rect();
        let bar_top = area.bottom() - BUTTON_SIZE.y;
        let gap = f32::from(ui.spacing().window_margin.bottom);
        let above = Rect::from_min_max(area.min, pos2(area.right(), (bar_top - gap).max(area.top())));
        let bar = Rect::from_min_max(pos2(area.left(), bar_top), area.max);
        ui.scope_builder(UiBuilder::new().max_rect(above), |ui| {
            ui.shrink_clip_rect(above);
            self.header(ui, t, actions);
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                self.notice(ui, t);
                ui.with_layout(Layout::top_down(Align::Min), |ui| self.cards(ui, t, actions));
            });
        });
        ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| self.bar(ui, t, actions));
    }

    /// A line per source with its light, and the theme button in the corner, after them for the keyboard.
    fn header(&mut self, ui: &mut Ui, t: &Texts, actions: &mut Vec<WindowAction>) {
        let corner = ui.max_rect().right_top();
        let button = Rect::from_min_size(
            pos2(corner.x - THEME_BUTTON_SIZE, corner.y),
            Vec2::splat(THEME_BUTTON_SIZE),
        );
        let lines = self.status_lines(ui, t);
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width() - THEME_BUTTON_SIZE - COLUMN_GAP);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = 22.0;
            for (color, text) in lines {
                status_line(ui, color, &text);
            }
        });
        ui.add_space(4.0);
        let shown = theme::theme_of(ui.visuals());
        let (icon, hint) = match shown {
            Theme::Light => (ThemeIcon::Moon, t.theme_to_dark),
            Theme::Dark => (ThemeIcon::Sun, t.theme_to_light),
        };
        if widgets::icon_button(ui, button, icon, hint).clicked() {
            let picked = shown.toggled();
            self.theme = Some(picked);
            theme::set_theme(ui.ctx(), self.theme);
            actions.push(WindowAction::SetTheme(picked));
        }
    }

    /// What the top says: each source's light and line, or why there is nothing to say.
    fn status_lines(&self, ui: &Ui, t: &Texts) -> Vec<(Color32, String)> {
        let colors = theme::colors(ui.visuals());
        let Some(snapshot) = &self.snapshot else {
            return vec![(colors.neutral, t.waiting.to_owned())];
        };
        if !snapshot.watching {
            return vec![(colors.danger, t.not_watching.to_owned())];
        }
        snapshot
            .sources
            .iter()
            .map(|source| {
                let color = match source.health {
                    Health::Up => colors.success,
                    Health::Down => colors.danger,
                    Health::Starting => colors.neutral,
                };
                (color, source.text.clone())
            })
            .collect()
    }

    /// The cards, scrolling. The scroll bar's room is kept even while it is hidden, so nothing moves when a section
    /// opens and the bar appears.
    fn cards(&mut self, ui: &mut Ui, t: &Texts, actions: &mut Vec<WindowAction>) {
        let width = ui.available_width() - ui.spacing().scroll.allocated_width();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 6.0;
            widgets::card(ui, |ui| {
                ui.add_space(6.0);
                self.rows(ui, t, actions);
                ui.add_space(6.0);
            });
            self.places(ui, t);
            self.system(ui, t);
            self.recent(ui, t);
            self.about(ui, t, actions);
        });
    }

    /// The controls used every day, a row each: a label, its controls, and its `?`, in columns that line up in both
    /// languages. Every width is worked out here rather than by a grid, which sizes its columns from the frame before
    /// and grew past the card.
    fn rows(&mut self, ui: &mut Ui, t: &Texts, actions: &mut Vec<WindowAction>) {
        let label = widest(ui, |t| [t.webhook, t.strength, t.popup_label, t.tray_label]);
        let spacing = ui.spacing().item_spacing.x;
        let columns = Columns {
            label,
            controls: ui.available_width() - label - MARK_SIZE - 2.0 * COLUMN_GAP,
        };
        let field = columns.controls - BUTTON_SIZE.x - MARK_SIZE - 2.0 * spacing;
        let form = &mut self.form;
        let language = form.language();
        ui.spacing_mut().item_spacing.y = 8.0;
        row(ui, columns, t.webhook, t.help_webhook, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut form.draft.webhook)
                    .min_size(vec2(field, BUTTON_SIZE.y))
                    .desired_width(field)
                    .align(egui::Align2::LEFT_CENTER)
                    .hint_text("https://discord.com/api/webhooks/…"),
            );
            test_controls(ui, t, &form.webhook_test, WindowAction::TestWebhook, actions);
        });
        row(ui, columns, t.strength, t.help_strength, |ui| {
            strength_box(ui, t, &mut form.draft.min_intensity, language, field);
        });
        row(ui, columns, t.popup_label, t.help_popup, |ui| {
            widgets::fixed_width_cell(ui, vec2(field, BUTTON_SIZE.y), |ui| {
                widgets::toggle(ui, t.popup, &mut form.draft.popup)
            });
            test_controls(ui, t, &form.popup_test, WindowAction::TestPopup, actions);
        });
        row(ui, columns, t.tray_label, t.help_tray, |ui| {
            widgets::toggle(ui, t.tray_icon, &mut form.draft.tray_icon);
        });
        let danger = theme::colors(ui.visuals()).danger;
        for (label, state) in [(t.webhook, &form.webhook_test), (t.popup_label, &form.popup_test)] {
            if let TestState::Failed(reason) = state {
                ui.colored_label(danger, format!("{label}: {reason}"));
            }
        }
    }

    fn places(&mut self, ui: &mut Ui, t: &Texts) {
        let summary = self.form.place_summary();
        let form = &mut self.form;
        widgets::section(ui, "places", t.places, &summary, |ui| {
            ui.horizontal(|ui| {
                widgets::toggle(ui, t.whole_japan, &mut form.draft.everywhere);
                widgets::help_mark(ui, t.help_places);
            });
            for region in region_choices() {
                region_section(ui, form, &region);
            }
        });
    }

    fn system(&mut self, ui: &mut Ui, t: &Texts) {
        let form = &mut self.form;
        widgets::section(ui, "system", t.system, "", |ui| {
            ui.horizontal(|ui| {
                widgets::toggle(ui, t.start_with_windows, &mut form.start_with_windows);
                widgets::help_mark(ui, t.help_start);
            });
            ui.horizontal(|ui| {
                ui.label(t.heartbeat);
                ui.add(egui::DragValue::new(&mut form.draft.heartbeat_hours).range(0..=168));
                widgets::help_mark(ui, t.help_heartbeat);
            });
            ui.horizontal(|ui| {
                ui.label(t.interface);
                language_radios(ui, &mut form.draft.language);
            });
        });
    }

    fn recent(&self, ui: &mut Ui, t: &Texts) {
        let recent = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.recent.as_slice())
            .unwrap_or_default();
        widgets::section(ui, "recent", t.recent, &recent.len().to_string(), |ui| {
            if recent.is_empty() {
                ui.label(RichText::new(t.nothing_yet).weak());
            }
            for (index, activity) in recent.iter().enumerate() {
                activity_item(ui, t, index, activity);
            }
        });
    }

    fn about(&self, ui: &mut Ui, t: &Texts, actions: &mut Vec<WindowAction>) {
        widgets::section(ui, "about", t.about, "", |ui| {
            ui.label(RichText::new(t.about_text).weak());
            let source = ui
                .horizontal(|ui| {
                    ui.label(format!("{} {}", t.version, self.version));
                    ui.label(RichText::new("·").weak());
                    ui.link(t.source_code).clicked()
                })
                .inner;
            if source {
                actions.push(WindowAction::OpenSource);
            }
        });
    }

    /// What became of the last save, above the bar, where it is seen without scrolling. The layout here runs bottom
    /// up, so the lines are added last first.
    fn notice(&self, ui: &mut Ui, t: &Texts) {
        let colors = theme::colors(ui.visuals());
        let lines: Vec<(Color32, &str)> = match &self.form.notice {
            None => return,
            Some(Notice::Saved) => vec![(colors.success, t.saved)],
            Some(Notice::Problems(problems)) => problems
                .iter()
                .map(|problem| (colors.danger, problem.as_str()))
                .collect(),
            Some(Notice::Failed(reason)) => vec![(colors.danger, reason.as_str())],
        };
        for (color, line) in lines.into_iter().rev() {
            ui.colored_label(color, line);
        }
        ui.add_space(2.0);
    }

    /// The version and the author on the left, the buttons on the right, added left to right so the keyboard reaches
    /// them in reading order.
    fn bar(&self, ui: &mut Ui, t: &Texts, actions: &mut Vec<WindowAction>) {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new(format!("v{}", self.version)).weak());
            ui.label(RichText::new("·").weak());
            if ui.link(AUTHOR).on_hover_text(t.author).clicked() {
                actions.push(WindowAction::OpenAuthor);
            }
            let buttons = 3.0 * BUTTON_SIZE.x + 2.0 * ui.spacing().item_spacing.x;
            ui.add_space((ui.available_width() - buttons).max(0.0));
            if widgets::accent_button(ui, t.save, self.form.has_changes()).clicked() {
                actions.push(WindowAction::Save);
            }
            if widgets::button(ui, t.exit, true).clicked() {
                actions.push(WindowAction::Exit);
            }
            if widgets::button(ui, t.close, true).clicked() {
                actions.push(WindowAction::Close);
            }
        });
    }
}

/// One source's light and what it says.
fn status_line(ui: &mut Ui, color: Color32, text: &str) {
    ui.horizontal(|ui| {
        widgets::light(ui, color);
        ui.label(text);
    });
}

/// The two interface languages, each named in itself, so a person who cannot read the one showing still finds theirs.
fn language_radios(ui: &mut Ui, chosen: &mut Language) {
    for (language, name) in [(Language::English, "English"), (Language::Japanese, "日本語")] {
        if widgets::radio(ui, name, *chosen == language).clicked() {
            *chosen = language;
        }
    }
}

/// One thing that happened, folded to its line, open to its whole text. The line is cut to the width there is: egui's
/// own folding header never wraps, and a line wider than the window widens the scroll area past the window's edge.
fn activity_item(ui: &mut Ui, t: &Texts, index: usize, activity: &Activity) {
    let id = ui.make_persistent_id(("activity", index, activity.when.as_second()));
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
        .show_header(ui, |ui| ui.add(egui::Label::new(activity_line(t, activity)).truncate()))
        .body(|ui| ui.label(RichText::new(&activity.text).monospace()));
}

/// The widths of a row's label and of its controls; the `?` takes what is left.
#[derive(Debug, Clone, Copy)]
struct Columns {
    label: f32,
    controls: f32,
}

/// One row of the card: `label`, the controls `add_controls` draws in a cell of their own width, and the `?` that shows
/// `help`. Every cell is as tall as a button, so the label and the `?` sit level with the controls.
fn row(ui: &mut Ui, columns: Columns, label: &str, help: &str, add_controls: impl FnOnce(&mut Ui)) {
    let height = BUTTON_SIZE.y;
    ui.horizontal(|ui| {
        let spacing = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = COLUMN_GAP;
        widgets::fixed_width_cell(ui, vec2(columns.label, height), |ui| ui.label(label));
        widgets::fixed_width_cell(ui, vec2(columns.controls, height), |ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            add_controls(ui);
        });
        widgets::fixed_width_cell(ui, vec2(MARK_SIZE, height), |ui| widgets::help_mark(ui, help));
    });
}

/// A test's button, resting while the test runs, and how the test went beside it.
fn test_controls(ui: &mut Ui, t: &Texts, state: &TestState, action: WindowAction, actions: &mut Vec<WindowAction>) {
    if widgets::button(ui, t.test, *state != TestState::Testing).clicked() {
        actions.push(action);
    }
    widgets::test_mark(ui, state);
}

/// The width of the widest text `pick` names, in either language.
fn widest<const N: usize>(ui: &Ui, pick: impl Fn(&Texts) -> [&'static str; N]) -> f32 {
    EVERY_LANGUAGE
        .into_iter()
        .flat_map(pick)
        .map(|text| widgets::text_width(ui, text, TextStyle::Body))
        .fold(0.0, f32::max)
}

fn strength_box(ui: &mut Ui, t: &Texts, value: &mut String, language: Language, width: f32) {
    let wording = |choice: &StrengthChoice| match language {
        Language::English => format!("{} ({}) {}", choice.value, choice.japanese, t.and_above),
        Language::Japanese => format!("{}{}", choice.japanese, t.and_above),
    };
    let choices = strength_choices();
    let selected = choices
        .iter()
        .find(|choice| choice.value == value.as_str())
        .map(wording)
        .unwrap_or_default();
    ui.scope(|ui| {
        // As tall as the field and the buttons beside it.
        ui.spacing_mut().interact_size.y = BUTTON_SIZE.y;
        egui::ComboBox::from_id_salt("strength")
            .width(width)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for choice in &choices {
                    ui.selectable_value(value, choice.value.to_owned(), wording(choice));
                }
            });
    });
}

/// One region, folded, its name with how many of its prefectures are chosen, and a box per prefecture; the boxes rest
/// while the whole country is ticked.
fn region_section(ui: &mut Ui, form: &mut SettingsForm, region: &RegionChoice) {
    let japanese = form.language() == Language::Japanese;
    let name = if japanese { region.japanese } else { region.english };
    let chosen = region
        .prefectures
        .iter()
        .filter(|prefecture| is_chosen(form, prefecture))
        .count();
    let title = if chosen == 0 {
        name.to_owned()
    } else {
        format!("{name}  ({chosen}/{})", region.prefectures.len())
    };
    let enabled = !form.draft.everywhere;
    egui::CollapsingHeader::new(title)
        .id_salt(region.english)
        .show(ui, |ui| {
            ui.add_enabled_ui(enabled, |ui| prefecture_boxes(ui, form, &region.prefectures, japanese));
        });
}

fn is_chosen(form: &SettingsForm, prefecture: &PrefectureChoice) -> bool {
    usize::from(prefecture.code)
        .checked_sub(1)
        .and_then(|index| form.chosen.get(index))
        .copied()
        .unwrap_or(false)
}

fn prefecture_boxes(ui: &mut Ui, form: &mut SettingsForm, prefectures: &[PrefectureChoice], japanese: bool) {
    let column = (ui.available_width() / 3.0).floor() - ui.spacing().item_spacing.x;
    egui::Grid::new(("prefectures", prefectures.first().map(|p| p.code)))
        .num_columns(3)
        .min_col_width(column)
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
                    widgets::toggle(ui, name, chosen);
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

#[cfg(test)]
mod tests;
