use crate::minepictures;
use crate::mineshape::{
    close, drawn, no_word_over_another, one, shapes, starting, window, CLOSE_TO, LONG, LONG_REPO,
};
use eframe::egui::{Rect, Shape};
use egui_kittest::kittest::NodeT;
use egui_kittest::Harness;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::handsteps::HandSteps;
use prw_window::lastread::LastRead;
use prw_window::myprs::MyPrs;
use prw_window::tool::Tool;

const PICKED: &str = "api#221";

fn card_window(name: &str, width: f32, data: MyPrs) -> Harness<'static, App> {
    window(name, width, data, |app| {
        app.state.selected = Some(PICKED.into());
        app.frame.open_tool(Tool::Detail);
        for part in ["row f1", "review", "auto", "plan"] {
            app.state.folds.keep(&Folds::part(PICKED, part), true);
        }
    })
}

#[test]
fn a_long_session_name_leaves_detail_where_it_was() {
    let left_of = |name: &str, session: &str| {
        let mut data = minepictures::world();
        data.band.cards[0].tell.as_mut().unwrap().name = session.into();
        let harness = card_window(name, 700.0, data);
        starting(&drawn(&harness), "Not ready").left()
    };
    let short = left_of("shape-session-short", "API-12-api-fix");
    let long = left_of(
        "shape-session-long",
        "API-12-api-fix-with-a-very-long-session-name",
    );
    assert!(close(short, long), "short {short}, long {long}");
}

#[test]
fn long_hand_steps_are_read_whole_inside_detail() {
    for width in [480.0, 1100.0] {
        for tickable in [false, true] {
            let mut data = minepictures::world();
            data.band.cards[0].hand = Some(
                serde_json::from_value::<HandSteps>(serde_json::json!({
                    "word": "Left for you", "done": false, "tickable": tickable,
                    "steps": [{"text": LONG, "ticked": false}],
                }))
                .unwrap(),
            );
            let harness = card_window("shape-hand", width, data);
            let texts = drawn(&harness);
            let step = texts
                .iter()
                .rfind(|text| text.words == LONG)
                .expect("the step");
            let edge = starting(&texts, "#221").right();
            assert!(
                step.rect.right() <= edge + CLOSE_TO,
                "{width}: {:?} passes {edge}",
                step.rect
            );
        }
    }
}

#[test]
fn the_caret_of_a_card_row_stands_clear_of_its_mark() {
    let harness = card_window("shape-caret", 1100.0, minepictures::world());
    let row = starting(&drawn(&harness), "Backoff jitter drops below zero");
    let near = |rect: Rect| {
        rect.right() <= row.left()
            && rect.left() > row.left() - 2.0 * theme::ICON_BUTTON.x
            && close(rect.center().y, row.center().y)
    };
    let mut halo = f32::INFINITY;
    let mut caret = f32::NEG_INFINITY;
    for shape in shapes(&harness.output().shapes) {
        let rect = shape.visual_bounding_rect();
        match shape {
            Shape::Circle(_) if near(rect) => halo = halo.min(rect.left()),
            Shape::Path(_) if near(rect) => caret = caret.max(rect.center().x + theme::CARET / 2.0),
            _ => {}
        }
    }
    assert!(halo.is_finite() && caret.is_finite(), "{halo} {caret}");
    assert!(halo >= caret, "{caret} to {halo}");
}

#[test]
fn the_card_state_and_calls_start_under_the_title() {
    let harness = card_window("shape-calls", 1600.0, minepictures::world());
    let texts = drawn(&harness);
    let head = starting(&texts, "api \u{b7} 142 lines");
    let calls = texts
        .iter()
        .filter(|text| text.words.starts_with("needs your call"))
        .find(|text| text.rect.top() > head.top() && text.rect.left() >= head.left())
        .expect("the calls in Detail");
    assert!(close(calls.rect.left(), head.left()), "{:?}", calls.rect);
}

#[test]
fn a_long_card_title_takes_two_lines_and_its_byline_breaks_between_facts() {
    let mut data = minepictures::world();
    let card = &mut data.band.cards[0];
    card.title = LONG.into();
    card.repo = LONG_REPO.into();
    card.last_read = Some(LastRead {
        age: "2 h".into(),
        when: "Mon 12:40".into(),
    });
    for width in [480.0, 1100.0] {
        let harness = card_window("shape-title", width, data.clone());
        let texts = drawn(&harness);
        let byline = one(&texts, &format!("{LONG_REPO} \u{b7} 142 lines"));
        let title = texts
            .iter()
            .filter(|text| text.words == LONG)
            .find(|text| close(text.rect.left(), byline.rect.left()))
            .expect("the title");
        assert_eq!(title.lines.len(), 2, "{width}");
        for line in &byline.lines {
            let line = line.replace('\u{a0}', " ");
            assert!(!line.starts_with('\u{b7}'), "{width}: {:?}", byline.lines);
            assert_ne!(line.trim(), "h", "{width}: {:?}", byline.lines);
        }
    }
}

#[test]
fn a_switch_that_cannot_be_pressed_keeps_its_name_readable() {
    let harness = card_window("shape-switch", 1100.0, minepictures::world());
    let texts = drawn(&harness);
    let name = one(&texts, "Auto-push");
    assert_eq!(name.ink, theme::tokens(&harness.ctx).faint);
    assert!(!name.faded);
}

#[test]
fn the_criteria_of_a_review_start_at_one_edge() {
    let harness = card_window("shape-criteria", 1100.0, minepictures::world());
    let texts = drawn(&harness);
    let first = one(&texts, "Caps retries").ink_left;
    let second = one(&texts, "Preserves idempotency").ink_left;
    assert!(close(first, second), "{first} against {second}");
}

#[test]
fn an_open_review_says_its_summary_once() {
    let harness = card_window("shape-summary", 1100.0, minepictures::world());
    let texts = drawn(&harness);
    let said = texts
        .iter()
        .filter(|text| text.words.starts_with("Upload retry backoff"));
    assert_eq!(said.count(), 1);
}

#[test]
fn a_cut_blocker_says_its_whole_title_on_hover() {
    let mut data = minepictures::world();
    let fold = data.band.cards[0].fold.as_mut().unwrap();
    let row = fold.rows.iter_mut().find(|row| row.id == "f1").unwrap();
    row.title = LONG.into();
    let mut harness = card_window("shape-hover", 700.0, data);
    let cut = starting(&drawn(&harness), LONG);
    assert_eq!(whole(&harness), 0);
    harness.hover_at(cut.center());
    harness.run_steps(40);
    assert_eq!(whole(&harness), 1);
}

fn whole(harness: &Harness<'_, App>) -> usize {
    harness
        .root()
        .children_recursive()
        .filter(|node| {
            let node = node.accesskit_node();
            node.value().is_some_and(|said| said == LONG)
        })
        .count()
}

#[test]
fn a_card_draws_no_word_over_another() {
    for width in [480.0, 700.0, 1100.0, 1600.0] {
        let card = card_window("shape-card", width, minepictures::world());
        no_word_over_another("card", width, &card);
    }
}
