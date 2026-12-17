use crate::common;
use eframe::egui::{self, accesskit::Role, pos2, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_dev::controls::Controls;
use prw_dev::Board;

fn set_up(ctx: &egui::Context) {
    prw_ui::theme::install(ctx, &prw_ui::theme::SPRING_NIGHT);
    prw_dev::fonts::Fonts::install(ctx);
    egui_extras::install_image_loaders(ctx);
}

fn hover_until_tip(harness: &mut Harness<'_, Board>, pos: egui::Pos2, tip: &str) {
    harness.hover_at(pos);
    harness.run_steps(6);
    assert!(
        harness.query_by_label_contains(tip).is_some(),
        "expected tooltip {tip:?} to open on hover"
    );
}

fn check_click_hides_then_rehover_shows(
    label: &str,
    tip: &str,
    draw: impl FnMut(&mut egui::Ui, &mut Board),
) {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 140.0))
        .build_ui_state(draw, Board::new(common::saved()));
    harness.run_steps(2);
    let pos = harness
        .get_by_role_and_label(Role::Button, label)
        .rect()
        .center();
    hover_until_tip(&mut harness, pos, tip);
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run_steps(2);
    harness.hover_at(pos + vec2(1.0, 0.0));
    harness.run_steps(6);
    assert!(
        harness.query_by_label_contains(tip).is_none(),
        "tooltip stayed open after clicking {label}"
    );
    harness.hover_at(pos2(300.0, 120.0));
    harness.run_steps(2);
    hover_until_tip(&mut harness, pos, tip);
}

#[test]
fn clicking_worded_session_hides_its_tooltip_until_a_new_hover() {
    check_click_hides_then_rehover_shows(
        "Session",
        "Shows the session's steps under this card.",
        |ui, b| {
            Controls::session(ui, b, "dig", None, true);
        },
    );
}

#[test]
fn clicking_quiet_session_hides_its_tooltip_until_a_new_hover() {
    check_click_hides_then_rehover_shows(
        "Session",
        "Shows the session's steps under this card.",
        |ui, b| {
            Controls::session(ui, b, "app", None, false);
        },
    );
}

#[test]
fn clicking_log_hides_its_tooltip_until_a_new_hover() {
    check_click_hides_then_rehover_shows(
        "Log",
        "Shows the runners' last log lines under this card.",
        |ui, b| {
            Controls::log(ui, b, "", false);
        },
    );
}

#[test]
fn clicking_tests_job_log_hides_its_tooltip_until_a_new_hover() {
    check_click_hides_then_rehover_shows(
        "Log",
        "Shows the tests job's log of this release.",
        |ui, b| {
            Controls::log(ui, b, "tests job", false);
        },
    );
}
