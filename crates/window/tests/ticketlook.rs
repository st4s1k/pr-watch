use crate::common;
use crate::look;
use crate::widthmatrix::TicketsHarness;

use common::fixed::{ASKS_WORLD, REVIEWS_WORLD, STEPS_TICKETS_WORLD, WORLD};
use common::painted::{painted, shapes, starting};
use common::windowed::served;
use common::{actions_world, stages_world, ticket_row, waiting_world, world};
use eframe::egui::{self, epaint::Shape, Rect};
use egui_kittest::{
    kittest::{self, Queryable},
    Harness,
};
use prw_types::StateVersion;
use prw_ui::{collision, theme};
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::pending::Pending;
use prw_window::rowactions::{RowAction, RowActions, Show};
use prw_window::tickets::{Decision, TicketGroup, Tickets};
use prw_window::tool::Tool;

const NARROW: f32 = 400.0;
const MIDDLE: f32 = 620.0;
const WIDE: f32 = 1000.0;
const LONG_STATUS: &str = "Waiting for the shared environment";
const LONG_LINE: &str =
    "answer the question about the export before its plan is built, because the other team waits";

pub(crate) fn list(
    width: f32,
    tickets: Tickets,
    opened: &[&str],
) -> Harness<'static, TicketsHarness> {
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

pub(crate) fn detail_of(
    name: &str,
    tickets: &'static str,
    key: &str,
    width: f32,
) -> Harness<'static, App> {
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let key = key.to_owned();
    look::pane_window_with(
        name,
        Pane::Tickets,
        egui::vec2(width, 900.0),
        served(prs, tickets, REVIEWS_WORLD),
        move |app| {
            app.state.tickets.show_row(key);
            app.frame.open_tool(Tool::Detail);
            app.focus_pane(Pane::Detail);
        },
    )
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
    let wrapped = common::painted::starting(&harness, "You: answer the question");
    let next = common::painted::starting(&harness, "Lena Kim asks you");
    assert!(
        wrapped.rect.height() > theme::SUB_ROW,
        "the line wraps: {:?}",
        wrapped.rect
    );
    let gap = next.rect.top() - wrapped.rect.bottom();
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
        let words = starting(&harness, title).rect;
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
        statuses.iter().all(|left| (left - statuses[0]).abs() < 1.0),
        "rows with equal status keep one column: {statuses:?}"
    );
    assert!(
        first.left() > statuses[0],
        "shorter status packs right without blank status gap: {first:?} vs {}",
        statuses[0]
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
            (left("API-202") - left("API-203")).abs() < 1.0,
            "at {width}: {} and {}",
            left("API-202"),
            left("API-203")
        );
    }
}

#[test]
fn an_open_story_ends_with_the_line_a_closed_one_has() {
    let harness = list(WIDE, waiting_world(), &["API-31"]);
    let last = starting(&harness, "Drop the old keys").rect.bottom();
    let next = starting(&harness, "Cache the price list").rect.top();
    let hair = theme::SPRING_NIGHT.hair;
    let lines = shapes(&harness.output().shapes)
        .into_iter()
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
    let line = starting(&harness, "answer the question").rect;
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
    let title = starting(&harness, "Plan \u{b7} 1 item").rect.left();
    let content = starting(&harness, "Fully automatic").rect.left();
    assert!((title - content).abs() <= 1.0, "{title} and {content}");
}

#[test]
fn a_questions_words_stay_apart_when_the_pane_is_narrow() {
    let tickets = || Tickets::parse(ASKS_WORLD).expect("valid asks world");
    let harness = list(NARROW, tickets(), &[]);
    assert_apart(&harness, NARROW);
    let title = starting(&harness, "A booking").rect;
    let blocks = starting(&harness, "Blocks AC 3").rect;
    assert!(title.width() >= theme::TICKET_TITLE_MIN, "{title:?}");
    assert!(blocks.top() >= title.bottom(), "{title:?} and {blocks:?}");
    assert!(
        blocks.left() >= 0.0 && blocks.right() <= NARROW,
        "{blocks:?}"
    );
    let wide = list(WIDE, tickets(), &[]);
    let title = starting(&wide, "A booking").rect;
    let blocks = starting(&wide, "Blocks AC 3").rect;
    assert!((title.center().y - blocks.center().y).abs() < 2.0);
}

#[test]
fn the_words_of_mixed_steps_start_at_one_left_edge() {
    let harness = detail_of("look-steps.json", STEPS_TICKETS_WORLD, "API-230", 1600.0);
    let agent = starting(&harness, "Build the cap").rect.left();
    let you = starting(&harness, "Check the cap on staging").rect.left();
    assert!((agent - you).abs() <= 1.0, "{agent} and {you}");
}

#[test]
fn the_decisions_words_start_at_one_left_edge() {
    let mut tickets = stages_world();
    let says = ["The first words", "The second words"];
    ticket_row(&mut tickets, "API-212")
        .and_then(|row| row.side.as_mut())
        .expect("the story has a side")
        .decisions = ["2026-11-11", "2026-08-28"]
        .into_iter()
        .zip(says)
        .map(|(at, says)| Decision {
            at: at.into(),
            says: says.into(),
            ..Decision::default()
        })
        .collect();
    let (mut harness, _, _) = common::window_answering("look-decisions.json", vec![Ok(tickets)]);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.state_mut().state.tickets.show_row("API-212".into());
    harness
        .state_mut()
        .state
        .folds
        .keep(&Folds::ticket_part("API-212", "decisions"), true);
    harness.run_steps(6);
    let [first, second] = says.map(|words| starting(&harness, words).rect.left());
    assert!((first - second).abs() <= 0.5, "{first} and {second}");
}

#[test]
fn a_tickets_facts_wrap_from_the_left_edge_with_no_hole() {
    let mut value: serde_json::Value =
        serde_json::from_str(common::fixed::STAGES_TICKETS_WORLD).expect("a valid tickets world");
    let row = value
        .pointer_mut("/groups/0/rows/0")
        .expect("the first row");
    row["status"] = LONG_STATUS.into();
    row["side"]["assignee"] = "Sam Ortiz of the platform group".into();
    row["side"]["sprint"] = "Sprint 24 of the platform group".into();
    let tickets = Box::leak(value.to_string().into_boxed_str());
    let harness = detail_of("look-facts.json", tickets, "API-212", 700.0);
    let left = starting(&harness, "Refunds for lost parcels").rect.left();
    let lines: Vec<_> = painted(&harness)
        .into_iter()
        .filter(|text| text.words.contains("Sam Ortiz of"))
        .flat_map(|text| text.rows)
        .collect();
    assert!(lines.len() > 1, "the facts wrap: {lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.words.contains("\u{2191}\u{a0}High")),
        "the arrow stays by its word: {lines:?}"
    );
    for pair in lines.windows(2) {
        let above = &pair[0].rect;
        let line = &pair[1];
        assert!(
            (line.rect.left() - left).abs() <= 1.0,
            "{:?} at {:?}",
            line.words,
            line.rect
        );
        let step = line.rect.center().y - above.center().y;
        assert!(step <= theme::ROW, "{step} px down to {:?}", line.words);
    }
}

#[test]
fn a_tickets_priority_stands_level_with_its_status() {
    let world = common::fixed::STAGES_TICKETS_WORLD;
    let harness = detail_of("look-level.json", world, "API-212", 1600.0);
    let priority = starting(&harness, " \u{b7} \u{2191}").visual_rect;
    let status = painted(&harness)
        .into_iter()
        .filter(|text| text.words == "In Progress")
        .map(|text| text.visual_rect)
        .find(|rect| rect.right() < priority.left() && priority.left() - rect.right() < theme::ROW)
        .expect("the status before the priority");
    let off = priority.bottom() - status.bottom();
    assert!(off.abs() <= 1.0, "{off} px off the status");
}

fn stages_of(key: &str, width: f32) -> Harness<'static, App> {
    let mut harness = detail_of(
        "look-stages.json",
        common::fixed::STAGES_TICKETS_WORLD,
        "API-212",
        width,
    );
    harness.state_mut().state.show = Some(Show::Stages(key.into()));
    harness.run_steps(4);
    harness
}

fn stages_of_the_pr(width: f32) -> Harness<'static, App> {
    let mut harness = stages_of("API-214", width);
    for words in ["PR open", "api #195"] {
        harness.get_by_label(words).click();
        harness.run_steps(4);
    }
    harness
}

fn boxes(harness: &Harness<'static, App>) -> Vec<Rect> {
    harness
        .query_all(kittest::by().predicate(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("Stage "))
        }))
        .map(|node| node.rect())
        .collect()
}

#[test]
fn a_narrow_stages_dialog_puts_its_map_under_the_list() {
    for width in [480.0, 700.0] {
        let harness = stages_of("API-212", width);
        let close = harness.get_by_label("Close Stages").rect();
        let list = harness.get_by_label("API-217").rect();
        let fit = harness.get_by_label("Fit").rect();
        assert!(fit.right() <= close.right() + 1.0, "{fit:?} at {width}");
        assert!(
            list.width() > width * 0.8,
            "the list is {list:?} at {width}"
        );
        for one in boxes(&harness) {
            assert!(one.top() >= fit.top(), "{one:?} at {width}");
        }
    }
}

#[test]
fn a_wide_stages_dialog_keeps_its_list_beside_the_map() {
    let harness = stages_of("API-212", 1100.0);
    let list = harness.get_by_label("API-213").rect();
    assert!(boxes(&harness).iter().all(|one| one.left() >= list.right()));
}

#[test]
fn a_maps_words_stay_inside_their_box_at_any_width() {
    for width in [480.0, 700.0, 1100.0, 1600.0] {
        for open in [|width| stages_of("API-212", width), stages_of_the_pr] {
            let harness = open(width);
            let boxes = boxes(&harness);
            assert_ne!(boxes.len(), 0, "the map is drawn at {width}");
            for text in painted(&harness) {
                let words = text.rect;
                for one in &boxes {
                    if one.contains(words.left_center()) {
                        assert!(
                            words.right() <= one.right() + 1.0,
                            "{:?} {words:?} leaves {one:?} at {width}",
                            text.words
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_legends_marks_stand_by_their_own_words_and_none_is_cut() {
    const LEGEND: [&str; 5] = [
        "done",
        "now, waits",
        "now, running",
        "to go",
        "faint: not on its way",
    ];
    for width in [480.0, 700.0, 1100.0] {
        let harness = stages_of_the_pr(width);
        let edge = harness.get_by_label("Close Stages").rect().right();
        let places = LEGEND.map(|words| starting(&harness, words).rect);
        for (words, place) in LEGEND.iter().zip(places) {
            assert!(place.right() <= edge + 1.0, "{words} at {place:?}, {width}");
        }
        for pair in places.windows(2) {
            let same_line = (pair[0].center().y - pair[1].center().y).abs() < 1.0;
            let gap = pair[1].left() - pair[0].right();
            let mark = theme::MARK_BOX + theme::SMALL_GAP;
            assert!(!same_line || gap <= theme::WIDE_GAP + mark + 2.0, "{gap}");
        }
        let (to_go, faint) = (places[3], places[4]);
        let gap = faint.left() - to_go.right();
        assert!(
            gap < 0.0 || gap <= theme::WIDE_GAP + 2.0,
            "{gap} px of nothing before the words with no mark"
        );
    }
}
