//! The window's look, in the light or dark theme the person picked or, until then, whatever theme Windows uses, drawn
//! in the colours of Windows 11 so the window sits beside the system's own. The window is a darker ground with its
//! sections on lighter cards, controls a shade lighter again with a thin border, and the Windows accent marks what is
//! ticked or chosen.

use alerts_application::Theme;
use egui::style::ScrollStyle;
use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, Style, TextStyle, Vec2, Visuals, vec2};

/// The size of every button: one size, large enough to hit at a glance, its text in the middle.
pub(crate) const BUTTON_SIZE: Vec2 = vec2(96.0, 30.0);

/// The room between the window's edge and what it shows.
const WINDOW_MARGIN: Margin = Margin::symmetric(16, 12);

/// The room between one control and the next, across and down.
const ITEM_SPACING: Vec2 = vec2(8.0, 8.0);

/// The room between a button's frame and its text.
const BUTTON_PADDING: Vec2 = vec2(12.0, 5.0);

/// The least height of a control row.
const CONTROL_HEIGHT: f32 = 24.0;

/// The width a tooltip wraps at, so a help text reads as a short paragraph.
const TOOLTIP_WIDTH: f32 = 280.0;

/// How long the pointer rests on a `?` before its help shows.
const TOOLTIP_DELAY: f32 = 0.15;

/// The corners of every control, as Windows 11 rounds them.
const CONTROL_CORNERS: CornerRadius = CornerRadius::same(4);

/// The corners of a card and a pop-up, as Windows 11 rounds them.
pub(crate) const CARD_CORNERS: CornerRadius = CornerRadius::same(6);

/// The colours of one theme that egui's own visuals have no place for.
#[derive(Debug)]
pub(crate) struct Colors {
    /// Behind each section of the window.
    pub(crate) card: Color32,
    pub(crate) card_border: Color32,
    /// The outline of an empty checkbox or radio button, strong enough to see at a glance.
    pub(crate) strong_stroke: Color32,
    /// What a ticked checkbox, a chosen radio button, and the main button are filled with: Windows' accent blue.
    pub(crate) accent: Color32,
    /// What is drawn on the accent and on the success and danger marks.
    pub(crate) on_accent: Color32,
    /// A source that works and a test that passed.
    pub(crate) success: Color32,
    /// A source that is down, a test that failed, and a problem to fix.
    pub(crate) danger: Color32,
    /// A source that is still starting.
    pub(crate) neutral: Color32,
}

/// The colours of one theme, as Windows 11 draws them.
struct Palette {
    window: Color32,
    field: Color32,
    faint: Color32,
    control: Color32,
    control_hovered: Color32,
    control_pressed: Color32,
    control_border: Color32,
    text: Color32,
    weak_text: Color32,
    colors: Colors,
}

/// Windows 11 dark: the base ground, with cards and controls each a step lighter.
const DARK: Palette = Palette {
    window: Color32::from_rgb(32, 32, 32),
    field: Color32::from_rgb(28, 28, 28),
    faint: Color32::from_rgb(50, 50, 50),
    control: Color32::from_rgb(55, 55, 55),
    control_hovered: Color32::from_rgb(62, 62, 62),
    control_pressed: Color32::from_rgb(50, 50, 50),
    control_border: Color32::from_rgb(72, 72, 72),
    text: Color32::WHITE,
    weak_text: Color32::from_rgb(200, 200, 200),
    colors: Colors {
        card: Color32::from_rgb(43, 43, 43),
        card_border: Color32::from_rgb(29, 29, 29),
        strong_stroke: Color32::from_rgb(154, 154, 154),
        accent: Color32::from_rgb(96, 205, 255),
        on_accent: Color32::BLACK,
        success: Color32::from_rgb(108, 203, 95),
        danger: Color32::from_rgb(255, 153, 164),
        neutral: Color32::from_rgb(157, 157, 157),
    },
};

/// Windows 11 light: a light grey ground with near-white cards and white controls.
const LIGHT: Palette = Palette {
    window: Color32::from_rgb(243, 243, 243),
    field: Color32::WHITE,
    faint: Color32::from_rgb(238, 238, 238),
    control: Color32::from_rgb(253, 253, 253),
    control_hovered: Color32::from_rgb(246, 246, 246),
    control_pressed: Color32::from_rgb(240, 240, 240),
    control_border: Color32::from_rgb(214, 214, 214),
    text: Color32::from_rgb(26, 26, 26),
    weak_text: Color32::from_rgb(96, 96, 96),
    colors: Colors {
        card: Color32::from_rgb(251, 251, 251),
        card_border: Color32::from_rgb(229, 229, 229),
        strong_stroke: Color32::from_rgb(134, 134, 134),
        accent: Color32::from_rgb(0, 95, 184),
        on_accent: Color32::WHITE,
        success: Color32::from_rgb(15, 123, 15),
        danger: Color32::from_rgb(196, 43, 28),
        neutral: Color32::from_rgb(122, 122, 122),
    },
};

/// Sets the look on `ctx`: the room, corners, and text sizes in the dark and the light style alike, and each style's
/// colours. The settings window picks which of the two it shows.
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(set_room_and_text);
    ctx.style_mut_of(egui::Theme::Dark, |style| paint(&mut style.visuals, &DARK));
    ctx.style_mut_of(egui::Theme::Light, |style| paint(&mut style.visuals, &LIGHT));
}

/// Shows `theme`, or Windows' own theme when none is picked. It changes nothing when `ctx` already shows it, so the
/// window calls it on every frame.
pub(crate) fn set_theme(ctx: &egui::Context, theme: Option<Theme>) {
    let wanted = match theme {
        None => egui::ThemePreference::System,
        Some(Theme::Light) => egui::ThemePreference::Light,
        Some(Theme::Dark) => egui::ThemePreference::Dark,
    };
    if ctx.options(|options| options.theme_preference) != wanted {
        ctx.set_theme(wanted);
    }
}

/// The theme `visuals` belong to, as the theme button names it.
pub(crate) const fn theme_of(visuals: &Visuals) -> Theme {
    if visuals.dark_mode { Theme::Dark } else { Theme::Light }
}

/// The colours of the theme `visuals` belong to.
pub(crate) const fn colors(visuals: &Visuals) -> &'static Colors {
    if visuals.dark_mode { &DARK.colors } else { &LIGHT.colors }
}

/// Gives `visuals` the colours of `palette`. A control's border turns strong under the pointer and takes the text
/// colour when pressed or focused, so the keyboard focus shows as plainly as Windows' focus ring.
fn paint(visuals: &mut Visuals, palette: &Palette) {
    let colors = &palette.colors;
    visuals.panel_fill = palette.window;
    visuals.window_fill = colors.card;
    visuals.window_stroke = Stroke::new(1.0, palette.control_border);
    visuals.extreme_bg_color = palette.field;
    visuals.faint_bg_color = palette.faint;
    visuals.code_bg_color = palette.faint;
    visuals.hyperlink_color = colors.accent;
    visuals.error_fg_color = colors.danger;
    visuals.warn_fg_color = colors.danger;
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(palette.weak_text);
    visuals.selection.stroke = Stroke::new(1.0, palette.text);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = colors.card;
    widgets.noninteractive.weak_bg_fill = colors.card;
    widgets.noninteractive.bg_stroke.color = colors.card_border;
    widgets.noninteractive.fg_stroke.color = palette.text;
    let strong = colors.strong_stroke;
    for (state, fill, border) in [
        (&mut widgets.inactive, palette.control, palette.control_border),
        (&mut widgets.hovered, palette.control_hovered, strong),
        (&mut widgets.active, palette.control_pressed, palette.text),
        (&mut widgets.open, palette.control_hovered, strong),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke.color = palette.text;
        state.expansion = 0.0;
    }
}

/// Scroll bars that take their own room and show whenever there is more to see, drawn in the text colour so they
/// read in both themes; egui's solid bars are invisible until the pointer reaches them.
fn scroll_bars() -> ScrollStyle {
    ScrollStyle {
        foreground_color: true,
        dormant_handle_opacity: 0.35,
        active_handle_opacity: 0.5,
        interact_handle_opacity: 0.7,
        ..ScrollStyle::solid()
    }
}

fn set_room_and_text(style: &mut Style) {
    let spacing = &mut style.spacing;
    spacing.window_margin = WINDOW_MARGIN;
    spacing.item_spacing = ITEM_SPACING;
    spacing.button_padding = BUTTON_PADDING;
    spacing.interact_size.y = CONTROL_HEIGHT;
    spacing.tooltip_width = TOOLTIP_WIDTH;
    spacing.scroll = scroll_bars();
    style.interaction.tooltip_delay = TOOLTIP_DELAY;
    style.text_styles = [
        (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(16.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
    ]
    .into();

    let visuals = &mut style.visuals;
    let widgets = &mut visuals.widgets;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = CONTROL_CORNERS;
    }
    visuals.window_corner_radius = CARD_CORNERS;
    visuals.menu_corner_radius = CARD_CORNERS;
    visuals.collapsing_header_frame = false;
    visuals.indent_has_left_vline = false;
}

#[cfg(test)]
mod tests;
