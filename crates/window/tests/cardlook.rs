use crate::common;
use crate::ticketlook::{detail_of, list};

use common::fixed::ASKS_WORLD;
use common::painted::{find, painted, Painted};
use common::ticket_row;
use eframe::egui::{self, Rect, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use prw_types::StateVersion;
use prw_ui::theme;
use prw_window::cardquestion::CardQuestions;
use prw_window::folds::Folds;
use prw_window::neededcard::NeededCard;
use prw_window::pending::Pending;
use prw_window::ticketasks::{NeededAnswer, TicketAsks};
use prw_window::tickets::{TicketRow, Tickets};

const PANE_WIDTHS: [f32; 2] = [400.0, 1100.0];
const STEPS: &str = "Ticket steps";

fn asks_world() -> Tickets {
    Tickets::parse(ASKS_WORLD).expect("valid asks world fixture")
}

fn bar_parts<S>(harness: &Harness<'static, S>) -> Vec<Rect> {
    let bar = harness.get_by_label_contains(STEPS).rect();
    let mut parts: Vec<Rect> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(part) if bar.expand(0.5).contains_rect(part.rect) => Some(part.rect),
            _ => None,
        })
        .collect();
    parts.sort_by(|one, next| one.left().total_cmp(&next.left()));
    parts
}

fn step_names<S>(harness: &Harness<'static, S>) -> Vec<Painted> {
    let bar = harness.get_by_label_contains(STEPS).rect();
    let below = bar.bottom()..bar.bottom() + theme::ROW + theme::ROW_GAP;
    let mut names: Vec<Painted> = painted(harness)
        .into_iter()
        .filter(|text| below.contains(&text.rect.center().y) && text.ink_left >= bar.left() - 1.0)
        .collect();
    names.sort_by(|one, next| one.rect.left().total_cmp(&next.rect.left()));
    names
}

fn each_name_under_its_part<S>(harness: &Harness<'static, S>, place: &str) {
    let parts = bar_parts(harness);
    let names = step_names(harness);
    let words: Vec<&str> = names.iter().map(|name| name.words.as_str()).collect();
    assert_eq!(
        words,
        ["Read \u{2713}", "Plan", "Build", "Test", "PR"],
        "{place}"
    );
    assert_eq!(parts.len(), names.len(), "{place}");
    for (part, name) in parts.iter().zip(&names) {
        assert!(
            (name.ink_left - part.left()).abs() <= 1.0,
            "{place}: {} starts at {}, its part at {}",
            name.words,
            name.ink_left,
            part.left()
        );
    }
}

#[test]
fn each_steps_name_stands_under_its_part() {
    for width in PANE_WIDTHS {
        let card = list(width, asks_world(), &["API-303"]);
        each_name_under_its_part(&card, &format!("card at {width}"));
        let detail = detail_of("steps-under-parts", ASKS_WORLD, "API-303", width);
        each_name_under_its_part(&detail, &format!("Detail at {width}"));
    }
}

#[test]
fn a_long_step_name_is_cut_at_its_part_and_says_itself_on_hover() {
    const LONG: &str = "Waiting for the shared environment of the other team";
    for width in PANE_WIDTHS {
        let mut tickets = asks_world();
        let row = ticket_row(&mut tickets, "API-303").expect("API-303 is a row");
        row.work.as_mut().expect("it has steps").parts[1].name = LONG.into();
        let mut harness = list(width, tickets, &["API-303"]);
        let names = step_names(&harness);
        assert_eq!(names.len(), 5, "{width}");
        assert!(names[1].cut, "{width}: {:?}", names[1]);
        for pair in names.windows(2) {
            assert!(
                pair[1].rect.left() - pair[0].rect.right() >= theme::SMALL_GAP - 0.5,
                "{width}: {:?} runs into {:?}",
                pair[0],
                pair[1]
            );
        }
        let whole = |harness: &Harness<'static, _>| {
            painted(harness)
                .iter()
                .filter(|text| text.words == LONG && !text.cut)
                .count()
        };
        assert_eq!(whole(&harness), 0, "{width}");
        harness.hover_at(names[1].rect.center());
        harness.run_steps(40);
        assert_eq!(whole(&harness), 1, "{width}");
    }
}

fn asking_row() -> TicketRow {
    let mut tickets = asks_world();
    let asked = ticket_row(&mut tickets, "API-301").expect("API-301 is a row");
    let questions = asked
        .card
        .as_ref()
        .expect("API-301 has a card")
        .questions
        .clone();
    let row = ticket_row(&mut tickets, "API-303").expect("API-303 is a row");
    let card = row.card.as_mut().expect("API-303 has a card");
    card.questions = questions;
    card.questions[0].key.clone_from(&row.key);
    card.dialog.as_mut().expect("API-303 has a dialog").of = 3;
    row.clone()
}

fn questions(width: f32, row: TicketRow) -> Harness<'static, ()> {
    let pending = Pending::default();
    let (mut folds, mut asks) = (Folds::default(), TicketAsks::default());
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(width, 600.0))
        .build_ui(move |ui| {
            let card = row.card.as_ref().expect("the row has a card");
            let questions = CardQuestions {
                row: &row,
                version: StateVersion::new(1),
                pending: &pending,
            };
            let _ = questions.show(ui, card, &mut folds, &mut asks);
        });
    harness.run_steps(4);
    harness
}

#[test]
fn a_question_stands_as_near_its_heading_in_a_window_as_in_a_note() {
    for width in PANE_WIDTHS {
        let row = asking_row();
        let note = row.card.as_ref().expect("a card").questions[0].text.clone();
        let harness = questions(width, row);
        let under = |heading: &str, words: &str| {
            let words = common::painted::starting(&harness, words);
            words.baseline - find(&harness, heading).baseline
        };
        let window = under("In its window", "Which branch should the PR target?");
        let note = under("Question", &note);
        assert!((window - note).abs() <= 1.0, "{width}: {window} and {note}");
    }
}

#[test]
fn a_questions_count_wraps_with_its_words() {
    const LONG: &str = "Which branch should the PR of the refund after check-in target?";
    let mut row = asking_row();
    let dialog = row.card.as_mut().and_then(|card| card.dialog.as_mut());
    dialog.expect("a dialog").text = LONG.into();
    let harness = questions(400.0, row);
    let question = find(&harness, &format!("{LONG} \u{b7} 1 of 3"));
    assert_eq!(question.lines, 2, "{question:?}");
}

fn wears_semibold<S>(harness: &Harness<'static, S>, words: &str) {
    let drawn = find(harness, words);
    assert_eq!(drawn.font, theme::semibold(theme::BODY), "{words}");
}

#[test]
fn the_headings_and_the_step_that_is_now_are_semibold() {
    let asked = questions(1100.0, asking_row());
    wears_semibold(&asked, "Question");
    wears_semibold(&asked, "In its window");

    let card = list(1100.0, asks_world(), &["API-303"]);
    let plans: Vec<Painted> = painted(&card)
        .into_iter()
        .filter(|text| text.words == "Plan" && text.font.size >= theme::BODY)
        .collect();
    assert_eq!(plans.len(), 2, "the step and the heading: {plans:?}");
    for plan in plans {
        assert_eq!(plan.font, theme::semibold(theme::BODY));
    }

    let needed = serde_json::from_str::<NeededAnswer>(include_str!("worlds/needed.json"))
        .expect("valid needed world fixture");
    let ask = needed.asks[0].clone();
    let what = ask.what.clone();
    let mut asks = TicketAsks::default();
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(1100.0, 300.0))
        .build_ui(move |ui| {
            NeededCard {
                ask: &ask,
                depth: 0,
            }
            .show(ui, &mut asks);
        });
    harness.run_steps(4);
    wears_semibold(&harness, "A ticket is needed");
    wears_semibold(&harness, &what);
}
