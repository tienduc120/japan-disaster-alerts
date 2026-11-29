//! The window's own widgets, drawn in the colours of the current theme. Each takes the room it shows, so rows line up
//! whatever the language, and none draws a picture from the font, since the system fonts lack most symbols.

use std::sync::Arc;

use egui::style::WidgetVisuals;
use egui::{
    Align2, Color32, FontId, Galley, Id, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextStyle,
    TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::TestState;
use crate::theme::{self, BUTTON_SIZE, CARD_CORNERS, Colors};

/// The side of a checkbox's box: one step larger than egui's, so the box reads at a glance.
pub(crate) const CHECKBOX_SIZE: f32 = 16.0;

/// The space between a checkbox's box and its label.
pub(crate) const CHECKBOX_GAP: f32 = 7.0;

/// The tick's corners as fractions of the box, so the tick grows with it.
const TICK: [Vec2; 3] = [vec2(0.22, 0.52), vec2(0.42, 0.72), vec2(0.78, 0.30)];

/// The diameter of a radio button's circle: a checkbox's side, so the two line up in a column.
const RADIO_SIZE: f32 = CHECKBOX_SIZE;

/// The radius of a chosen radio button's dot as a fraction of its circle's.
const RADIO_DOT: f32 = 0.4;

/// The side of the room a help mark, a test's result, or a source's light takes.
pub(crate) const MARK_SIZE: f32 = 18.0;

/// The diameter of a source's light.
const LIGHT_SIZE: f32 = 9.0;

/// The height of a section's header row.
const SECTION_HEADER: f32 = 28.0;

/// The room between a card's edge and what it holds.
const CARD_MARGIN: egui::Margin = egui::Margin::symmetric(12, 4);

/// A checkbox that shows `on`. A click, or Space while it has focus, marks the response changed; the caller flips the
/// value.
pub(crate) fn checkbox(ui: &mut Ui, label: &str, on: bool) -> Response {
    let row = mark_row(ui, label, CHECKBOX_SIZE);
    let response = row.response;
    response.widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), on, label));
    if !ui.is_rect_visible(response.rect) {
        return response;
    }
    let state = ui.style().interact(&response);
    let colors = theme::colors(ui.visuals());
    let (fill, outline) = mark_look(&response, state, colors, on);
    let painter = ui.painter();
    painter.rect(row.mark, state.corner_radius, fill, outline, StrokeKind::Inside);
    if on {
        let points = TICK
            .iter()
            .map(|corner| row.mark.min + *corner * row.mark.size())
            .collect();
        painter.add(Shape::line(points, Stroke::new(2.0, colors.on_accent)));
    }
    painter.galley(row.text_pos, row.galley, label_color(ui, state));
    response
}

/// A checkbox for `value`, which a click flips.
pub(crate) fn toggle(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    let response = checkbox(ui, label, *value);
    if response.changed() {
        *value = !*value;
    }
    response
}

/// A radio button that shows `chosen`. A click, or Space while it has focus, makes the response clicked; the caller
/// keeps the choice.
pub(crate) fn radio(ui: &mut Ui, label: &str, chosen: bool) -> Response {
    let row = mark_row(ui, label, RADIO_SIZE);
    let response = row.response;
    response.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), chosen, label));
    if !ui.is_rect_visible(response.rect) {
        return response;
    }
    let state = ui.style().interact(&response);
    let colors = theme::colors(ui.visuals());
    let (fill, outline) = mark_look(&response, state, colors, chosen);
    let (center, radius) = (row.mark.center(), RADIO_SIZE / 2.0);
    let painter = ui.painter();
    painter.circle(center, radius, fill, outline);
    if chosen {
        painter.circle_filled(center, radius * RADIO_DOT, colors.on_accent);
    }
    painter.galley(row.text_pos, row.galley, label_color(ui, state));
    response
}

/// A label's colour: the widget's own, greyed when the widget is.
fn label_color(ui: &Ui, state: &WidgetVisuals) -> Color32 {
    if ui.is_enabled() {
        state.text_color()
    } else {
        ui.visuals().weak_text_color()
    }
}

/// A checkbox's box or a radio button's circle with its label after it, laid out and allocated in `ui`.
struct MarkRow {
    response: Response,
    /// The square the box or circle fills.
    mark: Rect,
    galley: Arc<Galley>,
    text_pos: Pos2,
}

/// Lays out a mark of side `side` and `label` after it, at least a control's height, and allocates the row.
fn mark_row(ui: &mut Ui, label: &str, side: f32) -> MarkRow {
    let text_room = ui.available_width() - side - CHECKBOX_GAP;
    let galley = WidgetText::from(label).into_galley(ui, None, text_room, TextStyle::Body);
    let height = galley.size().y.max(side).max(ui.spacing().interact_size.y);
    let row_size = vec2(side + CHECKBOX_GAP + galley.size().x, height);
    let (rect, mut response) = ui.allocate_exact_size(row_size, Sense::click());
    if response.clicked() {
        response.mark_changed();
    }
    let mark = Rect::from_min_size(pos2(rect.left(), rect.center().y - side / 2.0), Vec2::splat(side));
    let text_pos = pos2(mark.right() + CHECKBOX_GAP, rect.center().y - galley.size().y / 2.0);
    MarkRow {
        response,
        mark,
        galley,
        text_pos,
    }
}

/// The fill and outline of a box or circle that shows `on`: the accent when on, the control's own fill when off. At
/// rest an empty one carries the strong outline, as Windows 11 draws it, and a filled one none; under the pointer or
/// the keyboard focus the state's outline shows on either.
fn mark_look(response: &Response, state: &WidgetVisuals, colors: &Colors, on: bool) -> (Color32, Stroke) {
    let at_rest = !(response.hovered() || response.has_focus() || response.is_pointer_button_down_on());
    let fill = if on { colors.accent } else { state.bg_fill };
    let outline = match (at_rest, on) {
        (true, true) => Stroke::NONE,
        (true, false) => Stroke::new(1.0, colors.strong_stroke),
        (false, _) => state.bg_stroke,
    };
    (fill, outline)
}

/// A button of the one size every button has, with `label` in its middle.
pub(crate) fn button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    ui.add_enabled(enabled, egui::Button::new(label).min_size(BUTTON_SIZE).truncate())
}

/// The main button: filled with the accent while it can be pressed, plain while it cannot.
pub(crate) fn accent_button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    if !enabled {
        return button(ui, label, false);
    }
    let colors = theme::colors(ui.visuals());
    let text = RichText::new(label).color(colors.on_accent);
    ui.add(
        egui::Button::new(text)
            .min_size(BUTTON_SIZE)
            .fill(colors.accent)
            .stroke(Stroke::NONE)
            .truncate(),
    )
}

/// A `?` in a circle that shows `help` while the pointer rests on it.
pub(crate) fn help_mark(ui: &mut Ui, help: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(MARK_SIZE), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, help));
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let color = if response.hovered() {
            colors_of(ui).accent
        } else {
            visuals.weak_text_color()
        };
        let painter = ui.painter();
        let center = rect.center();
        painter.circle_stroke(center, MARK_SIZE / 2.0 - 1.0, Stroke::new(1.3, color));
        painter.text(center, Align2::CENTER_CENTER, "?", FontId::proportional(11.5), color);
    }
    response.on_hover_text(help)
}

fn colors_of(ui: &Ui) -> &'static Colors {
    theme::colors(ui.visuals())
}

/// A source's light: a dot of `color`, in the middle of a row's height.
pub(crate) fn light(ui: &mut Ui, color: Color32) {
    let height = ui.spacing().interact_size.y;
    let (rect, _) = ui.allocate_exact_size(vec2(LIGHT_SIZE, height), Sense::hover());
    ui.painter().circle_filled(rect.center(), LIGHT_SIZE / 2.0, color);
}

/// How a test went, beside its button: nothing before it runs, a spinner while it does, a tick in a green circle when
/// it passed, and a cross in a red one, with the reason on hover, when it failed. It always takes the same room, so the
/// row does not move.
pub(crate) fn test_mark(ui: &mut Ui, state: &TestState) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(MARK_SIZE), Sense::hover());
    let colors = colors_of(ui);
    let (center, radius) = (rect.center(), MARK_SIZE / 2.0);
    let on_mark = Stroke::new(1.8, colors.on_accent);
    let at = |x: f32, y: f32| center + vec2(x, y) * radius;
    match state {
        TestState::Idle => response,
        TestState::Testing => {
            egui::Spinner::new().size(MARK_SIZE - 2.0).paint_at(ui, rect);
            response
        }
        TestState::Passed => {
            let painter = ui.painter();
            painter.circle_filled(center, radius, colors.success);
            let tick = vec![at(-0.45, 0.02), at(-0.12, 0.35), at(0.45, -0.3)];
            painter.add(Shape::line(tick, on_mark));
            response
        }
        TestState::Failed(reason) => {
            let painter = ui.painter();
            painter.circle_filled(center, radius, colors.danger);
            painter.line_segment([at(-0.35, -0.35), at(0.35, 0.35)], on_mark);
            painter.line_segment([at(-0.35, 0.35), at(0.35, -0.35)], on_mark);
            response.on_hover_text(reason)
        }
    }
}

/// The picture on the theme button, drawn rather than taken from a font, since the system fonts have neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThemeIcon {
    Sun,
    Moon,
}

/// The icon's radius as a fraction of the button's side.
const ICON_RADIUS: f32 = 0.28;

/// A square button filling `rect`, laid over what is drawn there, with `icon` in the text colour and `hint` on hover
/// and for screen readers.
pub(crate) fn icon_button(ui: &Ui, rect: Rect, icon: ThemeIcon, hint: &str) -> Response {
    let response = ui.interact(rect, ui.scope_id().with("theme_button"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), hint));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        let painter = ui.painter();
        painter.rect(
            rect,
            visuals.corner_radius,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
        let (center, radius, color) = (rect.center(), rect.height() * ICON_RADIUS, visuals.fg_stroke.color);
        match icon {
            ThemeIcon::Sun => {
                painter.circle_filled(center, radius * 0.55, color);
                for step in 0_u8..8 {
                    let ray = Vec2::angled(f32::from(step) * std::f32::consts::TAU / 8.0);
                    painter.line_segment(
                        [center + ray * radius * 0.85, center + ray * radius * 1.25],
                        Stroke::new(1.5, color),
                    );
                }
            }
            ThemeIcon::Moon => {
                // A disc with a bite taken out in the button's own colour leaves a crescent.
                painter.circle_filled(center, radius, color);
                painter.circle_filled(
                    center + vec2(radius * 0.45, -radius * 0.35),
                    radius * 0.85,
                    visuals.weak_bg_fill,
                );
            }
        }
    }
    response.on_hover_text(hint)
}

/// A card: a lighter ground with a thin border, holding one part of the window.
pub(crate) fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let colors = colors_of(ui);
    egui::Frame::new()
        .fill(colors.card)
        .stroke(Stroke::new(1.0, colors.card_border))
        .corner_radius(CARD_CORNERS)
        .inner_margin(CARD_MARGIN)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

/// A card whose header row folds it open and shut: `title` on the left, `summary` faint on the right, and a chevron.
/// The whole row takes the click, and Space or Enter while it has the keyboard focus. It starts shut.
pub(crate) fn section(ui: &mut Ui, id_salt: &str, title: &str, summary: &str, body: impl FnOnce(&mut Ui)) {
    card(ui, |ui| {
        let id = Id::unique(("section", id_salt));
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        let header = section_header(ui, title, summary, state.openness(ui.ctx()));
        if header.clicked() {
            state.toggle(ui);
        }
        state.show_body_unindented(ui, |ui| {
            ui.add_space(2.0);
            body(ui);
            ui.add_space(6.0);
        });
    });
}

/// The header row of a section, with the chevron turned as far as the section is open.
fn section_header(ui: &mut Ui, title: &str, summary: &str, openness: f32) -> Response {
    let size = vec2(ui.available_width(), SECTION_HEADER);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, title));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = ui.visuals();
    let text_color = visuals.widgets.noninteractive.fg_stroke.color;
    let chevron_color = if response.hovered() || response.has_focus() {
        text_color
    } else {
        visuals.weak_text_color()
    };
    let title_galley =
        WidgetText::from(title).into_galley(ui, Some(TextWrapMode::Truncate), rect.width() * 0.6, TextStyle::Body);
    let chevron = Rect::from_center_size(pos2(rect.right() - 8.0, rect.center().y), Vec2::splat(10.0));
    let summary_room = (chevron.left() - 12.0) - (rect.left() + title_galley.size().x + 16.0);
    let summary_galley = WidgetText::from(RichText::new(summary).color(visuals.weak_text_color())).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        summary_room.max(0.0),
        TextStyle::Body,
    );
    let painter = ui.painter();
    painter.galley(
        pos2(rect.left(), rect.center().y - title_galley.size().y / 2.0),
        title_galley,
        text_color,
    );
    painter.galley(
        pos2(
            chevron.left() - 12.0 - summary_galley.size().x,
            rect.center().y - summary_galley.size().y / 2.0,
        ),
        summary_galley,
        visuals.weak_text_color(),
    );
    // A chevron pointing down when shut, turning to point up as the section opens.
    let turn = egui::emath::Rot2::from_angle(openness * std::f32::consts::PI);
    let points = [vec2(-0.5, -0.22), vec2(0.0, 0.28), vec2(0.5, -0.22)]
        .map(|corner| chevron.center() + turn * (corner * chevron.width()))
        .to_vec();
    painter.add(Shape::line(points, Stroke::new(1.5, chevron_color)));
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            CARD_CORNERS,
            Stroke::new(1.0, text_color),
            StrokeKind::Inside,
        );
    }
    response
}

/// The width of `text` on one line, in `style` of the ui's current font.
pub(crate) fn text_width(ui: &Ui, text: &str, style: TextStyle) -> f32 {
    WidgetText::from(text)
        .into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, style)
        .size()
        .x
}

/// Adds what `add_contents` draws, left to right and centred down, in a cell of `size` whatever its own size, so the
/// next cell on the row starts at the same place in both languages and everything on the row sits level.
pub(crate) fn fixed_width_cell<R>(ui: &mut Ui, size: Vec2, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(size.x);
        ui.set_height(size.y);
        add_contents(ui)
    })
    .inner
}

#[cfg(test)]
mod tests;
