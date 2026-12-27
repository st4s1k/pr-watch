use egui::epaint::RectShape;
use egui::{vec2, Context, Key, Shape};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use num_traits::ToPrimitive;
use prw_ui::dialogfoot::Press;
use prw_ui::question::{self, Answer, Question};
use prw_ui::theme::{self, SPRING_NIGHT};

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    prw_ui::kit_harness::semibold_as_regular(ctx);
    egui_extras::install_image_loaders(ctx);
}

struct Asked {
    first: bool,
    answer: Answer,
}

fn asking(first: bool) -> Harness<'static, Asked> {
    asking_kind(first, false)
}

fn asking_kind(first: bool, calm: bool) -> Harness<'static, Asked> {
    let lines = vec![
        "Its session closes.".to_string(),
        "Nothing of it was on GitHub.".to_string(),
    ];
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(480.0, 320.0))
        .build_ui_state(
            move |ui, asked: &mut Asked| {
                let ctx = ui.ctx().clone();
                let question = Question {
                    title: "Stop the review of api #230?",
                    lines: &lines,
                    yes: if calm {
                        Press::main("Stop")
                    } else {
                        Press::danger("Stop")
                    },
                };
                let answer = question::show(&ctx, question, asked.first);
                if answer != Answer::Waiting {
                    asked.answer = answer;
                }
            },
            Asked {
                first,
                answer: Answer::Waiting,
            },
        );
    harness.run();
    harness
}

#[test]
fn it_says_its_title_and_each_line() {
    let harness = asking(true);
    assert!(harness
        .query_by_label("Stop the review of api #230?")
        .is_some());
    assert!(harness.query_by_label("Its session closes.").is_some());
    assert!(harness
        .query_by_label("Nothing of it was on GitHub.")
        .is_some());
}

#[test]
fn the_red_button_answers_yes() {
    let mut harness = asking(true);
    harness.get_by_label("Stop").click();
    harness.run();
    assert_eq!(harness.state().answer, Answer::Yes);
}

#[test]
fn cancel_answers_no() {
    let mut harness = asking(true);
    harness.get_by_label("Cancel").click();
    harness.run();
    assert_eq!(harness.state().answer, Answer::No);
}

#[test]
fn escape_answers_no() {
    let mut harness = asking(true);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().answer, Answer::No);
}

#[test]
fn cancel_holds_the_focus_in_the_first_frame_only() {
    let first = asking(true);
    assert!(first.get_by_label("Cancel").accesskit_node().is_focused());
    let later = asking(false);
    assert!(!later.get_by_label("Cancel").accesskit_node().is_focused());
}

#[test]
fn nothing_is_answered_until_a_button_is_pressed() {
    let harness = asking(true);
    assert_eq!(harness.state().answer, Answer::Waiting);
}

fn painted_on_yes(harness: &Harness<'static, Asked>) -> Vec<RectShape> {
    let yes = harness.get_by_label("Stop").rect().expand(1.0);
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if yes.contains_rect(rect.rect) => Some(rect.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_danger_question_s_yes_has_the_red_edge_and_no_picture() {
    let harness = asking_kind(true, false);
    let red_edge = theme::tokens(&harness.ctx).red_edge;
    let painted = painted_on_yes(&harness);
    assert!(
        painted.iter().any(|rect| rect.stroke.color == red_edge),
        "no red edge in {painted:?}"
    );
    assert!(painted.iter().all(|rect| rect.brush.is_none()));
}

#[test]
fn a_calm_question_s_yes_is_painted_as_the_main_button() {
    let harness = asking_kind(true, true);
    let t = theme::tokens(&harness.ctx);
    let painted = painted_on_yes(&harness);
    assert!(
        painted.iter().any(|rect| rect.fill == t.main_fill),
        "no main fill in {painted:?}"
    );
    assert!(painted.iter().all(|rect| rect.stroke.color != t.red_edge));
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn a_calm_question_uses_the_main_button_and_keeps_cancel_focused() {
    let mut harness = asking_kind(true, true);
    assert!(harness.get_by_label("Cancel").accesskit_node().is_focused());
    let rect = harness.get_by_label("Stop").rect();
    let green = theme::tokens(&harness.ctx).green.to_array();
    let ppp = harness.ctx.pixels_per_point();
    let x = ((rect.left() + 3.0) * ppp).to_u32().unwrap_or_default();
    let y = (rect.center().y * ppp).to_u32().unwrap_or_default();
    let image = harness.render().expect("render calm question");
    assert_eq!(image.get_pixel(x, y).0, green);
    harness.get_by_label("Stop").click();
    harness.run();
    assert_eq!(harness.state().answer, Answer::Yes);
}

#[test]
fn question_keeps_off_the_edges_at_narrow_window_widths() {
    for width in [480.0, 340.0] {
        let lines = vec![
            "Its session closes and every local step stops at once without pushing anything."
                .to_string(),
        ];
        let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
            .with_size(vec2(width, 320.0))
            .build_ui(move |ui| {
                let ctx = ui.ctx().clone();
                let question = Question {
                    title: "Stop the review of api #230?",
                    lines: &lines,
                    yes: Press::danger("Stop"),
                };
                let _ = question::show(&ctx, question, true);
            });
        harness.run_steps(4);
        let title = harness.get_by_label("Stop the review of api #230?").rect();
        let style = harness.ctx.global_style();
        let outer = harness
            .output()
            .shapes
            .iter()
            .rev()
            .find_map(|clipped| match &clipped.shape {
                Shape::Rect(rect)
                    if rect.fill == style.visuals.window_fill
                        && rect.stroke == style.visuals.window_stroke
                        && rect.rect.contains_rect(title.expand(4.0)) =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .expect("painted question frame");
        let edge = theme::MODAL_EDGE - 1.0;
        assert!(
            outer.left() >= edge && outer.right() <= width - edge,
            "at {width}: {outer:?} is too close to the window edge"
        );
    }
}
