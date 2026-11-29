use egui::epaint::CircleShape;
use egui::{Color32, Context, Event, Pos2, RawInput, Rect, Response, Shape, Ui, vec2};

use super::{BUTTON_SIZE, MARK_SIZE, button, checkbox, section, test_mark};
use crate::TestState;
use crate::theme::{self, colors};

fn themed() -> Context {
    let ctx = Context::default();
    theme::apply(&ctx);
    theme::set_theme(&ctx, Some(alerts_application::Theme::Light));
    ctx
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

/// Runs one pass fed `events`, and returns what `draw` returned and every shape drawn.
fn pass<R>(ctx: &Context, events: Vec<Event>, mut draw: impl FnMut(&mut Ui) -> R) -> (R, Vec<Shape>) {
    let input = RawInput {
        events,
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
        ..RawInput::default()
    };
    let mut result = None;
    let mut output = ctx.run_ui(input, |ui| {
        result = Some(egui::CentralPanel::default().show(ui, |ui| draw(ui)).inner);
    });
    // No renderer takes the font texture here.
    output.textures_delta.clear();
    let shapes = flatten(output.shapes.into_iter().map(|clipped| clipped.shape).collect());
    (result.unwrap(), shapes)
}

fn primary(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Clicks the middle of what `draw` drew on a first pass, and returns the response of the pass that saw the click.
fn click(ctx: &Context, mut draw: impl FnMut(&mut Ui) -> Response) -> Response {
    let (first, _) = pass(ctx, vec![], &mut draw);
    let at = first.rect.center();
    let (_, _) = pass(ctx, vec![Event::PointerMoved(at), primary(at, true)], &mut draw);
    pass(ctx, vec![primary(at, false)], &mut draw).0
}

fn circles(shapes: &[Shape]) -> Vec<CircleShape> {
    shapes
        .iter()
        .filter_map(|shape| {
            if let Shape::Circle(circle) = shape {
                Some(*circle)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn a_click_on_a_checkbox_changes_it() {
    let ctx = themed();

    let response = click(&ctx, |ui| checkbox(ui, "Pop-up", false));

    assert!(response.changed());
}

#[test]
fn every_button_is_the_same_size_whatever_its_label() {
    let ctx = themed();

    for label in ["Test", "Save", "閉じる", "終了"] {
        let (response, _) = pass(&ctx, vec![], |ui| button(ui, label, true));
        assert_eq!(response.rect.size(), BUTTON_SIZE, "{label}");
    }
}

#[test]
fn a_passed_test_shows_a_green_circle_and_no_words() {
    let ctx = themed();
    let success = colors(&ctx.style_of(egui::Theme::Light).visuals).success;

    let (response, shapes) = pass(&ctx, vec![], |ui| test_mark(ui, &TestState::Passed));

    assert_eq!(response.rect.size(), vec2(MARK_SIZE, MARK_SIZE));
    assert!(circles(&shapes).iter().any(|circle| circle.fill == success));
    assert!(
        !shapes.iter().any(|shape| matches!(shape, Shape::Text(_))),
        "the mark says it without words"
    );
}

#[test]
fn a_failed_test_shows_a_red_circle() {
    let ctx = themed();
    let danger = colors(&ctx.style_of(egui::Theme::Light).visuals).danger;

    let (_, shapes) = pass(&ctx, vec![], |ui| test_mark(ui, &TestState::Failed("down".to_owned())));

    assert!(circles(&shapes).iter().any(|circle| circle.fill == danger));
}

#[test]
fn a_test_not_yet_run_keeps_its_room_and_shows_nothing() {
    let ctx = themed();

    let (response, shapes) = pass(&ctx, vec![], |ui| test_mark(ui, &TestState::Idle));

    assert_eq!(response.rect.size(), vec2(MARK_SIZE, MARK_SIZE));
    assert!(
        circles(&shapes)
            .iter()
            .all(|circle| circle.fill == Color32::TRANSPARENT)
    );
}

#[test]
fn a_section_starts_shut_and_its_header_opens_it() {
    let ctx = themed();
    let opened = std::cell::Cell::new(false);
    let mut draw = |ui: &mut Ui| {
        let top = ui.cursor().top();
        section(ui, "places", "Places", "Tokyo", |_| opened.set(true));
        // The header row, which takes the click.
        Rect::from_min_size(Pos2::new(ui.max_rect().left(), top), vec2(ui.max_rect().width(), 30.0))
    };

    let (header, _) = pass(&ctx, vec![], &mut draw);
    let shut = !opened.get();
    let at = header.center();
    pass(&ctx, vec![Event::PointerMoved(at), primary(at, true)], &mut draw);
    pass(&ctx, vec![primary(at, false)], &mut draw);
    // The body slides open over a few frames.
    for _ in 0..30 {
        pass(&ctx, vec![], &mut draw);
    }

    assert!(shut, "a section starts shut");
    assert!(opened.get(), "a click on the header opens it");
}
