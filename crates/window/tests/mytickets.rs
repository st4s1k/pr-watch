use crate::common;

use common::*;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::appmenu::AppMenu;
use prw_window::folds::Folds;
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
            ("Sprint 24", false, false),
            ("In Progress", true, true),
            ("To Do", true, false),
            ("Sprint 25", true, false),
            ("Backlog", true, false),
        ]
    );
    assert_eq!(tickets.groups[0].note, "ends Wed 14 Oct · 5");

    let rows = &tickets.groups[1].rows;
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
        tickets.groups[3].rows[0].later,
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
        ("waiting", "Waiting for you", false)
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

fn without_the_story() -> Tickets {
    let mut answer = world();
    answer.groups[1].rows.remove(0);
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
    assert_eq!(ticket.version_in(&tickets.versions), "1.4");

    let story = &rows[1];
    assert!(story.work.is_none(), "its worked subtask has the bar");
    assert!(story.stop && story.card.is_none());
    assert!(story.has_card(), "its card holds Stop");
    assert_eq!(
        story.version_in(&tickets.versions),
        "0.0",
        "a story keeps no step"
    );
    assert!(
        !story.subtasks[0].opens(),
        "a subtask with no work does not open"
    );
    assert!(
        world().groups[1].rows[1].card.is_none(),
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
    harness.get_by_label(BUILD_STEPS);
    harness.get_by_label("A event with ce_type a-b.v1 adds it");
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
            version: "1.4".into(),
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
            .query_by_label("A event with ce_type a-b.v1 adds it")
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
        theme::STORY_HEAD + theme::ROW * 2.0,
        "first line, owner line, step line"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    assert_eq!(
        high(&harness),
        theme::STORY_HEAD + theme::ROW,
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
        theme::ROW * 2.0 + 2.0 * theme::ROW_PAD,
        "first line, PR line"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, SUBTASK)
        .click();
    harness.run_steps(3);
    assert_eq!(
        height(&harness, SUBTASK),
        theme::ROW + 2.0 * theme::ROW_PAD,
        "the PR rows under it say it"
    );
}

#[test]
fn a_yours_stage_joins_the_you_line() {
    let (harness, _) = tickets_window("yours-stage.json", vec![]);
    assert_eq!(
        height(&harness, STORY),
        theme::STORY_HEAD + theme::ROW,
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
    let long = you_line_height("you-long.json", &"walk the flow ".repeat(30));
    assert!(long > short + theme::ROW, "{long} <= {short}");
}
