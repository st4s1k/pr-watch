use egui::{vec2, Context, FontDefinitions, FontFamily, Key};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::question::{self, Answer, Question};
use prw_ui::theme::{self, SEMIBOLD, SPRING_NIGHT};

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    let mut defs = FontDefinitions::default();
    let regular = defs.families[&FontFamily::Proportional].clone();
    defs.families
        .insert(FontFamily::Name(SEMIBOLD.into()), regular);
    ctx.set_fonts(defs);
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
                    words: "Stop",
                    icon: (!calm).then(|| Icon::Cross.image(theme::ICON)),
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
