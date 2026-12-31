use crate::common;
use crate::common::fixed::{CLAIMED_WORLD, WAITING_WORLD};
use crate::common::painted::{painted, starting};
use crate::ticketlook::list;
use common::{ticket_row, world};
use eframe::egui::{self, epaint::Shape, Pos2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_window::blockedline::BlockedLine;
use prw_window::folds::Folds;
use prw_window::pending::Pending;
use prw_window::ticketdetail::TicketDetail;
use prw_window::ticketlist::TicketsState;
use prw_window::tickets::{CardQuestion, OwnerLine, TicketCard, Tickets};
use serde_json::json;

struct DetailHarness {
    tickets: TicketsState,
    folds: Folds,
    pending: Pending,
}

fn detail_of(tickets: Tickets, key: &str, width: f32) -> Harness<'static, DetailHarness> {
    let mut state = DetailHarness {
        tickets: TicketsState::new(),
        folds: Folds::default(),
        pending: Pending::default(),
    };
    state.tickets.answer = Some(tickets);
    state.tickets.picked = Some(key.to_owned());
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(width, 900.0))
        .build_ui_state(
            |ui, state: &mut DetailHarness| {
                let mut asking = None;
                let mut starting = None;
                let mut claim_wanted = None;
                let mut watch = None;
                let mut show = None;
                let mut pressed = None;
                TicketDetail {
                    tickets: &mut state.tickets,
                    folds: &mut state.folds,
                    pending: &state.pending,
                    asking: &mut asking,
                    starting: &mut starting,
                    claim_wanted: &mut claim_wanted,
                    watch: &mut watch,
                    show: &mut show,
                    pressed: &mut pressed,
                }
                .ui(ui);
            },
            state,
        );
    harness.run_steps(3);
    harness
}

fn flat_shapes<S>(harness: &Harness<'static, S>) -> Vec<Shape> {
    fn walk(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(many) => many.iter().for_each(|one| walk(one, out)),
            one => out.push(one.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

fn circles<S>(harness: &Harness<'static, S>) -> Vec<(Pos2, f32)> {
    flat_shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Circle(circle) => Some((circle.center, circle.radius)),
            _ => None,
        })
        .collect()
}

fn pr_line(text: &str, state: &str) -> OwnerLine {
    serde_json::from_value(json!({
        "tone": if state == "open" { "run" } else { "" },
        "state": state,
        "text": text,
    }))
    .expect("valid OwnerLine")
}

#[test]
fn detail_draws_owner_subtask_ask_blocked_and_omits_amber_duplicate() {
    let claimed = Tickets::parse(CLAIMED_WORLD).expect("valid claimed world");
    let row_h = list(1000.0, claimed.clone(), &[]);
    let det_h = detail_of(claimed, "API-221", 400.0);
    let row_words = starting(&row_h, "Claimed by ORD-734-orders").words;
    let det_words = starting(&det_h, "Claimed by ORD-734-orders").words;
    assert_eq!(det_words, row_words);

    let waiting = Tickets::parse(WAITING_WORLD).expect("valid waiting world");
    let row_h = list(1000.0, waiting.clone(), &[]);
    let det_h = detail_of(waiting, "API-31", 400.0);
    let row_words = starting(&row_h, "You: API-32").words;
    let det_words = starting(&det_h, "You: API-32").words;
    assert_eq!(det_words, row_words);

    let mut blocked_world = Tickets::parse(CLAIMED_WORLD).expect("valid claimed world");
    let row = ticket_row(&mut blocked_world, "API-221").expect("API-221");
    row.blocked = Some(BlockedLine {
        lead: "Blocked by ".into(),
        key: "API-99".into(),
        url: "https://jira.example/browse/API-99".into(),
        rest: " (in review)".into(),
        ..Default::default()
    });
    let row_h = list(1000.0, blocked_world.clone(), &[]);
    let det_h = detail_of(blocked_world, "API-221", 400.0);
    for part in ["Blocked by ", "API-99 ↗", " (in review)"] {
        let row_words = starting(&row_h, part).words;
        let det_words = starting(&det_h, part).words;
        assert_eq!(det_words, row_words);
    }

    let mut amber = Tickets::parse(WAITING_WORLD).expect("valid waiting world");
    let row = ticket_row(&mut amber, "API-31").expect("API-31");
    row.now = Some(OwnerLine {
        kind: "asks".into(),
        tone: "you".into(),
        label: "You:".into(),
        text: "answer the plan's question".into(),
        ..OwnerLine::default()
    });
    row.card = Some(TicketCard {
        questions: vec![CardQuestion {
            key: "API-31".into(),
            text: "answer the plan's question".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let det_h = detail_of(amber, "API-31", 400.0);
    let hits: Vec<String> = painted(&det_h)
        .into_iter()
        .filter(|one| one.words.contains("answer the plan's question"))
        .map(|one| one.words)
        .collect();
    assert_eq!(hits.len(), 1, "expected once, got {hits:?}");
}

#[test]
fn detail_draws_a_long_title_on_two_lines_at_280_px() {
    let mut tickets = Tickets::parse(CLAIMED_WORLD).expect("valid claimed world");
    let row = ticket_row(&mut tickets, "API-221").expect("API-221");
    row.title =
        "Migrate the order pricing webhook to the new signed payload format before Friday".into();
    let harness = detail_of(tickets, "API-221", 280.0);
    let title = starting(&harness, "Migrate the order pricing");
    assert_eq!(
        title.lines, 2,
        "expected 2 title lines at 280 px, got {} ({:?})",
        title.lines, title.words
    );
}

#[test]
fn linked_prs_fold_shows_count_and_merged_hint_only_when_merged() {
    let mut tickets = Tickets::parse(CLAIMED_WORLD).expect("valid claimed world");
    let row = ticket_row(&mut tickets, "API-221").expect("API-221");
    row.prs = vec![
        pr_line("api #194 · merged", "merged"),
        pr_line("api #197 · merged", "merged"),
        pr_line("api #201 · open", "open"),
    ];
    let harness = detail_of(tickets.clone(), "API-221", 400.0);
    let all: Vec<String> = painted(&harness).into_iter().map(|p| p.words).collect();
    assert!(
        all.iter().any(|w| w.trim_end().ends_with('3')),
        "expected count 3 in {all:?}"
    );
    assert!(
        all.iter().any(|w| w == "2 merged"),
        "expected hint '2 merged' in {all:?}"
    );
    assert!(
        !all.iter().any(|w| w.contains("api #194")),
        "closed fold should not list PR numbers: {all:?}"
    );

    let row = ticket_row(&mut tickets, "API-221").expect("API-221");
    row.prs = vec![
        pr_line("api #194 · open", "open"),
        pr_line("api #197 · open", "open"),
    ];
    let harness = detail_of(tickets, "API-221", 400.0);
    let all: Vec<String> = painted(&harness).into_iter().map(|p| p.words).collect();
    assert!(
        all.iter().any(|w| w.trim_end().ends_with('2')),
        "expected count 2 in {all:?}"
    );
    assert!(
        !all.iter()
            .any(|w| w.contains("merged") || w.contains("api #194")),
        "no merged PR means no hint: {all:?}"
    );
}

#[test]
fn reminder_never_orphans_its_time_or_ends_a_line_with_dot() {
    for width in [400.0, 320.0] {
        let mut tickets = Tickets::parse(WAITING_WORLD).expect("valid waiting world");
        let row = ticket_row(&mut tickets, "API-31").expect("API-31");
        row.stage.as_mut().expect("stage").yours = true;
        let harness = list(width, tickets, &[]);
        for shape in flat_shapes(&harness) {
            let Shape::Text(text) = shape else { continue };
            if !text.galley.text().contains("17:05") {
                continue;
            }
            let lines: Vec<String> = text.galley.rows.iter().map(|r| r.text()).collect();
            for line in &lines {
                assert_ne!(
                    line.trim(),
                    "17:05",
                    "width {width}: time stood alone in {lines:?}"
                );
                assert!(
                    !line.trim_end().ends_with('\u{00B7}'),
                    "width {width}: line ended with dot in {lines:?}"
                );
            }
        }
    }
}

#[test]
fn detail_and_chat_icons_align_with_words_in_all_four_head_shapes() {
    let mut wide_one = Tickets::parse(WAITING_WORLD).expect("valid waiting world");
    ticket_row(&mut wide_one, "API-31").expect("API-31").title = "Short".into();
    let h_one = list(1100.0, wide_one, &[]);
    let words_y = starting(&h_one, "Short").rect.center().y;
    let detail_y = h_one
        .get_by_label("Open Detail for API-31")
        .rect()
        .center()
        .y;
    assert!(
        (detail_y - words_y).abs() <= 0.5,
        "OneLine: detail {detail_y:.2} vs words {words_y:.2} (delta {:.2})",
        detail_y - words_y
    );

    let mut wide_below = Tickets::parse(WAITING_WORLD).expect("valid waiting world");
    ticket_row(&mut wide_below, "API-31").expect("API-31").title =
        "A long title that forces buttons below on a medium wide list".into();
    let h_below = list(560.0, wide_below, &[]);
    let row_top = h_below
        .get_by_label("A long title that forces buttons below on a medium wide list")
        .rect()
        .top();
    let expected_y = row_top + theme::TICKET_ROW + theme::ROW / 2.0;
    let detail_y = h_below
        .get_by_label("Open Detail for API-31")
        .rect()
        .center()
        .y;
    assert!(
        (detail_y - expected_y).abs() <= 0.5,
        "ButtonsBelow: detail {detail_y:.2} vs second_line {expected_y:.2} (delta {:.2})",
        detail_y - expected_y
    );

    let narrow_facts = Tickets::parse(WAITING_WORLD).expect("valid waiting world");
    let h_facts = list(400.0, narrow_facts, &[]);
    let status_y = starting(&h_facts, "In Progress").rect.center().y;
    let detail_y = h_facts
        .get_by_label("Open Detail for API-31")
        .rect()
        .center()
        .y;
    assert!(
        (detail_y - status_y).abs() <= 0.5,
        "FactsBelow: detail {detail_y:.2} vs status {status_y:.2} (delta {:.2})",
        detail_y - status_y
    );

    let mut beside = Tickets::parse(WAITING_WORLD).expect("valid waiting world");
    let row = ticket_row(&mut beside, "API-31").expect("API-31");
    row.status.clear();
    row.points.clear();
    row.priority.clear();
    row.now.as_mut().expect("now").text = "Short note".into();
    row.stage = None;
    let h_beside = list(400.0, beside, &[]);
    let under_y = starting(&h_beside, "You: Short note").rect.center().y;
    let detail_y = h_beside
        .get_by_label("Open Detail for API-31")
        .rect()
        .center()
        .y;
    assert!(
        (detail_y - under_y).abs() <= 0.5,
        "BesideUnder: detail {detail_y:.2} vs under {under_y:.2} (delta {:.2})",
        detail_y - under_y
    );
}

#[test]
fn status_and_under_line_dots_and_words_share_ink_left() {
    let tickets = Tickets::parse(WAITING_WORLD).expect("valid waiting world");
    let harness = list(400.0, tickets, &[]);
    let status = starting(&harness, "In Progress");
    let under = starting(&harness, "You: API-32");
    let word_delta = (status.ink_left - under.ink_left).abs();
    assert!(
        word_delta <= 0.25,
        "words ink_left: status {:.2} vs under {:.2} (delta {:.2})",
        status.ink_left,
        under.ink_left,
        word_delta
    );
    let dots = circles(&harness);
    let status_dot = dots
        .iter()
        .find(|(c, _)| (c.y - status.rect.center().y).abs() < 4.0)
        .expect("status dot");
    let under_dot = dots
        .iter()
        .find(|(c, _)| (c.y - under.rect.center().y).abs() < 4.0)
        .expect("under dot");
    let dot_delta = (status_dot.0.x - under_dot.0.x).abs();
    assert!(
        dot_delta <= 0.25,
        "dot center x: status {:.2} vs under {:.2} (delta {:.2})",
        status_dot.0.x,
        under_dot.0.x,
        dot_delta
    );
}

#[test]
fn closed_story_subtask_status_takes_no_title_room_until_opened() {
    let mut tickets = world();
    let group = &mut tickets.groups[0].sprints[0];
    let story = &mut group.rows[0];
    story.quiet.status = true;
    story.subtasks[1].status = "Waiting for shared environment".into();
    story.subtasks[1].quiet.status = false;
    let story_key = story.key.clone();
    let other_title = "A very long title on another row that will definitely be cut when the status column widens across the wide ticket list";
    let mut other = story.clone();
    other.key = "API-999".into();
    other.title = other_title.into();
    other.subtasks.clear();
    other.quiet.status = true;
    group.rows.push(other);

    let mut without_sub = tickets.clone();
    without_sub.groups[0].sprints[0].rows[0].subtasks.clear();
    let h_without = list(1100.0, without_sub, &[]);
    let h_closed = list(1100.0, tickets.clone(), &[]);
    let h_open = list(1100.0, tickets, &[&story_key]);

    let w_without = starting(&h_without, "A very long title").rect.width();
    let w_closed = starting(&h_closed, "A very long title").rect.width();
    let w_open = starting(&h_open, "A very long title").rect.width();
    assert!(
        (w_closed - w_without).abs() <= 0.5,
        "closed story changed title room: without {w_without:.2} vs closed {w_closed:.2}"
    );
    assert!(
        (w_open - w_closed).abs() <= 0.5,
        "statusless row keeps full title room when another row shows status: closed {w_closed:.2} vs open {w_open:.2}"
    );
    starting(&h_open, "Waiting for shared environment");
}
