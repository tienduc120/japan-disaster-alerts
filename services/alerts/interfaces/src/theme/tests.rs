use alerts_application::Theme;
use egui::{Color32, Context, ThemePreference};

use super::{BUTTON_SIZE, apply, colors, set_theme};

fn themed() -> Context {
    let ctx = Context::default();
    apply(&ctx);
    ctx
}

fn luminance(color: Color32) -> f32 {
    let channel = |value: u8| {
        let value = f32::from(value) / 255.0;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (light, dark) = {
        let (a, b) = (luminance(a), luminance(b));
        if a > b { (a, b) } else { (b, a) }
    };
    (light + 0.05) / (dark + 0.05)
}

#[test]
fn the_window_follows_windows_until_a_theme_is_picked() {
    let ctx = themed();

    set_theme(&ctx, None);
    let unpicked = ctx.options(|options| options.theme_preference);
    set_theme(&ctx, Some(Theme::Dark));
    let dark = ctx.options(|options| options.theme_preference);
    set_theme(&ctx, Some(Theme::Light));

    assert_eq!(unpicked, ThemePreference::System);
    assert_eq!(dark, ThemePreference::Dark);
    assert_eq!(ctx.options(|options| options.theme_preference), ThemePreference::Light);
}

#[test]
fn both_themes_are_windows_11_colours() {
    let ctx = themed();

    let dark = ctx.style_of(egui::Theme::Dark).visuals.panel_fill;
    let light = ctx.style_of(egui::Theme::Light).visuals.panel_fill;

    assert_eq!(dark, Color32::from_rgb(32, 32, 32));
    assert_eq!(light, Color32::from_rgb(243, 243, 243));
}

#[test]
fn scroll_bars_show_when_there_is_more_to_see() {
    let ctx = themed();

    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        assert!(
            !ctx.style_of(theme).spacing.scroll.floating,
            "a floating bar shows only under the pointer"
        );
    }
}

#[test]
fn buttons_have_room_around_their_text() {
    let ctx = themed();
    let padding = ctx.style_of(egui::Theme::Light).spacing.button_padding;

    assert!(padding.x >= 10.0 && padding.y >= 4.0, "{padding:?}");
    const { assert!(BUTTON_SIZE.x >= 88.0 && BUTTON_SIZE.y >= 28.0) };
}

#[test]
fn text_and_marks_stay_readable_in_both_themes() {
    let ctx = themed();

    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let visuals = ctx.style_of(theme).visuals.clone();
        let colors = colors(&visuals);
        let text = visuals.widgets.noninteractive.fg_stroke.color;
        assert!(contrast(text, colors.card) >= 7.0, "{theme:?} text on a card");
        assert!(contrast(colors.success, colors.card) >= 3.0, "{theme:?} success mark");
        assert!(contrast(colors.danger, colors.card) >= 3.0, "{theme:?} danger mark");
        assert!(
            contrast(colors.on_accent, colors.accent) >= 4.5,
            "{theme:?} text on the accent"
        );
        assert!(
            contrast(colors.on_accent, colors.success) >= 3.0,
            "{theme:?} tick on the success mark"
        );
    }
}
