use alerts_application::{Activity, Health, Language, Outcome, Settings, Snapshot, SourceLine, Theme};
use egui::{Context, Event, Pos2, RawInput, Rect, Shape};

use super::{SettingsWindow, THEME_BUTTON_SIZE, WINDOW_SIZE, WindowAction};
use crate::{SettingsForm, texts, theme};

fn themed() -> Context {
    let ctx = Context::default();
    theme::apply(&ctx);
    ctx
}

fn window(language: Language, theme: Option<Theme>) -> SettingsWindow {
    let settings = Settings {
        language,
        ..Settings::default()
    };
    let mut window = SettingsWindow::new(SettingsForm::new(settings, false), "1.0.0", theme);
    window.show_status(Some(Snapshot {
        watching: true,
        sources: vec![SourceLine {
            health: Health::Up,
            text: "JMA feeds: OK".to_owned(),
        }],
        recent: Vec::new(),
    }));
    window
}

fn flatten(shapes: Vec<Shape>) -> Vec<Shape> {
    shapes
        .into_iter()
        .flat_map(|shape| {
            if let Shape::Vec(inner) = shape {
                flatten(inner)
            } else {
                vec![shape]
            }
        })
        .collect()
}

/// Draws one pass of `window` at its own size, fed `events`, and returns what it asked for and the texts drawn with
/// where each starts.
fn pass(ctx: &Context, window: &mut SettingsWindow, events: Vec<Event>) -> (Vec<WindowAction>, Vec<(String, Pos2)>) {
    pass_on(ctx, window, events, WINDOW_SIZE)
}

/// [`pass`] on a screen of `size`: a tall one shows every section without scrolling, so all of it is drawn.
fn pass_on(
    ctx: &Context,
    window: &mut SettingsWindow,
    events: Vec<Event>,
    size: egui::Vec2,
) -> (Vec<WindowAction>, Vec<(String, Pos2)>) {
    let input = RawInput {
        events,
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..RawInput::default()
    };
    let mut actions = Vec::new();
    let mut output = ctx.run_ui(input, |ui| actions = window.show(ui));
    // No renderer takes the font texture here.
    output.textures_delta.clear();
    let texts = flatten(output.shapes.into_iter().map(|clipped| clipped.shape).collect())
        .into_iter()
        .filter_map(|shape| {
            if let Shape::Text(text) = shape {
                Some((text.galley.text().to_owned(), text.pos))
            } else {
                None
            }
        })
        .collect();
    (actions, texts)
}

fn primary(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn drawing_frames_asks_for_nothing() {
    for language in [Language::English, Language::Japanese] {
        let ctx = themed();
        let mut window = window(language, None);
        for _ in 0..3 {
            let (actions, _) = pass(&ctx, &mut window, vec![]);
            assert!(actions.is_empty(), "{language:?}: {actions:?}");
        }
    }
}

#[test]
fn the_title_bar_names_the_app_and_the_window_does_not_repeat_it() {
    for language in [Language::English, Language::Japanese] {
        let ctx = themed();
        let mut window = window(language, None);

        let (_, drawn) = pass(&ctx, &mut window, vec![]);

        let title = texts(language).title;
        assert!(drawn.iter().all(|(text, _)| !text.contains(title)), "{language:?}");
    }
}

#[test]
fn the_author_is_named() {
    let ctx = themed();
    let mut window = window(Language::English, None);

    let (_, drawn) = pass(&ctx, &mut window, vec![]);

    assert!(drawn.iter().any(|(text, _)| text == "@Tien Duc"), "{drawn:?}");
}

#[test]
fn the_theme_button_switches_to_the_other_theme() {
    let ctx = themed();
    let mut window = window(Language::English, Some(Theme::Light));
    let margin = ctx.global_style().spacing.window_margin;
    let button = Pos2::new(
        WINDOW_SIZE.x - f32::from(margin.right) - THEME_BUTTON_SIZE / 2.0,
        f32::from(margin.top) + THEME_BUTTON_SIZE / 2.0,
    );

    pass(&ctx, &mut window, vec![]);
    pass(
        &ctx,
        &mut window,
        vec![Event::PointerMoved(button), primary(button, true)],
    );
    let (actions, _) = pass(&ctx, &mut window, vec![primary(button, false)]);

    assert_eq!(actions, [WindowAction::SetTheme(Theme::Dark)]);
    assert_eq!(window.theme(), Some(Theme::Dark));
}

#[test]
fn the_window_keeps_its_size_and_the_bar_stays_in_view_with_every_section_open() {
    let ctx = themed();
    let mut window = window(Language::English, None);
    for section in ["places", "system", "recent", "about"] {
        let id = egui::Id::unique(("section", section));
        egui::collapsing_header::CollapsingState::load_with_default_open(&ctx, id, true).store(&ctx);
    }

    let mut drawn = Vec::new();
    for _ in 0..30 {
        drawn = pass(&ctx, &mut window, vec![]).1;
    }

    let close = drawn.iter().find(|(text, _)| text == "Close").map(|(_, at)| *at);
    let bottom = WINDOW_SIZE.y - f32::from(ctx.global_style().spacing.window_margin.bottom);
    assert!(
        close.is_some_and(|at| at.y > bottom - super::BUTTON_SIZE.y && at.y < bottom),
        "{close:?}"
    );
}

/// The themes the native title bar was told in one pass.
fn title_bar_requests(output: &egui::FullOutput) -> Vec<egui::SystemTheme> {
    output
        .viewport_output
        .values()
        .flat_map(|viewport| &viewport.commands)
        .filter_map(|command| {
            if let egui::ViewportCommand::SetTheme(theme) = command {
                Some(*theme)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn the_title_bar_takes_the_theme_once_each_time_it_changes() {
    let ctx = themed();
    let mut window = window(Language::English, Some(Theme::Light));
    let run = |window: &mut SettingsWindow| {
        let mut output = ctx.run_ui(RawInput::default(), |ui| drop(window.show(ui)));
        output.textures_delta.clear();
        title_bar_requests(&output)
    };

    let first = run(&mut window);
    let again = run(&mut window);

    assert_eq!(first, [egui::SystemTheme::Light]);
    assert!(again.is_empty(), "{again:?}");
}

/// A window that has seen a long alert, with every section open.
fn window_with_a_long_line(ctx: &Context) -> SettingsWindow {
    let mut window = window(Language::English, Some(Theme::Dark));
    let long =
        "Earthquake information: a very long first line that goes on far past the width of the window ".repeat(3);
    window.show_status(Some(Snapshot {
        watching: true,
        sources: Vec::new(),
        recent: vec![Activity {
            when: "2026-11-29T01:00:00Z".parse().unwrap(),
            label: "Earthquake".to_owned(),
            title: long.clone(),
            text: long,
            outcome: Outcome::Sent,
        }],
    }));
    for section in ["places", "system", "recent", "about"] {
        let id = egui::Id::unique(("section", section));
        egui::collapsing_header::CollapsingState::load_with_default_open(ctx, id, true).store(ctx);
    }
    window
}

#[test]
fn a_long_line_never_pushes_the_scroll_bar_out_of_the_window() {
    let ctx = themed();
    let mut window = window_with_a_long_line(&ctx);
    let inner_right = WINDOW_SIZE.x - f32::from(ctx.global_style().spacing.window_margin.right);

    let mut bars = Vec::new();
    for _ in 0..30 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, WINDOW_SIZE)),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| drop(window.show(ui)));
        output.textures_delta.clear();
        // The scroll bar: a tall, narrow rectangle.
        bars = flatten(output.shapes.into_iter().map(|clipped| clipped.shape).collect())
            .into_iter()
            .filter_map(|shape| {
                if let Shape::Rect(rect) = shape {
                    Some(rect.rect)
                } else {
                    None
                }
            })
            .filter(|rect| rect.width() < 12.0 && rect.height() > 100.0)
            .collect();
    }

    assert!(
        !bars.is_empty(),
        "the content is taller than the window, so a scroll bar shows"
    );
    assert!(bars.iter().all(|bar| bar.right() <= inner_right), "{bars:?}");
}

#[test]
fn the_version_shows_once_even_with_about_open() {
    let ctx = themed();
    let mut window = window(Language::English, None);
    let id = egui::Id::unique(("section", "about"));
    egui::collapsing_header::CollapsingState::load_with_default_open(&ctx, id, true).store(&ctx);

    let mut drawn = Vec::new();
    for _ in 0..30 {
        drawn = pass_on(&ctx, &mut window, vec![], egui::vec2(WINDOW_SIZE.x, 2000.0)).1;
    }

    assert!(
        drawn.iter().any(|(text, _)| text == "Source code"),
        "About is open and drawn"
    );
    let versions: Vec<&String> = drawn
        .iter()
        .map(|(text, _)| text)
        .filter(|text| text.contains("1.0.0"))
        .collect();
    assert_eq!(
        versions,
        ["v1.0.0"],
        "the bar shows the version, so About does not repeat it"
    );
}

#[test]
fn an_empty_webhook_asks_for_an_address_in_words_not_a_sample_address() {
    for (language, hint) in [
        (Language::English, "Paste your webhook address here"),
        (Language::Japanese, "Webhookのアドレスを貼り付け"),
    ] {
        let ctx = themed();
        let mut window = window(language, None);

        let (_, drawn) = pass(&ctx, &mut window, vec![]);

        assert!(drawn.iter().any(|(text, _)| text == hint), "{language:?}: {drawn:?}");
        assert!(
            drawn.iter().all(|(text, _)| !text.contains("discord.com")),
            "{language:?}"
        );
    }
}
