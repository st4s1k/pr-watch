use crate::common;
use crate::widthmatrix::TicketsHarness;

use common::fixed::ASKS_WORLD;
use common::{actions_world, ticket_row, waiting_world, world};
use eframe::egui::{self, epaint::Shape, Rect};
use egui_kittest::{kittest::Queryable, Harness};
use prw_types::StateVersion;
use prw_ui::{collision, theme};
use prw_window::folds::Folds;
use prw_window::pending::Pending;
use prw_window::rowactions::{RowAction, RowActions};
use prw_window::tickets::{TicketGroup, Tickets};

const NARROW: f32 = 400.0;
const MIDDLE: f32 = 620.0;
const WIDE: f32 = 1000.0;
const LONG_STATUS: &str = "Waiting for the shared environment";
const LONG_LINE: &str =
    "answer the question about the export before its plan is built, because the other team waits";

fn list(width: f32, tickets: Tickets, opened: &[&str]) -> Harness<'static, TicketsHarness> {
    let mut state = TicketsHarness::of(tickets);
    for key in opened {
        state.folds.keep(&Folds::ticket(key), true);
        state.folds.keep(&Folds::ticket_part(key, "plan"), true);
    }
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(width, 800.0))
        .build_ui_state(|ui, state: &mut TicketsHarness| state.show(ui), state);
    harness.run();
    harness
}

fn drawn<S>(harness: &Harness<'static, S>) -> Vec<Shape> {
    fn flat(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(many) => many.iter().for_each(|one| flat(one, out)),
            one => out.push(one.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        flat(&clipped.shape, &mut out);
    }
    out
}

fn words_at<S>(harness: &Harness<'static, S>, start: &str) -> Rect {
    drawn(harness)
        .iter()
        .find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text().starts_with(start) => {
                Some(text.visual_bounding_rect())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no words start with {start:?}"))
}

fn assert_apart(harness: &Harness<'static, TicketsHarness>, width: f32) {
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0)),
    );
}

#[test]
fn a_wrapped_line_leaves_no_hole_under_it() {
    let mut tickets = world();
    let row = ticket_row(&mut tickets, "API-40").expect("API-40 is a row");
    row.now.as_mut().expect("it has an owner line").text = LONG_LINE.into();
    let harness = list(NARROW, tickets, &[]);
    let wrapped = words_at(&harness, "You: answer the question");
    let next = words_at(&harness, "Lena Kim asks you");
    assert!(
        wrapped.height() > theme::SUB_ROW,
        "the line wraps: {wrapped:?}"
    );
    let gap = next.top() - wrapped.bottom();
    assert!(
        (0.0..theme::SUB_ROW / 2.0).contains(&gap),
        "{gap} px between the wrapped line and the next"
    );
}

#[test]
fn buttons_never_lie_over_a_rows_key_or_leave_its_title_no_room() {
    let mut tickets = actions_world();
    for key in ["API-201", "API-205", "API-206"] {
        ticket_row(&mut tickets, key).expect("a row").status = LONG_STATUS.into();
    }
    let harness = list(MIDDLE, tickets, &[]);
    assert_apart(&harness, MIDDLE);
    let mut statuses = Vec::new();
    for (key, title) in [
        ("API-201", "Audit log"),
        ("API-205", "Monthly usage"),
        ("API-206", "Export the"),
    ] {
        let link = harness.get_by_label(&format!("{key} \u{2197}")).rect();
        let words = words_at(&harness, title);
        let detail = harness
            .get_by_label(&format!("Open Detail for {key}"))
            .rect();
        assert!(words.left() > link.right(), "{key}: its title follows");
        assert!(words.width() >= 80.0, "{key}: its title shows {words:?}");
        assert!(
            detail.top() >= link.bottom() - theme::SMALL_GAP,
            "{key}: its buttons stand below {link:?}: {detail:?}"
        );
        statuses.push(detail.left());
    }
    let first = harness.get_by_label("Open Detail for API-203").rect();
    assert!(
        statuses
            .iter()
            .all(|left| (left - first.left()).abs() < 1.0),
        "the icons keep one column: {statuses:?} and {first:?}"
    );
}

#[test]
fn an_action_says_the_width_it_is_drawn_at() {
    let tickets = actions_world();
    let rows: Vec<_> = tickets
        .groups
        .iter()
        .flat_map(TicketGroup::all_rows)
        .cloned()
        .collect();
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(MIDDLE, 800.0))
        .build_ui(move |ui| {
            for row in &rows {
                let actions = RowActions::of(row, StateVersion(1));
                let worded = actions.iter().map(RowAction::worded);
                for action in actions.iter().cloned().chain(worded) {
                    let drawn = ui
                        .horizontal(|ui| action.show(ui, &Pending::default()))
                        .response
                        .rect
                        .width();
                    let said = action.width(ui);
                    assert!(
                        (drawn - said).abs() < 1.0,
                        "{action:?} is {drawn} wide and says {said}"
                    );
                }
            }
        });
    harness.run();
}

#[test]
fn an_opened_rows_detail_button_stays_in_its_column() {
    for width in [NARROW, WIDE] {
        let harness = list(width, actions_world(), &["API-202"]);
        let left = |key: &str| {
            harness
                .get_by_label(&format!("Open Detail for {key}"))
                .rect()
                .left()
        };
        assert!(
            (left("API-202") - left("API-201")).abs() < 1.0,
            "at {width}: {} and {}",
            left("API-202"),
            left("API-201")
        );
    }
}

#[test]
fn an_open_story_ends_with_the_line_a_closed_one_has() {
    let harness = list(WIDE, waiting_world(), &["API-31"]);
    let last = words_at(&harness, "Drop the old keys").bottom();
    let next = words_at(&harness, "Cache the price list").top();
    let hair = theme::SPRING_NIGHT.hair;
    let lines = drawn(&harness)
        .iter()
        .filter(|shape| {
            matches!(shape, Shape::LineSegment { points, stroke }
                if stroke.color == hair
                    && (points[0].y - points[1].y).abs() < 0.1
                    && (last..next).contains(&points[0].y))
        })
        .count();
    assert_eq!(lines, 1, "one line between {last} and {next}");
}

#[test]
fn a_cut_line_shows_all_its_words_on_hover() {
    let mut tickets = world();
    let row = ticket_row(&mut tickets, "WEB-9").expect("WEB-9 is a row");
    row.now.as_mut().expect("it has an owner line").text = LONG_LINE.into();
    let mut harness = list(NARROW, tickets, &[]);
    let line = words_at(&harness, "answer the question");
    assert!(harness.query_by_label(LONG_LINE).is_none());
    harness.hover_at(line.center());
    harness.run_steps(30);
    assert!(
        harness.query_all_by_label(LONG_LINE).next().is_some(),
        "the hover says the whole line"
    );
}

#[test]
fn an_opened_plans_content_starts_after_its_chevron() {
    let harness = list(WIDE, actions_world(), &["API-202"]);
    let title = words_at(&harness, "Plan \u{b7} 1 item").left();
    let content = words_at(&harness, "Fully automatic").left();
    assert!((title - content).abs() <= 1.0, "{title} and {content}");
}

#[test]
fn a_questions_words_stay_apart_when_the_pane_is_narrow() {
    let tickets = || Tickets::parse(ASKS_WORLD).expect("valid asks world");
    let harness = list(NARROW, tickets(), &[]);
    assert_apart(&harness, NARROW);
    let title = words_at(&harness, "A booking");
    let blocks = words_at(&harness, "Blocks AC 3");
    assert!(title.width() >= theme::TICKET_TITLE_MIN, "{title:?}");
    assert!(blocks.top() >= title.bottom(), "{title:?} and {blocks:?}");
    assert!(
        blocks.left() >= 0.0 && blocks.right() <= NARROW,
        "{blocks:?}"
    );
    let wide = list(WIDE, tickets(), &[]);
    let title = words_at(&wide, "A booking");
    let blocks = words_at(&wide, "Blocks AC 3");
    assert!((title.center().y - blocks.center().y).abs() < 2.0);
}
