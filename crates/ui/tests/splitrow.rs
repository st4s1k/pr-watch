use egui::epaint::Shape;
use egui::{vec2, Context, Pos2, Rect, RichText};
use egui_kittest::kittest::Queryable;
use prw_ui::collision;
use prw_ui::density::Density;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_ui::widgets;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    prw_ui::kit_harness::semibold_as_regular(ctx);
    egui_extras::install_image_loaders(ctx);
    collision::watch(ctx);
}

#[test]
fn single_line_fit_keeps_left_and_right_on_one_row() {
    let width = 480.0;
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, 60.0))
        .build_ui(|ui| {
            let right_w = SplitRow::main_button_w(ui, "Apply");
            SplitRow::single(right_w).show(
                ui,
                |ui| {
                    ui.label("Short left text");
                },
                |ui| {
                    let _ = widgets::main_button(ui, "Apply");
                },
            );
        });
    harness.run();
    let left = harness.get_by_label("Short left text").rect();
    let right = harness.get_by_label("Apply").rect();
    assert!((left.center().y - right.center().y).abs() <= 2.0);
    assert!(left.right() <= right.left());
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, 60.0)),
    );
}

#[test]
fn tight_single_line_truncates_left_and_stays_inside_frame() {
    let width = 200.0;
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, 60.0))
        .build_ui(|ui| {
            let right_w = SplitRow::main_button_w(ui, "Acknowledge all");
            SplitRow::single(right_w).show(
                ui,
                |ui| {
                    ui.label("A very long left label that must truncate cleanly");
                },
                |ui| {
                    let _ = widgets::main_button(ui, "Acknowledge all");
                },
            );
        });
    harness.run();
    let right = harness.get_by_label("Acknowledge all").rect();
    assert!(right.left() >= 0.0, "{right:?}");
    assert!(right.right() <= width, "{right:?}");
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, 60.0)),
    );
}

#[test]
fn wrap_mode_moves_right_to_line_two_without_double_invoking_closures() {
    let width = 260.0;
    let left_calls = Arc::new(AtomicUsize::new(0));
    let right_calls = Arc::new(AtomicUsize::new(0));
    let left_count = Arc::clone(&left_calls);
    let right_count = Arc::clone(&right_calls);
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, 100.0))
        .build_ui(move |ui| {
            let right_w = SplitRow::sum_w(
                ui,
                &[
                    SplitRow::link_w(ui, "Close", false),
                    SplitRow::main_button_w(ui, "Create it"),
                ],
            );
            SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
                ui,
                |ui| {
                    left_count.fetch_add(1, Ordering::SeqCst);
                    ui.label(RichText::new("Nothing goes to Jira before Create it."));
                },
                |ui| {
                    right_count.fetch_add(1, Ordering::SeqCst);
                    let _ = widgets::link(ui, "Close", false);
                    let _ = widgets::main_button(ui, "Create it");
                },
            );
        });
    harness.run();
    left_calls.store(0, Ordering::SeqCst);
    right_calls.store(0, Ordering::SeqCst);
    harness.step();
    assert_eq!(left_calls.load(Ordering::SeqCst), 1);
    assert_eq!(right_calls.load(Ordering::SeqCst), 1);

    let left = harness
        .get_by_label("Nothing goes to Jira before Create it.")
        .rect();
    let button = harness.get_by_label("Create it").rect();
    assert!(
        button.top() >= left.bottom() - 1.0,
        "{left:?} vs {button:?}"
    );
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, 100.0)),
    );
}

fn find_text<'a>(shape: &'a Shape, needle: &str) -> Option<&'a egui::epaint::TextShape> {
    match shape {
        Shape::Text(text) if text.galley.text().contains(needle) => Some(text),
        Shape::Vec(shapes) => shapes.iter().find_map(|one| find_text(one, needle)),
        _ => None,
    }
}

#[test]
fn wrap_mode_wraps_long_left_text_inside_left_room_instead_of_truncating() {
    let width = 500.0;
    let height = 120.0;
    let message = "Automatic reviews are paused until tomorrow morning because the daily quota ran out, so new pull requests wait in the queue.";
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, height))
        .build_ui(move |ui| {
            let right_w = SplitRow::link_w(ui, "Got it", false);
            SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
                ui,
                |ui| {
                    ui.label(message);
                },
                |ui| {
                    let _ = widgets::link(ui, "Got it", false);
                },
            );
        });
    harness.run();
    let output = harness.output();
    let text = output
        .shapes
        .iter()
        .find_map(|clipped| find_text(&clipped.shape, "Automatic reviews"))
        .expect("left label text shape");
    assert!(!text.galley.elided, "expected wrapping, got elided");
    assert!(
        text.galley.rows.len() >= 2,
        "expected >= 2 wrapped rows, got {}",
        text.galley.rows.len()
    );
    assert!(text.galley.text().contains("in the queue."));

    let left = harness.get_by_label(message).rect();
    let right = harness.get_by_label("Got it").rect();
    assert!(
        right.top() < left.top() + theme::ROW,
        "right {right:?} should stay on row 1 alongside left {left:?}"
    );
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, height)),
    );
}

#[test]
fn density_tiers_match_breakpoints() {
    assert_eq!(Density::of(359.0), Density::Compact);
    assert!(Density::of(359.0).is_compact());
    assert!(!Density::of(359.0).is_wide());

    assert_eq!(Density::of(360.0), Density::Medium);
    assert!(!Density::of(360.0).is_compact());
    assert!(!Density::of(360.0).is_wide());

    assert_eq!(Density::of(559.0), Density::Medium);
    assert_eq!(Density::of(560.0), Density::Wide);
    assert!(Density::of(560.0).is_wide());
}

#[test]
fn an_outside_link_is_as_wide_as_its_row_keeps_for_it() {
    let mut harness = prw_ui::kit_harness::builder(
        &prw_ui::theme::SPRING_NIGHT,
        prw_ui::fonts::SystemFont::install,
    )
    .with_size(vec2(400.0, 60.0))
    .build_ui_state(
        |ui, kept: &mut f32| {
            *kept = SplitRow::link_w(ui, "Report a bug", true);
            let _ = widgets::link(ui, "Report a bug", true);
        },
        0.0,
    );
    harness.run();
    let drawn = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| find_text(&clipped.shape, "Report a bug"))
        .expect("the link's words");
    assert_eq!(drawn.galley.text(), "Report a bug \u{2197}");
    assert!((drawn.galley.size().x - *harness.state()).abs() < 0.01);
    let named = harness.get_by_label("Report a bug").rect().width();
    assert!((named - *harness.state()).abs() < 0.05);
}
