use crate::common;
use eframe::egui::{self, accesskit::Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::donebutton::{rows, since};
use prw_dev::lanehead::LaneHead;
use prw_dev::read::lanes;
use prw_dev::reader::done::{DoneRow, LaneDone};
use prw_dev::{donebutton, runners, Board};
use serde_json::{json, Value};

fn row() -> DoneRow {
    DoneRow {
        day: "11-19 10:00".into(),
        title: "T".into(),
        sha: String::new(),
        sonar: String::new(),
        md: String::new(),
        size: String::new(),
        priority: prw_dev::reader::items::Priority::Medium,
    }
}

fn done(n: usize) -> Value {
    json!(LaneDone::Ok(vec![row(); n]))
}

fn world() -> Value {
    json!({
        "done": {"queue": done(2), "bugs": done(0), "testfix": done(1), "tools": done(3), "refactor": done(0)},
        "doneMarks": {"queue": "2026-11-19 09:30", "bugs": "2026-11-18 17:05", "tools": null}
    })
}

#[test]
fn n_is_the_sum_of_the_lanes() {
    assert_eq!(LaneHead::done_total(&lanes(&world())), Some(6));
}

#[test]
fn one_lane_not_read_makes_it_unknown() {
    let mut r = world();
    r["done"]["bugs"] = Value::Null;
    assert_eq!(LaneHead::done_total(&lanes(&r)), None);
}

#[test]
fn rows_are_in_lane_order_with_marks_in_words() {
    let got = rows(&world(), &lanes(&world()), "2026-11-19");
    let said: Vec<_> = got
        .iter()
        .map(|r| (r.lane, r.done, r.since.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("App features", Some(2), "since 09:30"),
            ("App bugs", Some(0), "since 11-18 17:05"),
            ("Tests", Some(1), "never marked"),
            ("Tools", Some(3), "never marked"),
            ("Refactor", Some(0), "never marked"),
        ]
    );
}

#[test]
fn a_mark_from_today_shows_only_its_time() {
    assert_eq!(since(Some("2026-11-19 14:05"), "2026-11-19"), "since 14:05");
    assert_eq!(since(None, "2026-11-19"), "never marked");
}

fn single_line_button_max(ctx: &egui::Context) -> f32 {
    let style = ctx.global_style();
    let font = style.text_styles[&egui::TextStyle::Button].clone();
    let line = ctx.fonts_mut(|f| f.row_height(&font));
    (line + 2.0 * style.spacing.button_padding.y).max(style.spacing.interact_size.y) + 4.0
}

fn set_up(ctx: &egui::Context) {
    prw_dev::theme::style(ctx);
    prw_dev::fonts::Fonts::install(ctx);
    egui_extras::install_image_loaders(ctx);
}

#[test]
fn runners_head_keeps_pause_all_and_stop_all_on_one_line() {
    for width in [140.0, 220.0] {
        let mut harness = Harness::builder()
            .with_size(vec2(width, 220.0))
            .with_pixels_per_point(2.0)
            .with_context_setup(set_up)
            .build_ui_state(
                |ui, b: &mut Board| {
                    b.logic(ui.ctx());
                    runners::body(ui, b);
                },
                Board::new(common::saved()),
            );
        harness.run_steps(3);
        let max_h = single_line_button_max(&harness.ctx);
        for label in ["Stop all", "Pause all"] {
            let rect = harness.get_by_role_and_label(Role::Button, label).rect();
            assert!(
                rect.height() <= max_h,
                "{label} wrapped at {width} px: height {} > {max_h}",
                rect.height()
            );
        }
    }
}

#[test]
fn done_button_keeps_its_label_on_one_line() {
    for width in [60.0, 80.0] {
        let mut harness = Harness::builder()
            .with_size(vec2(width, 120.0))
            .with_pixels_per_point(2.0)
            .with_context_setup(set_up)
            .build_ui_state(
                |ui, b: &mut Board| {
                    b.logic(ui.ctx());
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Ok");
                        donebutton::show(ui, b);
                    });
                },
                Board::new(common::saved()),
            );
        harness.run_steps(3);
        let max_h = single_line_button_max(&harness.ctx);
        let rect = harness
            .query_all_by_role(Role::Button)
            .find(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.starts_with("Done"))
            })
            .expect("Done button")
            .rect();
        assert!(
            rect.height() <= max_h,
            "Done button wrapped at {width} px: height {} > {max_h}",
            rect.height()
        );
    }
}
