use crate::common;

use common::*;
use eframe::egui;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::appmenu::AppMenu;
use prw_window::folds::Folds;
use prw_window::freelater::FreeLater;
use prw_window::menuaction::MenuAction;
use prw_window::myprs::Piece;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, TicketPress};
use prw_window::state::State;
use prw_window::ticketlist::TicketsState;
use prw_window::tickets::{Tickets, TicketsRead};

fn started_window(name: &str) -> (Harness<'static, App>, Reads, Actions) {
    window_with(name, vec![Ok(started_world())])
}

fn shows_tickets(harness: &Harness<'static, App>) -> bool {
    harness.state().on_screen(Pane::Tickets)
}

#[test]
fn the_world_parses_into_groups_rows_and_subtasks() {
    let tickets = world();
    assert!(tickets.login);
    assert_eq!(tickets.count, 6);
    assert_eq!(tickets.last_read, "as of 14:41");
    let shape: Vec<(&str, bool, bool)> = tickets
        .groups
        .iter()
        .map(|group| (group.title.as_str(), group.fold, group.open))
        .collect();
    assert_eq!(
        shape,
        [
            ("Sprint 24", true, true),
            ("Sprint 25", true, false),
            ("Backlog", true, false),
        ]
    );
    let sprint = &tickets.groups[0];
    let inner: Vec<(&str, bool)> = sprint
        .sprints
        .iter()
        .map(|group| (group.title.as_str(), group.open))
        .collect();
    assert_eq!(inner, [("In Progress", true), ("To Do", false)]);
    assert_eq!(
        (sprint.count.as_str(), sprint.note.as_str()),
        ("5", "ends Wed 14 Oct")
    );

    let rows = &sprint.sprints[0].rows;
    let story = &rows[0];
    let subtasks: Vec<&str> = story.subtasks.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(subtasks, ["API-32", "API-33", "API-34"]);
    let prs: Vec<(&str, &str)> = story.subtasks[0]
        .prs
        .iter()
        .map(|pr| (pr.tone.as_str(), pr.text.as_str()))
        .collect();
    assert_eq!(prs, [("run", "PR #194"), ("", "PR #197 · merged")]);
    assert!(story.subtasks[2].opens(), "a subtask with PRs opens");
    assert!(!story.subtasks[1].opens(), "one with none does not");

    let you = story.now.as_ref().expect("the story has an owner line");
    assert_eq!(
        (you.tone.as_str(), you.label.as_str(), you.text.as_str()),
        ("you", "You:", "API-32: answer the plan's question")
    );
    let stage = story.stage.as_ref().expect("the story has a step line");
    assert_eq!(
        (stage.text.as_str(), stage.reminded.as_str(), stage.yours),
        ("Plan · yours", "reminded 17:05", true)
    );
    assert!(story.subtasks[1].now.is_none(), "a null owner line is none");
    assert!(rows[1].comment.is_some());
    assert!(rows[2].theirs && !rows[1].theirs);
    assert_eq!(
        tickets.groups[1].rows[0].later,
        "Sprint 25 has not begun: Plan takes it when it starts"
    );
}

#[test]
fn a_ticket_is_placed_in_its_group_and_its_story() {
    let tickets = world();
    let place = |key: &str| {
        tickets
            .place_of(key)
            .map(|place| (place.group, place.story))
    };
    assert_eq!(
        place("API-33"),
        Some(("status:24:in-progress", Some("API-31")))
    );
    assert_eq!(place("API-31"), Some(("status:24:in-progress", None)));
    assert_eq!(place("WEB-20"), Some(("backlog", None)));
    assert_eq!(place("NOPE-1"), None);
}

#[test]
fn a_signed_out_answer_gives_no_group_and_its_note() {
    let body = r#"{"login": false, "note": "Connect Jira to see your tickets.", "waiting": 3,
        "groups": [{"id": "x", "title": "T", "rows": [{"key": "API-1"}]}]}"#;
    let tickets = Tickets::parse(body).unwrap();
    assert!(!tickets.login);
    assert!(tickets.groups.is_empty(), "signed out: no group");
    assert_eq!(tickets.waiting, 0, "signed out: nothing waits");
    assert_eq!(tickets.note, "Connect Jira to see your tickets.");
}

#[test]
fn the_waiting_world_parses_its_band_and_count() {
    let tickets = waiting_world();
    assert_eq!(tickets.waiting, 2);
    let band = &tickets.groups[0];
    assert_eq!(
        (band.id.as_str(), band.title.as_str(), band.fold),
        ("waiting", "Waiting for you", true)
    );
    let keys: Vec<&str> = band.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["API-31", "API-40"]);
    assert_eq!(world().waiting, 0, "an answer with no count says none wait");
}

#[test]
fn the_band_stands_above_the_first_sprint_with_its_rows() {
    let (harness, _) = tickets_window("band.json", vec![Ok(waiting_world())]);
    let band = harness.get_by_label("Waiting for you").rect().min.y;
    let sprint = harness.get_by_label("Sprint 24").rect().min.y;
    assert!(band < sprint, "the band is above Sprint 24");
    harness.get_by_label("Cache the price list");
}

#[test]
fn the_tab_shows_how_many_rows_wait() {
    let (harness, _) = tickets_window("badge.json", vec![Ok(waiting_world())]);
    harness.get_by_label("My tickets: 2 waiting");
}

#[test]
fn no_row_waiting_gives_no_badge() {
    let (harness, _) = tickets_window("no-badge.json", vec![]);
    harness.get_by_label("My tickets");
    harness.get_by_role_and_label(egui::Role::Button, "Rotate the keys of the upload client");
    assert!(harness.query_by_label_contains("waiting").is_none());
    assert!(
        harness.query_by_label("Waiting for you").is_none(),
        "no band either"
    );
}

#[test]
fn the_pane_reads_the_kept_list_then_jira_once() {
    let (harness, reads) = tickets_window("reads.json", vec![]);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Opened],
        "the kept list, then Jira once after the first answer, and no other"
    );
    harness.get_by_role_and_label(egui::Role::Button, "Rotate the keys of the upload client");
}

#[test]
fn nothing_is_read_while_jira_is_signed_out() {
    let (prw, reads) = Jira::new(false, vec![]);
    let mut harness = window_at(fresh("signed-out-reads.json"), prw);
    harness.run_steps(10);
    assert!(reads_of(&reads).is_empty(), "no Jira, no read");
}

#[test]
fn the_list_is_read_while_another_view_shows_so_its_button_counts_the_waiting() {
    let (prw, reads) = Jira::new(true, vec![Ok(waiting_world())]);
    let mut harness = window_at(fresh("other-view.json"), prw);
    harness.run_steps(10);
    assert!(!shows_tickets(&harness));
    assert_eq!(reads_of(&reads).first(), Some(&TicketsRead::Kept));
    harness.get_by_label("My tickets: 2 waiting");
}

#[test]
fn refresh_my_tickets_reads_jira_now_once() {
    let (mut harness, reads) = tickets_window("refresh.json", vec![]);
    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Opened, TicketsRead::Now],
        "one Now read for one press"
    );
}

#[test]
fn a_failed_read_keeps_the_last_rows_and_says_why() {
    let (harness, reads) = tickets_window(
        "failed.json",
        vec![Ok(world()), Err("prw serve answered HTTP 500".into())],
    );
    assert_eq!(reads_of(&reads).len(), 2, "the kept list, then Jira");
    harness.get_by_label_contains("prw serve answered HTTP 500");
    harness.get_by_role_and_label(egui::Role::Button, "Rotate the keys of the upload client");
}

#[test]
fn the_title_says_a_failed_read_in_amber_and_a_good_one_in_faint() {
    let palette = theme::SPRING_NIGHT;
    for (name, last_read, colour) in [
        (
            "title-down.json",
            "Jira did not answer 02:00",
            palette.amber,
        ),
        (
            "title-empty.json",
            "Jira answered with no tickets 14:02 · as of 13:02",
            palette.amber,
        ),
        ("title-good.json", "as of 13:02", palette.faint),
    ] {
        let answer = Tickets {
            last_read: last_read.into(),
            ..world()
        };
        let (harness, _) = tickets_window(name, vec![Ok(answer.clone()), Ok(answer)]);
        assert_eq!(part_ink(&harness, last_read), Some(colour), "{last_read}");
    }
}

#[test]
fn a_fold_press_opens_it_and_a_new_answer_keeps_it() {
    let (mut harness, _) = tickets_window("fold.json", vec![]);
    assert!(
        harness.query_by_label("Rename the cart events").is_none(),
        "Backlog starts closed"
    );
    harness.get_by_label("Backlog").click();
    harness.run_steps(3);
    harness.get_by_label("Rename the cart events");

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    harness.get_by_label("Rename the cart events");

    harness.get_by_label("In Progress").click();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Rotate the keys of the upload client")
            .is_none(),
        "a press closes a fold that started open"
    );
}

#[test]
fn a_story_click_shows_its_subtasks() {
    let (mut harness, _) = tickets_window("story.json", vec![]);
    assert!(harness
        .query_by_label("Keep the old keys for one release")
        .is_none());
    harness
        .get_by_role_and_label(egui::Role::Button, "Rotate the keys of the upload client")
        .click();
    harness.run_steps(3);
    harness.get_by_role_and_label(egui::Role::Button, "Keep the old keys for one release");
    harness.get_by_label("Drop the old keys");

    harness
        .get_by_role_and_label(egui::Role::Button, "Rotate the keys of the upload client")
        .click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Drop the old keys").is_none(),
        "a second click closes it"
    );
}

#[test]
fn a_signed_out_answer_closes_the_pane_and_the_view_menu_leaves_it_out() {
    let layout = fresh("signed-out.json");
    let (first, _) = Jira::new(true, vec![]);
    let mut opened = window_at(layout.clone(), first);
    opened.state_mut().focus_pane(Pane::Tickets);
    opened.run_steps(4);
    assert!(shows_tickets(&opened), "the first run showed the pane");
    drop(opened);

    let (second, _) = Jira::new(false, vec![]);
    let mut harness = window_at(layout, second);
    harness.run_steps(4);
    assert!(
        !shows_tickets(&harness),
        "the kept layout held the pane, and Jira is signed out"
    );
    let menu = AppMenu::build(
        &harness.state().frame,
        harness.state().state.jira_signed_in,
        true,
    );
    assert!(
        !menu
            .view_panes
            .iter()
            .any(|item| item.action == MenuAction::Show(Pane::Tickets)),
        "signed out: the View menu does not list it"
    );

    let (third, _) = Jira::new(true, vec![]);
    let mut signed_in = window_at(fresh("signed-in.json"), third);
    signed_in.run_steps(4);
    let menu = AppMenu::build(
        &signed_in.state().frame,
        signed_in.state().state.jira_signed_in,
        true,
    );
    assert!(menu
        .view_panes
        .iter()
        .any(|item| item.action == MenuAction::Show(Pane::Tickets)));
}

fn tick(state: &mut TicketsState, prw: &Jira, now: f64) {
    state.read_when_due(prw, now);
    state.poll(prw, now + 0.1);
}

#[test]
fn the_list_is_read_again_every_minute() {
    let (prw, reads) = Jira::new(true, vec![]);
    let mut state = TicketsState::new();
    for now in [0.0, 1.0, 30.0] {
        tick(&mut state, &prw, now);
    }
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Opened],
        "the kept list, then Jira once; nothing for the next half minute"
    );
    tick(&mut state, &prw, 62.0);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Opened, TicketsRead::Opened],
        "a minute after the last answer, Jira again"
    );
}

#[test]
fn a_new_answer_hands_the_old_one_over_to_be_freed_and_takes_its_place() {
    let mut second = world();
    second.last_read = "as of 14:42".into();
    let (prw, _) = Jira::new(true, vec![Ok(world()), Ok(second)]);
    let mut state = TicketsState::new();
    let (handed, version) = (FreeLater::handed(), state.version());

    state.read(&prw, TicketsRead::Kept);
    state.poll(&prw, 0.1);
    assert_eq!(
        FreeLater::handed(),
        handed,
        "the first answer replaces nothing"
    );

    state.read(&prw, TicketsRead::Now);
    state.poll(&prw, 0.2);
    assert_eq!(
        FreeLater::handed(),
        handed + 1,
        "the first answer is handed over"
    );
    assert_eq!(
        state
            .answer
            .as_ref()
            .map(|answer| answer.last_read.as_str()),
        Some("as of 14:42")
    );
    assert_eq!(state.version(), version + 2);
}

#[test]
fn a_failed_first_read_is_asked_again_after_a_minute() {
    let answers = vec![Err("prw serve is not running".into()), Ok(world())];
    let (prw, reads) = Jira::new(true, answers);
    let mut state = TicketsState::new();
    tick(&mut state, &prw, 0.0);
    assert!(state.answer.is_none());
    assert_eq!(state.failed.as_deref(), Some("prw serve is not running"));
    tick(&mut state, &prw, 30.0);
    assert_eq!(reads_of(&reads).len(), 1, "not before the minute is up");
    tick(&mut state, &prw, 61.0);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Kept],
        "the list is still missing: the kept list is asked again"
    );
    assert!(state.answer.is_some() && state.failed.is_none());
}

#[test]
fn a_refresh_during_a_read_waits_for_it_and_then_reads_jira_now() {
    let (prw, reads) = Jira::new(true, vec![]);
    let mut state = TicketsState::new();
    state.read_when_due(&prw, 0.0);
    state.read(&prw, TicketsRead::Now);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept],
        "a read is in flight: the press waits"
    );
    state.poll(&prw, 0.1);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Now],
        "the press is read as soon as the first answer is in"
    );
}

#[test]
fn a_press_read_during_a_kept_read_keeps_the_refresh_waiting() {
    let (prw, reads) = Jira::new(true, vec![]);
    let mut state = TicketsState::new();
    state.read_when_due(&prw, 0.0);
    state.read(&prw, TicketsRead::Now);
    state.read_after_press(&prw);
    state.poll(&prw, 0.1);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Now],
        "the Refresh pressed first is not lost to the press's read"
    );
}

fn signed_out() -> Tickets {
    let body = r#"{"login": false, "note": "Connect Jira to see your tickets.", "groups": []}"#;
    Tickets::parse(body).unwrap()
}

#[test]
fn signing_in_after_a_signed_out_answer_reads_the_list_again() {
    let (prw, reads) = Jira::new(true, vec![Ok(signed_out()), Ok(world())]);
    let mut state = State::new();
    for now in [0.0, 100.0, 200.0] {
        tick(&mut state.tickets, &prw, now);
    }
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept],
        "signed out: the answer stands and nothing is read"
    );
    assert!(!state.tickets.answer.as_ref().unwrap().login);

    assert!(state.set_jira_signed_in(true), "the sign-in is a change");
    tick(&mut state.tickets, &prw, 201.0);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Kept],
        "the answer of when Jira was signed out is read again at once"
    );
    assert!(state.tickets.answer.as_ref().unwrap().login);
}

#[test]
fn signing_in_again_looks_at_jira_at_once_after_the_kept_list() {
    let answers = vec![Ok(world()), Ok(signed_out()), Ok(world())];
    let (prw, reads) = Jira::new(true, answers);
    let mut state = State::new();
    state.set_jira_signed_in(true);
    tick(&mut state.tickets, &prw, 0.0);
    tick(&mut state.tickets, &prw, 1.0);
    assert!(
        !state.tickets.answer.as_ref().unwrap().login,
        "Jira's own answer was signed out"
    );

    state.set_jira_signed_in(false);
    assert!(state.set_jira_signed_in(true), "the sign-in is a change");
    tick(&mut state.tickets, &prw, 2.0);
    tick(&mut state.tickets, &prw, 3.0);
    assert_eq!(
        reads_of(&reads),
        [
            TicketsRead::Kept,
            TicketsRead::Opened,
            TicketsRead::Kept,
            TicketsRead::Opened
        ],
        "the kept list, then Jira at once, not a minute later"
    );
}

#[test]
fn a_sign_in_that_changes_nothing_keeps_the_answer() {
    let (prw, reads) = Jira::new(true, vec![Ok(signed_out())]);
    let mut state = State::new();
    state.set_jira_signed_in(true);
    tick(&mut state.tickets, &prw, 0.0);
    assert!(!state.set_jira_signed_in(true), "already signed in");
    tick(&mut state.tickets, &prw, 1.0);
    assert_eq!(reads_of(&reads), [TicketsRead::Kept], "no change, no read");
}

#[test]
fn a_sign_in_while_a_signed_out_read_flies_reads_the_list_again() {
    let answers = vec![Ok(signed_out()), Ok(signed_out()), Ok(world())];
    let (prw, reads) = Jira::new(true, answers);
    let mut state = State::new();
    tick(&mut state.tickets, &prw, 0.0);
    state.tickets.read(&prw, TicketsRead::Now);
    assert!(state.set_jira_signed_in(true), "the sign-in is a change");
    for now in [1.0, 2.0, 100.0, 200.0] {
        tick(&mut state.tickets, &prw, now);
    }
    assert!(
        state.tickets.answer.as_ref().unwrap().login,
        "the read that flew while Jira was signed out is read again; reads {:?}",
        reads_of(&reads)
    );
}

#[test]
fn a_needed_ask_press_that_lands_during_a_kept_read_reads_the_list_again() {
    let (prw, reads) = Jira::new(true, vec![]);
    let mut state = TicketsState::new();
    state.read_when_due(&prw, 0.0);
    state.asks.press(prw_window::ticketasks::AskPress::Dismiss {
        id: "needed-7".into(),
    });
    state.asks.flush(&prw);
    state.poll(&prw, 0.1);
    state.poll(&prw, 0.2);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Kept],
        "the list read before the press landed is read again after it"
    );
}

fn without_the_story() -> Tickets {
    let mut answer = world();
    answer.groups[0].sprints[0].rows.remove(0);
    answer
}

#[test]
fn a_pick_the_answer_lacks_is_shown_when_a_later_answer_lists_it() {
    let answers = vec![
        Ok(without_the_story()),
        Ok(without_the_story()),
        Ok(world()),
    ];
    let (mut harness, _) = tickets_window("late-pick.json", answers);
    harness.state_mut().state.tickets.show_row("API-33".into());
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Drop the old keys").is_none(),
        "the answer in hand does not list API-33"
    );

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    assert!(harness
        .state()
        .state
        .folds
        .open(&Folds::ticket("API-31"), false));
    harness.get_by_role_and_label(egui::Role::Button, "Drop the old keys");
}

#[test]
fn a_pick_the_answer_lacks_is_dropped_when_another_row_is_clicked() {
    let answers = vec![
        Ok(without_the_story()),
        Ok(without_the_story()),
        Ok(world()),
    ];
    let (mut harness, _) = tickets_window("dropped-pick.json", answers);
    harness.state_mut().state.tickets.show_row("API-33".into());
    harness.run_steps(3);
    harness.get_by_label("Cache the price list").click();
    harness.run_steps(3);

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    assert!(!harness
        .state()
        .state
        .folds
        .open(&Folds::ticket("API-31"), false));
    assert!(harness.query_by_label("Drop the old keys").is_none());
}

const BUILD_STEPS: &str = "Ticket steps: 2 of 5 done";

#[test]
fn a_started_ticket_parses_its_work_card_and_stop() {
    let tickets = started_world();
    let rows = &tickets.groups[0].rows;
    let ticket = &rows[0];
    let work = ticket.work.as_ref().expect("a started ticket has its bar");
    let parts: Vec<(&str, &str)> = work
        .parts
        .iter()
        .map(|part| (part.name.as_str(), part.state.as_str()))
        .collect();
    assert_eq!(
        parts,
        [
            ("Read", "done"),
            ("Plan", "done"),
            ("Build", "run"),
            ("Test", ""),
            ("PR", "")
        ]
    );
    let card = ticket.card.as_ref().expect("it has its plan");
    assert_eq!(card.criteria.len(), 2);
    assert!(
        card.criteria[0]
            .pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Code { text } if text == "a-b.v1")),
        "a backticked name arrives as a code piece"
    );
    let ask = ticket.stop_ask.as_ref().expect("Stop asks first");
    assert!(ticket.stop);
    assert_eq!(ask.title, "Stop the session on API-191?");
    assert_eq!(
        ask.sub,
        "Its session ends. Its branch, worktree and plan stay."
    );
    assert!(ticket.opens(), "a started ticket opens");
    assert_eq!(
        ticket.version_in(&tickets.versions),
        prw_types::StateVersion::new(14)
    );

    let story = &rows[1];
    assert!(story.work.is_none(), "its worked subtask has the bar");
    assert!(story.stop && story.card.is_none());
    assert!(story.has_card(), "its card holds Stop");
    assert_eq!(
        story.version_in(&tickets.versions),
        prw_types::StateVersion::new(0),
        "a story keeps no step"
    );
    assert!(
        !story.subtasks[0].opens(),
        "a subtask with no work does not open"
    );
    assert!(
        world().groups[0].sprints[0].rows[1].card.is_none(),
        "an old answer has no card"
    );
}

#[test]
fn a_started_ticket_opens_to_its_steps_plan_and_stop() {
    let (mut harness, _, _) = started_window("started-open.json");
    assert!(
        harness.query_by_label(BUILD_STEPS).is_none(),
        "closed: no bar"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 2 items")
        .click();
    harness.run_steps(3);
    harness.get_by_label(BUILD_STEPS);
    harness.get_by_label("An event with ce_type a-b.v1 adds it");
    harness.get_by_label("A voided order is flagged");
    harness.get_by_role_and_label(egui::Role::Link, "Stop");

    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label(BUILD_STEPS).is_none(),
        "a second click closes it"
    );
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Stop")
        .is_none());
}

#[test]
fn stop_asks_first_and_sends_once() {
    let (mut harness, reads, actions) = started_window("started-stop.json");
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 2 items")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Stop the session on API-191?");
    harness.get_by_label("Its session ends. Its branch, worktree and plan stay.");
    assert!(
        actions.lock().unwrap().is_empty(),
        "nothing is sent before the answer"
    );

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness
        .query_by_label("Stop the session on API-191?")
        .is_none());
    assert!(actions.lock().unwrap().is_empty(), "Cancel sends nothing");

    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(4);
    assert_eq!(
        *actions.lock().unwrap(),
        [CardAction::Ticket {
            key: "API-191".into(),
            version: Some(prw_types::StateVersion::new(14)),
            press: TicketPress::Stop,
        }],
        "once, with the ticket's step version"
    );
    assert_eq!(
        reads_of(&reads).last(),
        Some(&TicketsRead::Kept),
        "the kept list is read again after the answer"
    );
}

#[test]
fn stop_says_stopping_after_its_yes_until_the_answer() {
    let (mut harness, _, handles) =
        window_answering("started-stopping.json", vec![Ok(started_world())]);
    *handles.answer.lock().unwrap() = None;
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 2 items")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Stopping\u{2026}");
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Stop")
        .is_none());
    assert_eq!(handles.actions.lock().unwrap().len(), 1);

    handles.answer_first_held(Err("This ticket changed: reload".into()));
    harness.run_steps(6);
    harness.get_by_role_and_label(egui::Role::Link, "Stop");
    assert_eq!(
        harness
            .query_all_by_label("This ticket changed: reload")
            .count(),
        2,
        "beside the link, and in the status bar"
    );
}

fn stopped_world() -> Tickets {
    let mut tickets = started_world();
    let ticket = &mut tickets.groups[0].rows[0];
    ticket.work = None;
    ticket.stop = false;
    ticket.stop_ask = None;
    assert!(ticket.card.is_some(), "the plan stays");
    tickets
}

#[test]
fn a_stopped_ticket_keeps_no_card_open_and_nothing_to_close() {
    let answers = vec![
        Ok(started_world()),
        Ok(started_world()),
        Ok(stopped_world()),
    ];
    let (mut harness, _, actions) = window_with("started-stopped.json", answers);
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 2 items")
        .click();
    harness.run_steps(3);
    harness.get_by_label(BUILD_STEPS);
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(6);
    assert_eq!(actions.lock().unwrap().len(), 1, "Stop was sent");

    assert!(
        harness.query_by_label(BUILD_STEPS).is_none(),
        "no session: no bar"
    );
    assert!(
        harness
            .query_by_label("An event with ce_type a-b.v1 adds it")
            .is_none(),
        "the ticket is not started: its plan is not drawn under it"
    );
    assert!(harness.query_by_label("Plan").is_none());
    assert!(
        harness
            .state()
            .state
            .folds
            .open(&Folds::ticket("API-191"), false),
        "an answer writes no fold: the press stays kept"
    );
}

#[test]
fn a_started_story_shows_no_bar_and_its_worked_subtask_shows_its_own() {
    let (mut harness, _, _) = started_window("started-story.json");
    harness.get_by_label("Cancel the order").click();
    harness.run_steps(3);
    harness.get_by_label("Keep the gift flag in the order");
    assert!(
        harness.query_by_label(BUILD_STEPS).is_none(),
        "the story's card carries no bar of its subtask"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Show the gift flag on the page")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan")
        .click();
    harness.run_steps(3);
    let bar = harness.get_by_label(BUILD_STEPS).rect();
    let row = harness
        .get_by_role_and_label(egui::Role::Button, "Show the gift flag on the page")
        .rect();
    assert!(bar.min.y >= row.max.y, "the bar stands under its own row");
}

#[test]
fn a_story_with_a_worked_subtask_keeps_stop_in_its_card() {
    let (mut harness, _, actions) = started_window("started-story-stop.json");
    harness.get_by_label("Cancel the order").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Stop the work on API-180?");
    assert!(
        actions.lock().unwrap().is_empty(),
        "nothing is sent before the answer"
    );
}

#[test]
fn a_ticket_row_shows_its_title_on_hover_only_when_cut() {
    let mut tickets = started_world();
    let long = "Cancel the order state and keep it closed ".repeat(8);
    let long = long.trim_end().to_string();
    tickets.groups[0].rows[0].title.clone_from(&long);
    let (mut harness, _, _) = window_with("ticket-title-cut.json", vec![Ok(tickets)]);
    harness.get_by_label(&long).hover();
    harness.run_steps(8);
    assert_eq!(
        harness.query_all_by_label(&long).count(),
        2,
        "the row, and a tooltip of exactly the title"
    );
    harness.get_by_label("Cancel the order").hover();
    harness.run_steps(8);
    assert_eq!(
        harness.query_all_by_label("Cancel the order").count(),
        1,
        "a title that fits has no tooltip"
    );
}

#[test]
fn the_step_line_hides_while_the_row_is_open() {
    let (mut harness, _, _) = started_window("started-step-line.json");
    let high = |harness: &Harness<'static, App>| {
        harness
            .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
            .rect()
            .height()
    };
    let closed = high(&harness);
    assert_eq!(
        closed,
        theme::TICKET_ROW + theme::SUB_ROW * 2.0,
        "first line, owner line, step line"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    assert_eq!(
        high(&harness),
        theme::TICKET_ROW + theme::SUB_ROW,
        "the bar under the row says the step: its line goes"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    assert_eq!(
        high(&harness),
        closed,
        "closed again, the step line is back"
    );
}

#[test]
fn a_status_fold_starts_as_prw_says_and_a_press_wins() {
    let (mut harness, _) = tickets_window("fold-start.json", vec![]);
    assert!(
        harness.query_by_label("Rename the cart events").is_none(),
        "Backlog starts closed, as `prw` says"
    );
    harness.get_by_label("Backlog").click();
    harness.run_steps(3);
    harness.get_by_label("Rename the cart events");

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    harness.get_by_label("Rename the cart events");
}

#[test]
fn a_status_fold_press_stays_when_a_new_answer_lands() {
    let (mut harness, _) = tickets_window("fold-stays.json", vec![]);
    harness.get_by_label("In Progress").click();
    harness.run_steps(3);
    assert!(harness
        .query_by_label("Rotate the keys of the upload client")
        .is_none());

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    assert!(
        harness
            .query_by_label("Rotate the keys of the upload client")
            .is_none(),
        "the fold pressed closed stays closed"
    );
}

#[test]
fn a_section_press_stays_when_a_new_answer_lands() {
    let (mut harness, _) = tickets_window("section-stays.json", vec![]);
    harness.get_by_label("Sprint 24").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("In Progress").is_none());

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    assert!(
        harness.query_by_label("In Progress").is_none(),
        "the section pressed closed stays closed"
    );
}

#[test]
fn a_shown_ticket_opens_its_shut_sprint_and_group() {
    let mut tickets = world();
    tickets.groups[0].open = false;
    tickets.groups[0].sprints[0].open = false;
    let (mut harness, _) = tickets_window("shown-shut.json", vec![Ok(tickets)]);
    assert!(harness.query_by_label(STORY).is_none());

    harness.state_mut().state.tickets.show_row("API-31".into());
    harness.run_steps(4);
    harness.get_by_role_and_label(egui::Role::Button, STORY);
}

#[test]
fn a_story_opened_stays_open_when_a_new_answer_lands() {
    let (mut harness, _) = tickets_window("story-stays.json", vec![]);
    harness
        .get_by_role_and_label(egui::Role::Button, "Rotate the keys of the upload client")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Drop the old keys");

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    harness.get_by_label("Drop the old keys");
}

#[test]
fn the_keys_are_each_tickets_and_subtasks_once() {
    let body = r#"{"login": true, "groups": [
        {"id": "s1", "rows": [
            {"key": "API-1", "subtasks": [{"key": "API-2"}, {"key": "API-1"}, {"key": ""}]},
            {"key": "WEB-1"}]},
        {"id": "s2", "rows": [{"key": "API-2"}]}]}"#;
    let tickets = Tickets::parse(body).unwrap();
    assert_eq!(tickets.keys(), ["API-1", "API-2", "WEB-1"]);
    let lines = tickets.lines();
    let line_keys: Vec<&str> = lines.iter().map(|line| line.key.as_str()).collect();
    assert_eq!(tickets.keys(), line_keys, "the same walk as the lines");
}

fn chat_reads(prw: &Jira) -> Vec<String> {
    let reads = prw.tool_reads.lock().unwrap();
    reads
        .iter()
        .filter(|path| path.starts_with("/api/ticketchat"))
        .cloned()
        .collect()
}

#[test]
fn the_chats_are_asked_for_the_keys_of_each_answer() {
    let first = Tickets::parse(
        r#"{"login": true, "groups": [{"id": "s1", "rows": [
            {"key": "API-1", "subtasks": [{"key": "API-2"}]}, {"key": "WEB-1"}]}]}"#,
    )
    .unwrap();
    let second =
        Tickets::parse(r#"{"login": true, "groups": [{"id": "s1", "rows": [{"key": "API-9"}]}]}"#)
            .unwrap();
    let (prw, _) = Jira::new(true, vec![Ok(first), Ok(second)]);
    let mut state = TicketsState::new();
    tick(&mut state, &prw, 0.0);
    state.poll_chats(&prw, 0.2, false);
    assert!(chat_reads(&prw).is_empty(), "My tickets is not on screen");

    state.poll_chats(&prw, 0.3, true);
    state.poll_chats(&prw, 0.4, true);
    assert_eq!(
        chat_reads(&prw),
        ["/api/ticketchat?keys=API-1%2CAPI-2%2CWEB-1"],
        "the keys of the first answer, asked once"
    );

    state.read(&prw, TicketsRead::Now);
    state.poll(&prw, 0.5);
    state.poll_chats(&prw, 0.6, true);
    assert_eq!(
        chat_reads(&prw).last().map(String::as_str),
        Some("/api/ticketchat?keys=API-9"),
        "the keys of the second answer"
    );
    assert_eq!(chat_reads(&prw).len(), 2);
}

const STORY: &str = "Rotate the keys of the upload client";
const SUBTASK: &str = "Keep the old keys for one release";

fn height(harness: &Harness<'static, App>, title: &str) -> f32 {
    harness
        .get_by_role_and_label(egui::Role::Button, title)
        .rect()
        .height()
}

fn story_open(name: &str) -> Harness<'static, App> {
    let (mut harness, _) = tickets_window(name, vec![]);
    harness
        .get_by_role_and_label(egui::Role::Button, STORY)
        .click();
    harness.run_steps(3);
    harness
}

#[test]
fn a_subtask_with_prs_opens_to_a_row_per_pr() {
    let mut harness = story_open("subtask-prs.json");
    assert!(harness.query_by_label("PR #194").is_none());
    harness
        .get_by_role_and_label(egui::Role::Button, SUBTASK)
        .click();
    harness.run_steps(3);
    harness.get_by_label("PR #194");
    harness.get_by_label("PR #197 · merged");
    harness
        .get_by_role_and_label(egui::Role::Button, SUBTASK)
        .click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("PR #197 · merged").is_none(),
        "a second click takes them away"
    );
}

#[test]
fn an_open_row_leaves_its_pr_line_to_its_pr_rows() {
    let mut harness = story_open("subtask-pr-line.json");
    assert_eq!(
        height(&harness, SUBTASK),
        theme::TICKET_ROW + theme::SUB_ROW,
        "first line, PR line"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, SUBTASK)
        .click();
    harness.run_steps(3);
    assert_eq!(
        height(&harness, SUBTASK),
        theme::TICKET_ROW,
        "the PR rows under it say it"
    );
}

#[test]
fn a_yours_stage_joins_the_you_line() {
    let (harness, _) = tickets_window("yours-stage.json", vec![]);
    assert_eq!(
        height(&harness, STORY),
        theme::TICKET_ROW + theme::SUB_ROW,
        "first line, then the You: line with its reminder"
    );
}

fn you_line_height(name: &str, text: &str) -> f32 {
    let body = serde_json::json!({"login": true, "groups": [{"id": "s1", "title": "In Progress", "open": true, "rows": [
        {"key": "API-9", "title": "Tidy the old notes", "now": {"kind": "", "tone": "you", "label": "You:", "text": text}}
    ]}]})
    .to_string();
    let (harness, _, _) = window_answering(name, vec![Ok(Tickets::parse(&body).unwrap())]);
    harness
        .get_by_role_and_label(egui::Role::Button, "Tidy the old notes")
        .rect()
        .height()
}

#[test]
fn a_long_you_line_wraps() {
    let short = you_line_height("you-short.json", &"a".repeat(20));
    let long = you_line_height("you-long.json", &"walk the flow ".repeat(60));
    assert!(long > short + theme::ROW, "{long} <= {short}");
}

fn mockup_levels_world(folded: bool) -> Tickets {
    let ended = [
        ("22", "Wed 11 Nov", "22"),
        ("21", "Wed 28 Oct", "15"),
        ("20", "Thu 15 Oct", "35"),
        ("19", "Wed 30 Sep", "13"),
        ("18", "Wed 16 Sep", "8"),
        ("17", "Tue 1 Sep", "1"),
        ("16", "Wed 19 Aug", "2"),
        ("15", "Wed 5 Aug", "7"),
        ("14", "Wed 22 Jul", "4"),
        ("13", "Wed 8 Jul", "8"),
        ("12", "Wed 24 Jun", "9"),
        ("11", "Wed 10 Jun", "3"),
    ];
    let older_groups: Vec<serde_json::Value> = ended
        .iter()
        .map(|(n, d, c)| {
            serde_json::json!({
                "id": format!("past:{n}"),
                "title": format!("Acme Sprint {n}"),
                "count": c,
                "note": format!("ended {d}"),
                "fold": true,
                "open": false,
                "rows": []
            })
        })
        .collect();
    let statuses = vec![
        serde_json::json!({
            "id": "status:24:pending",
            "title": "Pending",
            "count": "1",
            "fold": true,
            "open": true,
            "rows": [{
                "key": "API-102",
                "title": "[BE] Mailer: a bounced letter never leaves the outbox, so the list grows day after day",
                "url": "https://jira.example/browse/API-102",
                "status": "Pending",
                "tone": "todo",
                "priority": "↑ High",
                "ptone": "high",
                "quiet": {"status": true},
                "now": {"kind": "pr", "tone": "", "label": "", "text": "#201 open · waits for GitHub"},
                "button": {"label": "Start in my session", "act": "mine"}
            }]
        }),
        serde_json::json!({
            "id": "status:24:ready-to-test",
            "title": "Ready to Test",
            "count": "1",
            "fold": true,
            "open": true,
            "rows": [{
                "key": "API-103",
                "title": "SHOP-337: Prepare the label printer and assign it to the packing groups",
                "url": "https://jira.example/browse/API-103",
                "status": "Ready to Test",
                "tone": "prog",
                "quiet": {"status": true},
                "stage": {"state": "done", "word": "6 PRs merged", "text": "6 PRs merged"},
                "button": {"label": "Start in my session", "act": "mine"}
            }]
        }),
        serde_json::json!({
            "id": "status:24:closed",
            "title": "Closed",
            "count": "4",
            "fold": true,
            "open": false,
            "rows": []
        }),
    ];
    let mut groups = vec![
        serde_json::json!({
            "id": "active:24",
            "title": "Acme Sprint 24",
            "count": "2",
            "note": "ends Tue 8 Dec",
            "fold": true,
            "open": true,
            "rows": [],
            "sprints": statuses
        }),
        serde_json::json!({
            "id": "started",
            "title": "Started, outside this sprint",
            "count": "1",
            "fold": true,
            "open": true,
            "rows": [{
                "key": "API-104",
                "title": "[BE] SHIP-316 | Parcel stickers service",
                "url": "https://jira.example/browse/API-104",
                "status": "Testing",
                "tone": "prog",
                "comment": {"text": "Robin commented", "reminded": "", "yours": false},
                "button": {"label": "Start in my session", "act": "mine"}
            }]
        }),
        serde_json::json!({
            "id": "past:23",
            "title": "Acme Sprint 23",
            "count": "17",
            "note": "ended Wed 25 Nov",
            "fold": true,
            "open": true,
            "rows": [
                {"key": "API-105", "title": "SHOP-336: Hide delivered parcel rows", "url": "https://jira.example/browse/API-105", "status": "Closed", "tone": "done", "prs": [{"tone": "", "text": "PR #190 · merged"}]},
                {"key": "API-106", "title": "CART-336: two colours on the basket page", "url": "https://jira.example/browse/API-106", "status": "Closed", "tone": "done", "prs": [{"tone": "", "text": "PR #191 · merged"}]},
                {"key": "API-107", "title": "[BE] Remove the old script that prints stickers for every parcel", "url": "https://jira.example/browse/API-107", "status": "Closed", "tone": "done", "stage": {"state": "done", "word": "Over", "text": "Over · PR Watch", "reminded": "reminded 01:15", "yours": false}},
                {"key": "API-108", "title": "TAX - Improve mail text tone and address list", "url": "https://jira.example/browse/API-108", "status": "Closed", "tone": "done", "priority": "↑ High", "ptone": "high"},
                {"key": "API-109", "title": "Basket | GUEST checkout allows a gift above the maximum weight", "url": "https://jira.example/browse/API-109", "status": "Closed", "tone": "done", "comment": {"text": "Sam commented", "reminded": "", "yours": false}, "prs": [{"tone": "", "text": "PR #192 · merged"}]},
                {"key": "API-110", "title": "[BE] Search drops colour name filters without a hint", "url": "https://jira.example/browse/API-110", "status": "Closed", "tone": "done", "priority": "↑ High", "ptone": "high", "prs": [{"tone": "", "text": "PR #193 · merged"}]}
            ]
        }),
    ];
    if folded {
        groups.push(serde_json::json!({
            "id": "older-sprints",
            "title": "Older sprints",
            "count": "12",
            "fold": true,
            "open": false,
            "rows": [],
            "sprints": older_groups
        }));
    } else {
        groups.extend(older_groups);
    }
    groups.push(serde_json::json!({
        "id": "done",
        "title": "Done, no sprint",
        "count": "8",
        "fold": true,
        "open": false,
        "rows": []
    }));
    let body = serde_json::json!({
        "login": true,
        "kept": true,
        "lastRead": "as of 02:05",
        "count": 3,
        "questions": [{
            "key": "API-101",
            "id": "q1",
            "kind": "note",
            "title": "Should the nightly export retry before it reports a failure?"
        }],
        "groups": groups
    })
    .to_string();
    Tickets::parse(&body).expect("mockup tickets")
}

#[derive(Default)]
struct GuideShapes {
    lines: Vec<([egui::Pos2; 2], egui::Color32)>,
    paths: Vec<(Vec<egui::Pos2>, egui::Color32)>,
    texts: Vec<(String, egui::Pos2)>,
    words: Vec<Words>,
    boxes: Vec<egui::Rect>,
}

struct Words {
    text: String,
    rect: egui::Rect,
    colour: Option<egui::Color32>,
    cut: bool,
}

struct LevelsPane {
    palette: &'static theme::Palette,
    shapes: GuideShapes,
    tickets: TicketsState,
    folds: Folds,
    asking: Option<prw_window::ask::Ask>,
    starting: Option<prw_window::startask::StartAsk>,
    claim_wanted: Option<prw_window::claimask::ClaimTarget>,
    pressed: Option<CardAction>,
    watch: Option<prw_window::sessions::Watch>,
    show: Option<prw_window::rowactions::Show>,
    pending: prw_window::pending::Pending,
}

impl eframe::App for LevelsPane {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(self.palette.bg))
            .show(ui, |ui| {
                prw_window::ticketlist::MyTickets {
                    state: &mut self.tickets,
                    folds: &mut self.folds,
                    asking: &mut self.asking,
                    starting: &mut self.starting,
                    claim_wanted: &mut self.claim_wanted,
                    pressed: &mut self.pressed,
                    watch: &mut self.watch,
                    show: &mut self.show,
                    pending: &self.pending,
                }
                .ui(ui);
                let mut shapes = GuideShapes::default();
                let layer = ui.layer_id();
                ui.ctx().graphics(|graphics| {
                    if let Some(list) = graphics.get(layer) {
                        for clipped in list.all_entries() {
                            collect_shapes(&clipped.shape, &mut shapes);
                        }
                    }
                });
                self.shapes = shapes;
            });
    }
}

fn levels_harness(
    tickets: Tickets,
    palette: &'static theme::Palette,
) -> Harness<'static, LevelsPane> {
    levels_harness_wide(tickets, palette, 840.0)
}

fn levels_harness_wide(
    tickets: Tickets,
    palette: &'static theme::Palette,
    width: f32,
) -> Harness<'static, LevelsPane> {
    let mut state = LevelsPane {
        palette,
        shapes: GuideShapes::default(),
        tickets: TicketsState::new(),
        folds: Folds::default(),
        asking: None,
        starting: None,
        claim_wanted: None,
        pressed: None,
        watch: None,
        show: None,
        pending: prw_window::pending::Pending::default(),
    };
    state.tickets.answer = Some(tickets);
    state.tickets.picked = Some("API-104".into());
    let mut harness = prw_ui::kit_harness::builder(palette, crate::common::setup)
        .with_size(egui::vec2(width, 960.0))
        .with_render_cursor(false)
        .build_eframe(move |_cc| state);
    harness.run_steps(3);
    harness
}

fn render_levels_picture(
    tickets: Tickets,
    palette: &'static theme::Palette,
    folder: &std::path::Path,
    file: &str,
) {
    let mut harness = levels_harness(tickets, palette);
    let image = harness.render().expect("draw my tickets levels");
    std::fs::create_dir_all(folder).unwrap();
    image.save(folder.join(file)).unwrap();
}

#[test]
fn my_tickets_levels_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = std::path::Path::new(&folder);
    render_levels_picture(
        mockup_levels_world(true),
        &prw_ui::themes::DARCULA,
        folder,
        "after-dark.png",
    );
    render_levels_picture(
        mockup_levels_world(true),
        &prw_ui::themes::LIGHT,
        folder,
        "after-light.png",
    );
}

#[test]
fn levels_harness_uses_the_light_theme_visuals_for_light_palette() {
    let harness = levels_harness(mockup_levels_world(true), &prw_ui::themes::LIGHT);
    assert_eq!(harness.ctx.theme(), egui::Theme::Light);
    assert_eq!(
        harness.ctx.global_style().visuals.override_text_color,
        Some(prw_ui::themes::LIGHT.text)
    );
    assert_eq!(
        harness.ctx.global_style().visuals.weak_text_color,
        Some(prw_ui::themes::LIGHT.muted)
    );
}

#[test]
fn older_sprints_fold_hides_and_reopens_across_rereads() {
    let mut folds = Folds::default();
    let older_key = Folds::status("older-sprints");
    assert!(!folds.open(&older_key, false));
    folds.keep(&older_key, true);
    assert!(folds.open(&older_key, false));

    let body = serde_json::json!({
        "login": true,
        "kept": true,
        "groups": [
            {
                "id": "past:23",
                "title": "Acme Sprint 23",
                "note": "ended Wed 25 Nov · 1",
                "fold": true,
                "open": false,
                "rows": [{"key": "API-230", "title": "Latest ended ticket"}]
            },
            {
                "id": "older-sprints",
                "title": "Older sprints",
                "note": "2",
                "fold": true,
                "open": false,
                "rows": [],
                "sprints": [
                    {
                        "id": "past:22",
                        "title": "Acme Sprint 22",
                        "note": "ended Wed 11 Nov · 1",
                        "fold": true,
                        "open": false,
                        "rows": [{"key": "API-220", "title": "Older sprint 22 ticket"}]
                    },
                    {
                        "id": "past:21",
                        "title": "Acme Sprint 21",
                        "note": "ended Wed 28 Oct · 1",
                        "fold": true,
                        "open": false,
                        "rows": [{"key": "API-210", "title": "Older sprint 21 ticket"}]
                    }
                ]
            },
            {
                "id": "done",
                "title": "Done, no sprint",
                "note": "1",
                "fold": true,
                "open": false,
                "rows": [{"key": "API-200", "title": "Unsprinted done ticket"}]
            }
        ]
    })
    .to_string();
    let tickets = Tickets::parse(&body).unwrap();
    let (mut harness, _) =
        tickets_window("older-sprints.json", vec![Ok(tickets.clone()), Ok(tickets)]);
    let older_y = harness.get_by_label("Older sprints").rect().min.y;
    let done_y = harness.get_by_label("Done, no sprint").rect().min.y;
    assert!(older_y < done_y, "Older sprints sits above Done, no sprint");
    assert!(harness.query_by_label("Acme Sprint 22").is_none());
    assert!(harness.query_by_label("Acme Sprint 21").is_none());

    harness.get_by_label("Older sprints").click();
    harness.run_steps(3);
    harness.get_by_label("Acme Sprint 22");
    harness.get_by_label("Acme Sprint 21");
    assert!(harness.query_by_label("Older sprint 22 ticket").is_none());

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    harness.get_by_label("Acme Sprint 22");
}

fn collect_shapes(shape: &egui::Shape, out: &mut GuideShapes) {
    match shape {
        egui::Shape::Vec(items) => {
            for item in items {
                collect_shapes(item, out);
            }
        }
        egui::Shape::LineSegment { points, stroke } => {
            out.lines.push((*points, stroke.color));
        }
        egui::Shape::Path(path) => {
            if let egui::epaint::ColorMode::Solid(colour) = path.stroke.color {
                out.paths.push((path.points.clone(), colour));
            }
        }
        egui::Shape::Text(text) => {
            out.texts.push((text.galley.text().to_owned(), text.pos));
            out.words.push(Words {
                text: text.galley.text().to_owned(),
                rect: egui::Rect::from_min_size(text.pos, text.galley.size()),
                colour: text
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|part| part.format.color),
                cut: text.galley.elided,
            });
        }
        egui::Shape::Rect(shape) => {
            let filled = shape.fill != egui::Color32::TRANSPARENT;
            if filled || !shape.stroke.is_empty() {
                out.boxes.push(shape.rect);
            }
        }
        _ => {}
    }
}

#[test]
fn tree_guides_follow_the_band_group_and_sub_line_rules() {
    let body = serde_json::json!({
        "login": true,
        "kept": true,
        "groups": [
            {
                "id": "active:24",
                "title": "Acme Sprint 24",
                "count": "2",
                "fold": true,
                "open": true,
                "rows": [],
                "sprints": [{
                "id": "status:24:pending",
                "title": "Pending",
                "note": "2",
                "fold": true,
                "open": true,
                "rows": [
                    {
                        "key": "API-11",
                        "title": "First group ticket",
                        "status": "Pending",
                        "tone": "todo",
                        "quiet": {"status": true},
                        "stage": {"state": "done", "word": "", "text": "6 PRs merged"}
                    },
                    {
                        "key": "API-12",
                        "title": "Last group ticket",
                        "status": "Pending",
                        "tone": "todo",
                        "quiet": {"status": true}
                    }
                ]
            },
            {
                "id": "status:24:closed",
                "title": "Closed",
                "fold": true,
                "open": false,
                "rows": []
            }]
            },
            {
                "id": "started",
                "title": "Started, outside this sprint",
                "count": "1",
                "fold": true,
                "open": true,
                "rows": [
                    {
                        "key": "API-10",
                        "title": "Direct band ticket",
                        "status": "Testing",
                        "tone": "prog"
                    }
                ]
            }
        ]
    })
    .to_string();
    let tickets = Tickets::parse(&body).unwrap();
    let harness = levels_harness(tickets, &theme::SPRING_NIGHT);
    let shapes = &harness.state().shapes;
    let guide = theme::SPRING_NIGHT.guide;
    let guide_lines: Vec<[egui::Pos2; 2]> = shapes
        .lines
        .iter()
        .filter(|(_, c)| *c == guide)
        .map(|(pts, _)| *pts)
        .collect();
    let guide_paths: Vec<&Vec<egui::Pos2>> = shapes
        .paths
        .iter()
        .filter(|(_, c)| *c == guide)
        .map(|(pts, _)| pts)
        .collect();

    let band_ticket = harness
        .get_by_role_and_label(egui::Role::Button, "Direct band ticket")
        .rect();
    assert!(
        !guide_lines
            .iter()
            .any(|pts| pts[0].y >= band_ticket.top() && pts[0].y <= band_ticket.bottom())
            && !guide_paths.iter().any(|pts| pts
                .iter()
                .any(|p| p.y >= band_ticket.top() && p.y <= band_ticket.bottom())),
        "a ticket directly under a section draws no guide"
    );

    let first_ticket = harness
        .get_by_role_and_label(egui::Role::Button, "First group ticket")
        .rect();
    let last_ticket = harness
        .get_by_role_and_label(egui::Role::Button, "Last group ticket")
        .rect();
    let cx1 = theme::PAD + theme::TREE_STEP + theme::CARET / 2.0;
    let cx2 = theme::PAD + 2.0 * theme::TREE_STEP + theme::CARET / 2.0;
    let first_cy = first_ticket.top() + theme::TICKET_ROW / 2.0;
    let last_cy = last_ticket.top() + theme::TICKET_ROW / 2.0;
    let sub_cy = first_ticket.top() + theme::TICKET_ROW + theme::SUB_ROW / 2.0;
    let sub_end = theme::PAD + 3.0 * theme::TREE_STEP - 4.0;

    assert!(
        guide_lines
            .iter()
            .any(|pts| (pts[0].x - cx1).abs() < 0.5 && (pts[0].y - first_cy).abs() < 0.5),
        "first ticket in group has a tee guide"
    );
    assert!(
        guide_paths.iter().any(|pts| {
            pts.len() >= 8
                && (pts[0].x - cx1).abs() < 0.5
                && (pts.last().unwrap().y - last_cy).abs() < 0.5
        }),
        "last ticket in group has a round corner guide"
    );
    assert!(
        guide_paths.iter().any(|pts| {
            pts.len() >= 8
                && (pts[0].x - cx2).abs() < 0.5
                && (pts.last().unwrap().y - sub_cy).abs() < 0.5
                && (pts.last().unwrap().x - sub_end).abs() < 0.5
        }),
        "sub-line has a round corner guide joining its ticket"
    );

    let cx0 = theme::PAD + theme::CARET / 2.0;
    assert!(
        !guide_paths.iter().any(|pts| (pts[0].x - cx0).abs() < 0.5),
        "a section draws no line under its chevron"
    );
    let hair = theme::SPRING_NIGHT.hair;
    let line_under = |label: &str| {
        let head = harness.get_by_label(label).rect();
        shapes.lines.iter().any(|(pts, colour)| {
            *colour == hair
                && (pts[0].y - head.bottom()).abs() < 0.75
                && (pts[0].x - (theme::PAD + theme::TREE_STEP)).abs() < 0.5
        })
    };
    assert!(
        line_under("Closed"),
        "a line divides one group from the next"
    );
    assert!(!line_under("Pending"), "an open group has no line under it");
}

#[test]
fn every_section_is_a_fold_header_and_starts_as_set() {
    let harness = levels_harness(mockup_levels_world(true), &theme::SPRING_NIGHT);
    for (title, open) in [
        ("Questions", true),
        ("Acme Sprint 24", true),
        ("Started, outside this sprint", true),
        ("Older sprints", false),
        ("Done, no sprint", false),
    ] {
        let head = harness.get_by_role_and_label(egui::Role::Button, title);
        assert_eq!(head.rect().height(), theme::HEAD_ROW, "{title}");
        let toggled = head.accesskit_node().toggled();
        assert_eq!(
            toggled == Some(egui::accesskit::Toggled::True),
            open,
            "{title}: {toggled:?}"
        );
        assert!(toggled.is_some(), "{title} folds");
    }
    harness.get_by_label("Should the nightly export retry before it reports a failure?");
    harness.get_by_label("Pending");
    harness.get_by_role_and_label(
        egui::Role::Button,
        "[BE] SHIP-316 | Parcel stickers service",
    );
    assert!(harness.query_by_label("Acme Sprint 22").is_none());
}

#[test]
fn inner_levels_are_group_folds_one_column_in() {
    let mut harness = levels_harness(mockup_levels_world(true), &theme::SPRING_NIGHT);
    harness.get_by_label("Older sprints").click();
    harness.run_steps(3);
    for title in ["Pending", "Acme Sprint 22"] {
        assert_eq!(
            harness.get_by_label(title).rect().height(),
            theme::GROUP_ROW,
            "{title}"
        );
    }
    let x_of = |prefix: &str| -> f32 {
        harness
            .state()
            .shapes
            .texts
            .iter()
            .find(|(text, _)| text.starts_with(prefix))
            .unwrap_or_else(|| panic!("missing text {prefix:?}"))
            .1
            .x
    };
    let inner = theme::PAD + 2.0 * theme::TREE_STEP;
    for title in ["Pending", "Acme Sprint 22"] {
        assert!(
            (x_of(title) - inner).abs() < 0.5,
            "{title}: {}",
            x_of(title)
        );
    }
}

#[test]
fn sections_touch_with_no_gap() {
    let harness = levels_harness(mockup_levels_world(true), &theme::SPRING_NIGHT);
    let rect = |label: &str| harness.get_by_label(label).rect();
    let meets = |above: &str, below: &str| {
        assert!(
            (rect(above).bottom() - rect(below).top()).abs() < 0.5,
            "{above} ends at {}, {below} starts at {}",
            rect(above).bottom(),
            rect(below).top()
        );
    };
    meets(
        "Should the nightly export retry before it reports a failure?",
        "Acme Sprint 24",
    );
    meets("Closed", "Started, outside this sprint");
    meets("[BE] SHIP-316 | Parcel stickers service", "Acme Sprint 23");
    meets("Older sprints", "Done, no sprint");
}

#[test]
fn levels_hold_their_indents_and_heights() {
    let tickets = mockup_levels_world(true);
    let harness = levels_harness(tickets, &theme::SPRING_NIGHT);
    for title in ["Questions", "Acme Sprint 24", "Acme Sprint 23"] {
        assert_eq!(
            harness.get_by_label(title).rect().height(),
            theme::HEAD_ROW,
            "{title}"
        );
    }
    assert_eq!(
        harness.get_by_label("Pending").rect().height(),
        theme::GROUP_ROW
    );
    assert_eq!(
        harness
            .get_by_role_and_label(
                egui::Role::Button,
                "[BE] SHIP-316 | Parcel stickers service"
            )
            .rect()
            .height(),
        theme::TICKET_ROW + theme::SUB_ROW
    );
    assert_eq!(
        harness
            .get_by_role_and_label(egui::Role::Button, "SHOP-336: Hide delivered parcel rows")
            .rect()
            .height(),
        theme::TICKET_ROW
    );
    assert_eq!(
        harness
            .get_by_label("Should the nightly export retry before it reports a failure?")
            .rect()
            .height(),
        theme::TICKET_ROW
    );

    let shapes = &harness.state().shapes;
    let x_of = |prefix: &str| -> f32 {
        shapes
            .texts
            .iter()
            .find(|(text, _)| text.starts_with(prefix))
            .unwrap_or_else(|| panic!("missing text {prefix:?}"))
            .1
            .x
    };
    let x2 = theme::PAD + 2.0 * theme::TREE_STEP;
    let x3 = theme::PAD + 3.0 * theme::TREE_STEP;
    let head = theme::PAD + theme::CARET + 2.0;
    for title in ["Questions", "Acme Sprint 24", "Acme Sprint 23"] {
        assert!((x_of(title) - head).abs() < 0.5, "{title}: {}", x_of(title));
    }
    assert!((x_of("Pending") - x2).abs() < 0.5, "group sits one step in");
    assert!(
        (x_of("API-104 ↗") - x2).abs() < 0.5,
        "a section's ticket sits one step in"
    );
    assert!(
        (x_of("API-102 ↗") - x3).abs() < 0.5,
        "group ticket sits one step under group"
    );
    assert!(
        (x_of("6 PRs merged") - x3).abs() < 0.5,
        "sub-line starts under ticket key"
    );
}

#[test]
fn picked_ticket_in_older_sprint_opens_both_folds() {
    let body = serde_json::json!({
        "login": true,
        "kept": true,
        "groups": [
            {
                "id": "older-sprints",
                "title": "Older sprints",
                "note": "1",
                "fold": true,
                "open": false,
                "rows": [],
                "sprints": [
                    {
                        "id": "past:15",
                        "title": "Acme Sprint 15",
                        "note": "ended Wed 5 Aug · 1",
                        "fold": true,
                        "open": false,
                        "rows": [{"key": "API-150", "title": "Fix old export"}]
                    }
                ]
            }
        ]
    })
    .to_string();
    let tickets = Tickets::parse(&body).unwrap();
    let (mut harness, _) = tickets_window("picked-older.json", vec![Ok(tickets)]);
    assert!(harness.query_by_label("Fix old export").is_none());

    harness.state_mut().state.tickets.show_row("API-150".into());
    harness.run_steps(4);
    assert!(harness
        .state()
        .state
        .folds
        .open(&Folds::status("older-sprints"), false));
    assert!(harness
        .state()
        .state
        .folds
        .open(&Folds::status("past:15"), false));
    harness.get_by_role_and_label(egui::Role::Button, "Fix old export");
}

#[test]
fn my_tickets_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("My tickets").draws_fewer_rows_than_it_holds();
}

fn titled(world: &str, rows: &str) -> &'static str {
    let mut value: serde_json::Value = serde_json::from_str(world).expect("a valid world");
    let list = value
        .pointer_mut(rows)
        .and_then(serde_json::Value::as_array_mut)
        .expect("the world has the rows");
    for (at, row) in list.iter_mut().enumerate() {
        row["title"] = format!("Ticket row {at}").into();
    }
    Box::leak(value.to_string().into_boxed_str())
}

#[test]
fn a_ticket_picked_out_of_view_is_scrolled_in() {
    let rows = "/groups/0/sprints/0/rows";
    let long = titled(
        crate::long::Long::world(fixed::TICKETS_WORLD, &[(rows, 60)]),
        rows,
    );
    let mut prs =
        serde_json::from_str::<prw_window::myprs::MyPrs>(fixed::WORLD).expect("a my-prs world");
    prs.jira_signed_in = true;
    let prw = fixed::Fixed::new(prs, long, fixed::REVIEWS_WORLD);
    let mut harness = crate::screen::window("tickets-scroll-in", prw, |app| {
        crate::screen::only(app, Pane::Tickets);
    });
    harness.run_steps(8);
    let key = {
        let answer = harness.state().state.tickets.answer.as_ref();
        answer.expect("an answer is in").groups[0].sprints[0].rows[50]
            .key
            .clone()
    };
    assert!(
        harness.query_by_label("Ticket row 50").is_none(),
        "row 50 starts out of view, not drawn"
    );
    harness.state_mut().state.tickets.show_row(key);
    harness.run_steps(8);
    harness.get_by_label("Ticket row 50");
}

#[test]
fn a_ticket_waiting_on_a_teammate_subtask_shows_wait_text_and_link() {
    let body = r#"{
        "login": true,
        "count": 1,
        "groups": [{
            "id": "open",
            "title": "Open",
            "open": true,
            "rows": [{
                "key": "PRJ-10",
                "title": "Main story",
                "url": "https://jira.example/browse/PRJ-10",
                "status": "In Progress",
                "tone": "prog",
                "now": {
                    "kind": "waits",
                    "tone": "",
                    "label": "",
                    "text": "Waits on Alex Doe: PRJ-12, Open",
                    "href": "https://jira.example/browse/PRJ-12"
                },
                "stage": {
                    "text": "",
                    "reminded": "",
                    "yours": false,
                    "href": "https://jira.example/browse/PRJ-12"
                },
                "work": {"parts": [{"name": "Plan", "state": "done"}]},
                "card": {
                    "say": "Waits on Alex Doe: PRJ-12, Open",
                    "owner": "Nothing for you now:",
                    "tone": "",
                    "href": "https://jira.example/browse/PRJ-12",
                    "criteria": []
                }
            }]
        }]
    }"#;
    let parsed = Tickets::parse(body).expect("valid teammate wait tickets");
    let row = parsed.row("PRJ-10").expect("row PRJ-10");
    let now = row.now.as_ref().expect("now owner line");
    assert_eq!(now.text, "Waits on Alex Doe: PRJ-12, Open");
    assert_eq!(now.href, "https://jira.example/browse/PRJ-12");
    let card = row.card.as_ref().expect("card");
    assert_eq!(card.say, "Waits on Alex Doe: PRJ-12, Open");
    assert_eq!(card.href, "https://jira.example/browse/PRJ-12");

    let (mut harness, _, _) = window_with("teammate-wait", vec![Ok(parsed)]);
    harness.run_steps(4);
    harness
        .state_mut()
        .state
        .folds
        .keep(&Folds::ticket("PRJ-10"), true);
    harness.run_steps(4);
    harness.get_by_role_and_label(egui::Role::Link, "Waits on Alex Doe: PRJ-12, Open \u{2197}");
}

#[test]
fn started_story_shows_one_line_folded_plan_above_subtasks_and_expands_on_click() {
    use prw_ui::themes::Scheme;
    let mut tickets = started_world();
    let card = tickets.groups[0].rows[0].card.clone();
    let work = tickets.groups[0].rows[0].work.clone();
    let story = &mut tickets.groups[0].rows[1];
    story.work = work;
    story.card = card;

    for dark in [true, false] {
        let (mut harness, _, _) = window_with(
            &format!("calm-folded-plan-{dark}.json"),
            vec![Ok(tickets.clone())],
        );
        theme::install(&harness.ctx, Scheme::default_for(dark).palette);
        harness
            .get_by_role_and_label(egui::Role::Button, "Cancel the order")
            .click();
        harness.run_steps(4);

        let plan_btn = harness
            .get_by_role_and_label(egui::Role::Button, "Plan · 2 items")
            .rect();
        let subtask_rect = harness
            .get_by_role_and_label(egui::Role::Button, "Keep the gift flag in the order")
            .rect();
        assert!(
            plan_btn.bottom() <= subtask_rect.top() + 0.5,
            "1-line Plan fold sits above subtasks"
        );
        assert!(
            harness
                .query_by_label("An event with ce_type a-b.v1 adds it")
                .is_none(),
            "plan criteria stay hidden until clicked"
        );
        assert!(
            harness.query_by_label("Fully automatic").is_none(),
            "Fully automatic switch stays hidden until clicked"
        );

        harness
            .get_by_role_and_label(egui::Role::Button, "Plan · 2 items")
            .click();
        harness.run_steps(4);
        harness.get_by_label("An event with ce_type a-b.v1 adds it");
        harness.get_by_label("Fully automatic");
    }
}

#[test]
fn ended_and_parked_rows_show_stop_on_the_row_and_confirm_before_sending() {
    let mut tickets = started_world();
    let row = &mut tickets.groups[0].rows[0];
    row.now = Some(prw_window::tickets::OwnerLine {
        kind: "ended".into(),
        tone: "you".into(),
        label: String::new(),
        text: "Its session ended".into(),
        ..prw_window::tickets::OwnerLine::default()
    });
    let (mut harness, _, actions) = window_with("ended-row-stop.json", vec![Ok(tickets.clone())]);
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Stop the session on API-191?");
    assert!(actions.lock().unwrap().is_empty());
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(4);
    assert_eq!(
        *actions.lock().unwrap(),
        [CardAction::Ticket {
            key: "API-191".into(),
            version: Some(prw_types::StateVersion::new(14)),
            press: TicketPress::Stop,
        }]
    );

    let parked_row = &mut tickets.groups[0].rows[0];
    parked_row.now = None;
    parked_row.stage = Some(prw_window::tickets::Note {
        text: "Planning · parked".into(),
        reminded: String::new(),
        yours: false,
        parked: true,
        ..prw_window::tickets::Note::default()
    });
    let (mut harness_parked, _, actions_parked) =
        window_with("parked-row-stop.json", vec![Ok(tickets)]);
    harness_parked.run_steps(3);
    harness_parked
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness_parked.run_steps(3);
    harness_parked
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness_parked.run_steps(4);
    assert_eq!(
        *actions_parked.lock().unwrap(),
        [CardAction::Ticket {
            key: "API-191".into(),
            version: Some(prw_types::StateVersion::new(14)),
            press: TicketPress::Stop,
        }]
    );
}

const NARROW: f32 = 520.0;

fn pending_world(rows: &serde_json::Value) -> Tickets {
    let body = serde_json::json!({
        "login": true,
        "kept": true,
        "questions": [{"key": "API-1", "id": "q1", "kind": "note", "title": "Keep the old header?"}],
        "groups": [{
            "id": "active:24",
            "title": "Acme Sprint 24",
            "fold": true,
            "open": true,
            "sprints": [{
                "id": "status:24:pending",
                "title": "Pending",
                "fold": true,
                "open": true,
                "rows": rows
            }]
        }]
    });
    Tickets::parse(&body.to_string()).expect("a tickets world")
}

fn pending_pane(rows: &serde_json::Value, width: f32) -> Harness<'static, LevelsPane> {
    levels_harness_wide(pending_world(rows), &theme::SPRING_NIGHT, width)
}

fn row_rect(harness: &Harness<'static, LevelsPane>, title: &str) -> egui::Rect {
    harness
        .get_by_role_and_label(egui::Role::Button, title)
        .rect()
}

fn icon_rects(harness: &Harness<'static, LevelsPane>, key: &str) -> [egui::Rect; 2] {
    ["Open Detail for", "Chat about"].map(|name| {
        harness
            .get_by_role_and_label(egui::Role::Button, &format!("{name} {key}"))
            .rect()
    })
}

fn words<'a>(harness: &'a Harness<'static, LevelsPane>, text: &str) -> &'a Words {
    let mut found = harness.state().shapes.words.iter();
    found
        .find(|words| words.text == text)
        .unwrap_or_else(|| panic!("{text:?} is painted"))
}

fn plain_rows() -> serde_json::Value {
    serde_json::json!([
        {"key": "API-11", "title": "First ticket", "status": "Testing", "tone": "prog", "points": "3 pts"},
        {"key": "API-12", "title": "Second ticket", "stage": {"state": "done", "word": "", "text": "6 PRs merged"}}
    ])
}

fn right_edges(harness: &Harness<'static, LevelsPane>) -> Vec<(&'static str, f32, f32)> {
    [
        "Questions",
        "Keep the old header?",
        "Acme Sprint 24",
        "Pending",
        "First ticket",
        "Second ticket",
    ]
    .map(|name| {
        let rect = harness.get_by_label(name).rect();
        (name, rect.left(), rect.right())
    })
    .to_vec()
}

#[test]
fn a_wide_list_ends_every_part_at_one_edge() {
    let harness = pending_pane(&plain_rows(), 1600.0);
    for (name, left, right) in right_edges(&harness) {
        assert_eq!((left, right), (0.0, 1600.0), "{name}");
    }
    for icon in icon_rects(&harness, "API-11") {
        assert!(icon.right() <= 1600.0 - theme::PAD, "{icon}");
    }
}

#[test]
fn the_list_fills_its_pane_at_every_width() {
    for width in [NARROW, 640.0, 1080.0, 1600.0] {
        let harness = pending_pane(&plain_rows(), width);
        for (name, left, right) in right_edges(&harness) {
            assert_eq!((left, right), (0.0, width), "{name} at {width}");
        }
        if width >= theme::MEDIUM {
            let points = words(&harness, "3").rect;
            assert!(
                (points.right() - (width - theme::PAD)).abs() < 0.5,
                "the last column ends at the pane's edge at {width}: {points}"
            );
        }
    }
}

#[test]
fn a_wide_list_shows_a_100_character_title_whole() {
    let title = "Show the booking reference on the parcel label when the customer changes the pickup point after dark";
    assert_eq!(title.chars().count(), 100);
    let rows = serde_json::json!([{
        "key": "API-11", "title": title, "status": "In Progress", "tone": "prog",
        "points": "13 pts", "priority": "= Medium", "ptone": "medium"
    }]);
    let harness = pending_pane(&rows, 1600.0);
    for fact in ["In Progress", "13", "="] {
        words(&harness, fact);
    }
    let [detail, chat] = icon_rects(&harness, "API-11");
    let painted = words(&harness, title);
    assert!(!painted.cut, "the title is painted whole: {}", painted.rect);
    assert!(painted.rect.right() <= detail.left().min(chat.left()));
}

fn pointed_rows() -> serde_json::Value {
    let row = |key: &str, title: &str, points: &str| {
        serde_json::json!({
            "key": key, "title": title, "points": points, "priority": "= Medium", "ptone": "medium"
        })
    };
    serde_json::json!([
        row("API-11", "Eight points", "8 pts"),
        row("API-12", "Thirteen points", "13 pts")
    ])
}

#[test]
fn points_are_a_plain_number_with_no_box() {
    for width in [NARROW, 1600.0] {
        let harness = pending_pane(&pointed_rows(), width);
        for (number, title) in [("8", "Eight points"), ("13", "Thirteen points")] {
            let points = words(&harness, number);
            assert_eq!(
                points.colour,
                Some(theme::SPRING_NIGHT.muted),
                "{number} at {width}"
            );
            let row = row_rect(&harness, title);
            let spot = points.rect.center();
            let boxed = harness
                .state()
                .shapes
                .boxes
                .iter()
                .find(|painted| painted.contains(spot) && painted.width() < row.width());
            assert_eq!(boxed, None, "{number} at {width} stands in no box");
        }
    }
}

#[test]
fn points_stand_centred_in_a_column_as_wide_as_the_widest() {
    let harness = pending_pane(&pointed_rows(), 1600.0);
    let (eight, thirteen) = (words(&harness, "8").rect, words(&harness, "13").rect);
    assert!(
        (eight.center().x - thirteen.center().x).abs() < 0.5,
        "{eight} and {thirteen} share a centre"
    );
    let priority = words(&harness, "=").rect;
    assert!(
        (priority.left() - thirteen.right() - theme::WIDE_GAP).abs() < 1.0,
        "the column ends with its widest number: {thirteen}, then {priority}"
    );
}

#[test]
fn narrow_points_take_the_room_of_their_own_text() {
    let harness = pending_pane(&pointed_rows(), NARROW);
    let key = words(&harness, "API-11 \u{2197}").rect;
    let eight = words(&harness, "8").rect;
    let priority = words(&harness, "=").rect;
    assert!(
        (eight.left() - key.left()).abs() < 1.0,
        "{eight} under {key}"
    );
    assert!(
        (priority.left() - eight.right() - theme::SMALL_GAP).abs() < 1.0,
        "{eight}, then {priority}"
    );
}

#[test]
fn points_say_what_they_are_on_hover() {
    for width in [NARROW, 1600.0] {
        let mut harness = pending_pane(&pointed_rows(), width);
        let spot = words(&harness, "8").rect.center();
        harness.hover_at(spot);
        harness.run_steps(8);
        assert!(
            harness.query_by_label("8 story points").is_some(),
            "at {width}"
        );
    }
}

#[test]
fn a_narrow_row_with_only_icons_puts_them_on_its_first_line_under_the_head() {
    let long = "6 PRs merged, and the next one waits for a review of its cache keys ".repeat(3);
    let rows = serde_json::json!([{
        "key": "API-11",
        "title": "Only icons",
        "status": "Pending",
        "priority": "= Medium",
        "quiet": {"status": true, "priority": true},
        "stage": {"state": "done", "word": "", "text": long}
    }]);
    let harness = pending_pane(&rows, NARROW);
    let row = row_rect(&harness, "Only icons");
    assert_eq!(row.height(), theme::TICKET_ROW + theme::SUB_ROW);
    let line = egui::Rect::from_min_max(
        egui::pos2(row.left(), row.top() + theme::TICKET_ROW),
        row.max,
    );
    let [detail, chat] = icon_rects(&harness, "API-11");
    for icon in [detail, chat] {
        assert!(line.contains(icon.center()), "{icon} is in {line}");
    }
    assert!((chat.right().max(detail.right()) - (row.right() - theme::PAD)).abs() < 0.5);
    let said = words(&harness, &long).rect;
    assert!(
        said.right() <= detail.left().min(chat.left()),
        "{said} ends left of {detail} and {chat}"
    );
}

#[test]
fn a_narrow_row_that_needs_its_second_line_keeps_it() {
    let stage = serde_json::json!({"state": "done", "word": "", "text": "6 PRs merged"});
    let one_row_alone = "walk the flow of the release page and say which form should stay";
    let cases = [
        (
            "a status",
            serde_json::json!({"status": "Testing", "tone": "prog", "stage": stage}),
            1.0,
        ),
        (
            "points",
            serde_json::json!({"points": "8 pts", "stage": stage}),
            1.0,
        ),
        (
            "a word press",
            serde_json::json!({"button": {"act": "start", "label": "Start"}, "stage": stage}),
            1.0,
        ),
        ("no line under the head", serde_json::json!({}), 0.0),
        (
            "a line that needs two rows beside the icons",
            serde_json::json!({"now": {"kind": "", "tone": "you", "label": "You:", "text": one_row_alone}}),
            1.0,
        ),
    ];
    for (name, mut row, lines) in cases {
        row["key"] = "API-11".into();
        row["title"] = "Keeps its line".into();
        let harness = pending_pane(&serde_json::json!([row]), NARROW);
        let rect = row_rect(&harness, "Keeps its line");
        assert_eq!(
            rect.height(),
            theme::TICKET_ROW + theme::ROW + theme::SUB_ROW * lines,
            "{name}"
        );
        let second = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + theme::TICKET_ROW),
            egui::vec2(rect.width(), theme::ROW),
        );
        for icon in icon_rects(&harness, "API-11") {
            assert!(second.contains(icon.center()), "{name}: {icon} in {second}");
        }
        if name == "a word press" {
            let start = harness.get_by_label("Start").rect();
            assert!(second.contains(start.center()), "{start} in {second}");
        }
    }
}

#[test]
fn guides_meet_the_lines_of_a_narrow_row_with_only_icons() {
    let stage = serde_json::json!({"state": "done", "word": "", "text": "6 PRs merged"});
    let rows = serde_json::json!([
        {"key": "API-11", "title": "One line", "stage": stage},
        {"key": "API-12", "title": "Two lines", "stage": stage, "later": "Plan takes it later"}
    ]);
    let harness = pending_pane(&rows, NARROW);
    let shapes = &harness.state().shapes;
    let guide = theme::SPRING_NIGHT.guide;
    let x = theme::PAD + 2.0 * theme::TREE_STEP + theme::CARET / 2.0;
    let line_cy = |title: &str, at: f32| {
        row_rect(&harness, title).top() + theme::TICKET_ROW + theme::SUB_ROW * (at + 0.5)
    };
    for last in [line_cy("One line", 0.0), line_cy("Two lines", 1.0)] {
        assert!(
            shapes.paths.iter().any(|(points, colour)| *colour == guide
                && (points[0].x - x).abs() < 0.5
                && points.last().is_some_and(|end| (end.y - last).abs() < 0.5)),
            "a round corner meets the last line at {last}"
        );
    }
    let first = line_cy("Two lines", 0.0);
    assert!(
        shapes.lines.iter().any(|(points, colour)| *colour == guide
            && (points[0].x - x).abs() < 0.5
            && (points[0].y - first).abs() < 0.5),
        "a tee meets the first of two lines at {first}"
    );
}

fn opened_urls(harness: &Harness<'static, App>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect()
}

fn tickets_with_row(row: &serde_json::Value) -> Tickets {
    let body = serde_json::json!({
        "login": true,
        "count": 1,
        "lastRead": "as of 14:41",
        "groups": [{
            "id": "sprint:24",
            "title": "Sprint 24",
            "fold": true,
            "open": true,
            "rows": [row]
        }]
    });
    Tickets::parse(&body.to_string()).expect("valid tickets fixture")
}

#[test]
fn clicking_an_open_pr_link_in_my_tickets_opens_my_prs() {
    let prs = serde_json::from_str::<prw_window::myprs::MyPrs>(common::fixed::WORLD)
        .expect("valid my-prs fixture");
    let key = prs.band.cards[0].key.clone();
    let (repo, num) = key.split_once('#').expect("key has #");
    let tickets = tickets_with_row(&serde_json::json!({
        "key": "API-11",
        "title": "Open PR ticket",
        "status": "In Progress",
        "tone": "prog",
        "now": {
            "kind": "pr",
            "tone": "run",
            "label": "",
            "text": "PR #101",
            "href": format!("#my-prs/{repo}/{num}")
        }
    }));
    let (mut harness, _, _) = window_with("pr-link-mine.json", vec![Ok(tickets)]);
    harness.state_mut().state.my_prs = Some(prs);
    harness.run_steps(2);
    assert!(harness.query_by_label("PR #101 \u{2197}").is_none());
    harness.get_by_label("PR #101").click();
    harness.step();
    assert_eq!(opened_urls(&harness), Vec::<String>::new());
    harness.run_steps(3);
    assert!(harness.state().on_screen(Pane::List));
    assert!(harness.state().on_screen(Pane::Detail));
    assert_eq!(
        harness.state().state.selected.as_deref(),
        Some(key.as_str())
    );
}

#[test]
fn clicking_a_teammate_pr_link_in_my_tickets_opens_reviews() {
    let reviews = common::watching::cards_world();
    let key = reviews.band.bands[0].rows[0].key.clone();
    let (repo, num) = key.split_once('#').expect("key has #");
    let tickets = tickets_with_row(&serde_json::json!({
        "key": "API-12",
        "title": "Teammate PR ticket",
        "status": "In Progress",
        "tone": "prog",
        "now": {
            "kind": "pr",
            "tone": "run",
            "label": "",
            "text": "Teammate PR",
            "href": format!("#{repo}/{num}")
        }
    }));
    let (mut harness, _, _) = window_with("pr-link-reviews.json", vec![Ok(tickets)]);
    harness.state_mut().state.reviews.set_answer(Some(reviews));
    harness.run_steps(2);
    assert!(harness.query_by_label("Teammate PR \u{2197}").is_none());
    harness.get_by_label("Teammate PR").click();
    harness.step();
    assert_eq!(opened_urls(&harness), Vec::<String>::new());
    harness.run_steps(3);
    assert!(harness.state().on_screen(Pane::Reviews));
    assert_eq!(harness.state().state.reviews.picked(), Some(key.as_str()));
}

#[test]
fn clicking_a_merged_pr_link_opens_merged_today_or_unlisted_detail() {
    let merged = common::watching::merged_world();
    let key = merged
        .list(prw_window::merged::Which::Mine)
        .expect("mine merged list")
        .rows[0]
        .key
        .clone();
    let (repo, num) = key.split_once('#').expect("key has #");
    let tickets = tickets_with_row(&serde_json::json!({
        "key": "API-13",
        "title": "Merged PR ticket",
        "status": "In Progress",
        "tone": "prog",
        "stage": {
            "state": "done",
            "word": "",
            "text": "#99 merged \u{00b7} after-merge waits",
            "href": format!("#my-prs/{repo}/{num}")
        }
    }));
    let (mut harness, _, _) = window_with("pr-link-merged.json", vec![Ok(tickets)]);
    let heading = format!("{}-heading", prw_window::merged::Which::Mine.key());
    harness.state_mut().state.my_prs = Some(prw_window::myprs::MyPrs::default());
    harness.state_mut().state.merged.set_answer(Some(merged));
    harness
        .state_mut()
        .state
        .folds
        .keep(&Folds::merged(&heading), false);
    harness.run_steps(2);
    assert!(harness
        .query_by_label("#99 merged \u{00b7} after-merge waits \u{2197}")
        .is_none());
    harness
        .get_by_label("#99 merged \u{00b7} after-merge waits")
        .click();
    harness.step();
    assert_eq!(opened_urls(&harness), Vec::<String>::new());
    harness.run_steps(3);
    assert!(harness.state().on_screen(Pane::List));
    assert!(harness.state().on_screen(Pane::Detail));
    assert!(harness
        .state()
        .state
        .folds
        .open(&Folds::merged(&heading), false));
    assert!(harness.state().state.unlisted_pr().is_some());
}

#[test]
fn clicking_an_internal_pr_link_in_detail_linked_prs_opens_that_pr() {
    let prs = serde_json::from_str::<prw_window::myprs::MyPrs>(common::fixed::WORLD)
        .expect("valid my-prs fixture");
    let key = prs.band.cards[0].key.clone();
    let (repo, num) = key.split_once('#').expect("key has #");
    let tickets = tickets_with_row(&serde_json::json!({
        "key": "API-14",
        "title": "Detail linked PRs",
        "status": "In Progress",
        "tone": "prog",
        "prs": [
            {
                "kind": "pr",
                "tone": "run",
                "label": "",
                "text": "api #194",
                "href": format!("#my-prs/{repo}/{num}")
            },
            {
                "kind": "pr",
                "tone": "run",
                "label": "",
                "text": "docs #88",
                "href": "https://github.example/acme/docs/pull/88"
            }
        ]
    }));
    let (mut harness, _, _) = window_with("pr-link-detail.json", vec![Ok(tickets)]);
    harness.state_mut().state.my_prs = Some(prs);
    harness.run_steps(2);
    harness.get_by_label("Open Detail for API-14").click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::Button, "Linked PRs")
        .click();
    harness.run_steps(3);
    assert!(harness.query_by_label("api #194 \u{2197}").is_none());
    harness.get_by_label("docs #88 \u{2197}").click();
    harness.step();
    assert_eq!(
        opened_urls(&harness),
        vec!["https://github.example/acme/docs/pull/88".to_string()]
    );
    harness.get_by_label("api #194").click();
    harness.step();
    assert_eq!(opened_urls(&harness), Vec::<String>::new());
    harness.run_steps(3);
    assert!(harness.state().on_screen(Pane::List));
    assert!(harness.state().on_screen(Pane::Detail));
    assert_eq!(
        harness.state().state.selected.as_deref(),
        Some(key.as_str())
    );
}

#[test]
fn expanding_a_waiting_subtask_keeps_its_waits_for_line_visible() {
    let tickets = tickets_with_row(&serde_json::json!({
        "key": "API-10",
        "title": "Story with waiting subtask",
        "status": "In Progress",
        "tone": "prog",
        "subtasks": [
            {
                "key": "API-11",
                "title": "Deferred subtask",
                "status": "To Do",
                "tone": "todo",
                "stage": {
                    "state": "waits",
                    "word": "Waits for a subtask",
                    "text": "Waits for API-12"
                },
                "work": {
                    "key": "API-11",
                    "parts": [
                        {"name": "Read", "state": ""},
                        {"name": "Plan", "state": ""},
                        {"name": "Build", "state": ""},
                        {"name": "Test", "state": ""},
                        {"name": "PR", "state": ""}
                    ]
                }
            }
        ]
    }));
    let (mut harness, _, _) = window_with("waiting-subtask-expanded.json", vec![Ok(tickets)]);
    harness
        .state_mut()
        .state
        .folds
        .keep(&Folds::ticket("API-10"), true);
    harness.run_steps(2);
    assert_eq!(
        height(&harness, "Deferred subtask"),
        theme::TICKET_ROW + theme::SUB_ROW,
        "collapsed waiting subtask shows Waits for API-12"
    );
    harness
        .state_mut()
        .state
        .folds
        .keep(&Folds::ticket("API-11"), true);
    harness.run_steps(2);
    assert_eq!(
        height(&harness, "Deferred subtask"),
        theme::TICKET_ROW + theme::SUB_ROW,
        "expanded waiting subtask must keep Waits for API-12 visible"
    );
}

#[test]
fn question_card_accept_recommended_sends_mark_and_shows_pending_and_refusal() {
    let tickets = tickets_with_row(&serde_json::json!({
        "key": "API-10",
        "title": "Refund after check-in",
        "status": "In Progress",
        "tone": "prog",
        "work": {"key": "API-10", "parts": []},
        "card": {
            "questions": [
                {
                    "key": "API-10",
                    "text": "Keep the fee?",
                    "round": [
                        {
                            "n": 0,
                            "text": "Keep the fee?",
                            "recommended": "Keep the fee.",
                            "said": ""
                        }
                    ]
                }
            ]
        }
    }));
    let (mut harness, _, handles) = window_answering("card-accept-one.json", vec![Ok(tickets)]);
    *handles.answer.lock().unwrap() = None;
    harness
        .get_by_role_and_label(egui::Role::Button, "Refund after check-in")
        .click();
    harness.run_steps(3);
    assert!(harness.query_all_by_label("Chat about API-10").count() >= 2);
    harness.get_by_label("Accept recommended").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Sending\u{2026}").is_some());
    assert_eq!(
        handles.actions.lock().unwrap().as_slice(),
        &[CardAction::Ticket {
            key: "API-10".into(),
            version: Some(prw_types::StateVersion::default()),
            press: TicketPress::Mark {
                marks: vec![serde_json::json!({"n": 0, "accept": true})],
            },
        }]
    );
    handles.answer_first_held(Err("session is gone".into()));
    harness.run_steps(3);
    assert!(harness
        .query_all_by_label("session is gone")
        .next()
        .is_some());
}

#[test]
fn question_card_accept_all_recommended_and_omits_when_missing() {
    let all_rec = tickets_with_row(&serde_json::json!({
        "key": "API-10",
        "title": "Story with two round questions",
        "status": "In Progress",
        "tone": "prog",
        "work": {"key": "API-10", "parts": []},
        "card": {
            "questions": [
                {
                    "key": "API-11",
                    "chat_key": "API-10",
                    "text": "Two choices",
                    "round": [
                        {
                            "n": 0,
                            "text": "First?",
                            "recommended": "Option A",
                            "said": ""
                        },
                        {
                            "n": 1,
                            "text": "Second?",
                            "recommended": "Option B",
                            "said": ""
                        }
                    ]
                }
            ]
        }
    }));
    let (mut harness, _, actions) = window_with("card-accept-all.json", vec![Ok(all_rec)]);
    harness
        .get_by_role_and_label(egui::Role::Button, "Story with two round questions")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Accept all recommended").click();
    harness.run_steps(3);
    assert_eq!(
        actions.lock().unwrap().as_slice(),
        &[CardAction::Ticket {
            key: "API-11".into(),
            version: Some(prw_types::StateVersion::default()),
            press: TicketPress::Mark {
                marks: vec![
                    serde_json::json!({"n": 0, "accept": true}),
                    serde_json::json!({"n": 1, "accept": true}),
                ],
            },
        }]
    );

    let missing_rec = tickets_with_row(&serde_json::json!({
        "key": "API-10",
        "title": "Story missing recommended",
        "status": "In Progress",
        "tone": "prog",
        "work": {"key": "API-10", "parts": []},
        "card": {
            "questions": [
                {
                    "key": "API-10",
                    "text": "Two choices",
                    "round": [
                        {
                            "n": 0,
                            "text": "First?",
                            "recommended": "Option A",
                            "said": ""
                        },
                        {
                            "n": 1,
                            "text": "Second?",
                            "recommended": "",
                            "said": ""
                        }
                    ]
                }
            ]
        }
    }));
    let (mut harness, _, _) = window_with("card-accept-missing.json", vec![Ok(missing_rec)]);
    harness
        .get_by_role_and_label(egui::Role::Button, "Story missing recommended")
        .click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Accept recommended").is_none());
    assert!(harness.query_by_label("Accept all recommended").is_none());
    assert!(harness.query_all_by_label("Chat about API-10").count() >= 2);
}
