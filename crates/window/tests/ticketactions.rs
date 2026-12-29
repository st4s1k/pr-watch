use crate::common;

use common::*;
use eframe::egui;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::prw::{CardAction, TicketPress};
use prw_window::rowactions::{Does, RowAction, RowActions, Weight};
use prw_window::sessions::Watch;
use prw_window::tickets::{TicketRow, Tickets};

fn rows_of(tickets: &Tickets) -> Vec<&TicketRow> {
    tickets
        .groups
        .iter()
        .flat_map(|group| &group.rows)
        .flat_map(|row| std::iter::once(row).chain(&row.subtasks))
        .collect()
}

fn row_in<'a>(tickets: &'a Tickets, key: &str) -> &'a TicketRow {
    rows_of(tickets)
        .into_iter()
        .find(|row| row.key == key)
        .unwrap_or_else(|| panic!("the world has {key}"))
}

fn weights(key: &str) -> Vec<(String, Weight)> {
    let tickets = actions_world();
    RowActions::of(row_in(&tickets, key), prw_types::StateVersion::new(10))
        .into_iter()
        .filter(|action| !matches!(action.does(), Does::Show(_)))
        .map(|action| (action.label.to_string(), action.weight))
        .collect()
}

fn named(words: &[(&str, Weight)]) -> Vec<(String, Weight)> {
    words
        .iter()
        .map(|(label, weight)| (label.to_string(), *weight))
        .collect()
}

fn only(keys: &[&str]) -> Tickets {
    let mut tickets = actions_world();
    tickets.groups[0]
        .rows
        .retain(|row| keys.contains(&row.key.as_str()));
    assert_eq!(tickets.groups[0].rows.len(), keys.len(), "{keys:?}");
    tickets
}

fn window_on(name: &str, tickets: Tickets) -> (Harness<'static, App>, Reads, Handles) {
    window_answering(name, vec![Ok(tickets)])
}

fn ticket(key: &str, version: i64, press: TicketPress) -> CardAction {
    CardAction::Ticket {
        key: key.into(),
        version: Some(prw_types::StateVersion::new(version)),
        press,
    }
}

fn button<'a>(harness: &'a Harness<'static, App>, words: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(egui::Role::Button, words)
}

fn link<'a>(harness: &'a Harness<'static, App>, words: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(egui::Role::Link, words)
}

#[test]
fn no_row_has_two_boxes() {
    let tickets = actions_world();
    let mut boxes = 0;
    for row in rows_of(&tickets) {
        let here = RowActions::of(row, prw_types::StateVersion::new(10))
            .iter()
            .filter(|action| action.weight == Weight::Main)
            .count();
        assert!(here <= 1, "{} has {here} boxes", row.key);
        boxes += here;
    }
    assert_eq!(boxes, 7, "a world where the rule has something to do");
}

#[test]
fn move_takes_the_box_and_start_becomes_a_word_on_one_row() {
    assert_eq!(
        weights("API-206"),
        named(&[
            ("Move", Weight::Main),
            ("Not now", Weight::Word),
            ("Start", Weight::Word),
        ])
    );
}

#[test]
fn the_web_weights_hold() {
    assert_eq!(
        weights("API-201"),
        named(&[
            ("Start", Weight::Main),
            ("Start in my session", Weight::Word)
        ])
    );
    assert_eq!(weights("API-202"), named(&[("Resume", Weight::Main)]));
    assert_eq!(weights("API-203"), named(&[("Claim", Weight::Danger)]));
    assert_eq!(
        weights("API-204"),
        named(&[("Close", Weight::Main), ("Not now", Weight::Word)])
    );
    assert_eq!(
        weights("API-205"),
        named(&[
            ("Write the note", Weight::Main),
            ("Skip the note", Weight::Word)
        ])
    );
    assert_eq!(
        weights("API-209"),
        named(&[("Start in my session", Weight::Word)])
    );
    assert_eq!(
        weights("API-210"),
        named(&[("Open terminal", Weight::Word)]),
        "your session runs: its screen is one word away"
    );
    assert_eq!(weights("API-208"), named(&[("Resume", Weight::Main)]));
    assert_eq!(
        weights("API-207"),
        named(&[("Start", Weight::Main)]),
        "a story's Start is on its row"
    );
}

#[test]
fn each_button_does_what_its_words_say() {
    let tickets = actions_world();
    let does = |key: &str, label: &str| -> Does {
        let actions = RowActions::of(row_in(&tickets, key), prw_types::StateVersion::new(10));
        let found: &RowAction = actions
            .iter()
            .find(|action| action.label == label)
            .unwrap_or_else(|| panic!("{key} has {label}"));
        found.does()
    };
    assert_eq!(does("API-201", "Start"), Does::AskStart);
    assert_eq!(
        does("API-202", "Resume"),
        Does::Send(ticket("API-202", 10, TicketPress::Start { full: None }))
    );
    assert_eq!(
        does("API-205", "Write the note"),
        Does::Open("https://jira.example/browse/API-205".into())
    );
    assert_eq!(
        does("API-210", "Open terminal"),
        Does::Watch(Watch {
            id: "mine-API-210".into(),
            name: "API-210: your session on it".into()
        })
    );
    assert_eq!(
        does("API-205", "Skip the note"),
        Does::Send(ticket(
            "API-205",
            10,
            TicketPress::JiraMove {
                point: "qa".into(),
                yes: true
            }
        ))
    );
}

#[test]
fn story_start_carries_hover_and_demotes_to_word_once_work_began() {
    let tickets = actions_world();
    let start = |label: &str, primary: bool, title: &str| {
        let mut row = row_in(&tickets, "API-207").clone();
        let button = row.button.as_mut().expect("API-207 has a button");
        button.label = label.into();
        button.primary = Some(primary);
        button.title = title.into();
        let actions = RowActions::of(&row, prw_types::StateVersion::new(10));
        let found = actions
            .iter()
            .find(|action| action.label == label)
            .unwrap_or_else(|| panic!("{label} is on the row"));
        (found.weight, found.hover.to_string(), found.does())
    };
    assert_eq!(
        start("Start", true, "Starts API-208"),
        (Weight::Main, "Starts API-208".into(), Does::AskStart)
    );
    assert_eq!(
        start("Start API-209", false, "Starts API-209"),
        (Weight::Word, "Starts API-209".into(), Does::AskStart)
    );
    assert_eq!(
        start("Start", false, "Starts API-208 alone"),
        (Weight::Word, "Starts API-208 alone".into(), Does::AskStart)
    );
}

#[test]
fn demoted_start_promotes_when_worded_unless_another_main_action_exists() {
    let tickets = actions_world();
    let mut sub = row_in(&tickets, "API-207").clone();
    let button = sub.button.as_mut().expect("button");
    button.label = "Start".into();
    button.primary = Some(false);
    button.title = "Starts API-208 alone".into();
    let sub_actions = RowActions::of(&sub, prw_types::StateVersion::new(10));
    let sub_start = sub_actions.iter().find(|a| a.label == "Start").unwrap();
    assert_eq!(sub_start.weight, Weight::Word);
    assert_eq!(sub_start.worded().weight, Weight::Main);

    let mut story = row_in(&tickets, "API-207").clone();
    let button = story.button.as_mut().expect("button");
    button.label = "Start API-209".into();
    button.primary = Some(false);
    button.title = "Starts API-209".into();
    let story_actions = RowActions::of(&story, prw_types::StateVersion::new(10));
    let story_start = story_actions
        .iter()
        .find(|a| a.label == "Start API-209")
        .unwrap();
    assert_eq!(story_start.weight, Weight::Word);
    assert_eq!(story_start.worded().weight, Weight::Main);

    let mut with_move = row_in(&tickets, "API-206").clone();
    with_move.button.as_mut().unwrap().primary = Some(false);
    let move_actions = RowActions::of(&with_move, prw_types::StateVersion::new(10));
    let main_count = move_actions
        .iter()
        .map(RowAction::worded)
        .filter(|a| a.weight == Weight::Main)
        .count();
    assert_eq!(main_count, 1, "Move stays the single green box");
    let moved_start = move_actions.iter().find(|a| a.label == "Start").unwrap();
    assert_eq!(moved_start.worded().weight, Weight::Word);
}

#[test]
fn stuck_row_opens_in_jira_instead_of_moving() {
    let mut row = row_in(&actions_world(), "API-206").clone();
    let jira = row.jira.as_mut().expect("API-206 has a jira line");
    jira.stuck = true;
    jira.href = Some("https://jira.example/browse/API-206".into());
    let actions = RowActions::of(&row, prw_types::StateVersion::new(10));
    let open = actions
        .iter()
        .find(|action| action.label == "Open in Jira")
        .expect("stuck row has Open in Jira");
    assert_eq!(open.weight, Weight::Main);
    assert_eq!(
        open.does(),
        Does::Open("https://jira.example/browse/API-206".into())
    );
    assert!(
        actions.iter().all(|action| action.label != "Move"),
        "stuck row has no Move button"
    );
    let not_now = actions
        .iter()
        .find(|action| action.label == "Not now")
        .expect("stuck row keeps Not now");
    assert_eq!(not_now.weight, Weight::Word);
}

#[test]
fn a_failed_move_has_a_line_of_its_own_under_the_row() {
    let high = |tickets: Tickets, name: &str| {
        let (harness, _, _) = window_on(name, tickets);
        harness
            .get_by_label("Close the old baskets")
            .rect()
            .height()
    };
    let failed = only(&["API-211"]);
    let mut quiet = only(&["API-211"]);
    quiet.groups[0].rows[0].jira = None;
    assert_eq!(high(quiet, "action-quiet.json"), theme::TICKET_ROW);
    assert_eq!(
        high(failed, "action-failed.json"),
        theme::TICKET_ROW + theme::SUB_ROW,
        "the first line, and the words of the failure under it"
    );
}

#[test]
fn what_a_move_waits_for_links_to_its_page() {
    let mut tickets = only(&["API-211"]);
    let line = tickets.groups[0].rows[0].jira.as_mut().unwrap();
    line.failed = false;
    line.waits = true;
    line.text = "Waits for main to be green".into();
    line.href = Some("https://ci.example/run/9".into());
    let (harness, _, _) = window_on("action-waits.json", tickets);
    link(&harness, "Waits for main to be green");
}

#[test]
fn an_opened_row_shows_its_buttons_at_its_foot_only() {
    let (mut harness, _, _) = window_on("action-foot.json", only(&["API-202"]));
    let row = harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .rect();
    let closed = harness.query_all_by_label("Resume").count();
    assert_eq!(closed, 1, "closed: on the row");
    assert!(
        button(&harness, "Resume").rect().max.y <= row.max.y,
        "on the row's first line"
    );

    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 1 item")
        .click();
    harness.run_steps(3);
    let row = harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .rect();
    assert_eq!(
        harness.query_all_by_label("Resume").count(),
        1,
        "open: once, not on the row too"
    );
    assert!(
        button(&harness, "Resume").rect().min.y >= row.max.y,
        "under the plan, at the card's foot"
    );

    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    assert_eq!(
        harness.query_all_by_label("Resume").count(),
        1,
        "closed again"
    );
}

fn dialog_start<'a>(harness: &'a Harness<'static, App>) -> egui_kittest::Node<'a> {
    harness
        .get_all_by_role_and_label(egui::Role::Button, "Start")
        .max_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("the dialog has Start")
}

fn picked<'a>(harness: &'a Harness<'static, App>, words: &'a str) -> bool {
    harness
        .get_by_role_and_label(egui::Role::RadioButton, words)
        .accesskit_node()
        .toggled()
        == Some(egui::accesskit::Toggled::True)
}

#[test]
fn start_asks_how_far_then_sends_start_once() {
    let (mut harness, _, handles) = window_on("action-start.json", only(&["API-201"]));
    button(&harness, "Start").click();
    harness.run_steps(3);
    harness.get_by_label("Start API-201");
    assert!(
        picked(&harness, "Build it, then I decide"),
        "startFull is off"
    );
    assert!(handles.actions.lock().unwrap().is_empty(), "nothing yet");

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Start API-201").is_none());
    assert!(
        handles.actions.lock().unwrap().is_empty(),
        "Cancel sends nothing"
    );

    button(&harness, "Start").click();
    harness.run_steps(3);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("Start API-201").is_none());
    assert!(
        handles.actions.lock().unwrap().is_empty(),
        "Escape sends nothing"
    );

    button(&harness, "Start").click();
    harness.run_steps(3);
    harness.get_by_label("Fully automatic").click();
    harness.run_steps(2);
    assert!(picked(&harness, "Fully automatic"));
    dialog_start(&harness).click();
    harness.run_steps(4);
    assert_eq!(
        *handles.actions.lock().unwrap(),
        [ticket(
            "API-201",
            10,
            TicketPress::Start { full: Some(true) }
        )],
        "once, with the ticket's version and the choice"
    );
    assert!(harness.query_by_label("Start API-201").is_none(), "closed");
}

#[test]
fn start_opens_on_the_fully_automatic_choice_when_prw_says_so() {
    let mut tickets = only(&["API-201"]);
    tickets.start_full = true;
    let (mut harness, _, handles) = window_on("action-start-full.json", tickets);
    button(&harness, "Start").click();
    harness.run_steps(3);
    assert!(picked(&harness, "Fully automatic"));
    dialog_start(&harness).click();
    harness.run_steps(4);
    assert_eq!(
        *handles.actions.lock().unwrap(),
        [ticket(
            "API-201",
            10,
            TicketPress::Start { full: Some(true) }
        )]
    );
}

#[test]
fn resume_move_and_not_now_send_their_press_once() {
    let move_to = |yes| TicketPress::JiraMove {
        point: "review".into(),
        yes,
    };
    let cases = [
        (
            "API-202",
            "Resume",
            22,
            TicketPress::Start { full: None },
            "Resuming\u{2026}",
        ),
        ("API-204", "Close", 12, move_to(true), "Moving\u{2026}"),
        ("API-204", "Not now", 12, move_to(false), "Sending\u{2026}"),
        (
            "API-205",
            "Skip the note",
            13,
            TicketPress::JiraMove {
                point: "qa".into(),
                yes: true,
            },
            "Moving\u{2026}",
        ),
        (
            "API-209",
            "Start in my session",
            15,
            TicketPress::Mine,
            "Starting\u{2026}",
        ),
    ];
    for (key, words, version, press, said) in cases {
        let name = format!("action-{key}-{}.json", words.replace(' ', "-"));
        let (mut harness, reads, handles) = window_on(&name, only(&[key]));
        let before = reads_of(&reads).len();
        *handles.answer.lock().unwrap() = None;
        if matches!(words, "Resume" | "Move" | "Close") {
            button(&harness, words).click();
        } else {
            link(&harness, words).click();
        }
        harness.run_steps(3);
        harness.get_by_label(said);
        assert!(
            harness.query_by_label(words).is_none(),
            "{words}: gone while its press flies"
        );
        assert_eq!(handles.actions.lock().unwrap().len(), 1, "{words}: sent");
        handles.answer_first_held(Ok("done".into()));
        harness.run_steps(4);
        assert_eq!(
            *handles.actions.lock().unwrap(),
            [ticket(key, version, press)],
            "{words}: once"
        );
        assert!(
            !harness.state().state.folds.open(&Folds::ticket(key), false),
            "{words}: the press is not a click on the row"
        );
        assert!(
            reads_of(&reads).len() > before
                && reads_of(&reads).last() == Some(&prw_window::tickets::TicketsRead::Kept),
            "{words}: the kept list is read after"
        );
    }
}

#[test]
fn start_says_starting_on_its_row_until_the_answer() {
    let (mut harness, _, handles) = window_on("action-starting.json", only(&["API-201"]));
    *handles.answer.lock().unwrap() = None;
    button(&harness, "Start").click();
    harness.run_steps(3);
    dialog_start(&harness).click();
    harness.run_steps(3);
    harness.get_by_label("Starting\u{2026}");
    assert!(harness
        .query_by_role_and_label(egui::Role::Button, "Start")
        .is_none());
    assert_eq!(handles.actions.lock().unwrap().len(), 1);
}

#[test]
fn claim_asks_first_then_sends_unclaim_once() {
    let (mut harness, reads, handles) = window_on("action-claim-ask.json", only(&["API-203"]));
    let before = reads_of(&reads).len();
    *handles.answer.lock().unwrap() = None;
    link(&harness, "Claim").click();
    harness.run_steps(4);
    harness.get_by_label("Claim API-203 for PR Watch?");
    assert!(handles.actions.lock().unwrap().is_empty(), "nothing yet");

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness
        .query_by_label("Claim API-203 for PR Watch?")
        .is_none());
    assert!(
        handles.actions.lock().unwrap().is_empty(),
        "Cancel sends nothing"
    );

    link(&harness, "Claim").click();
    harness.run_steps(4);
    button(&harness, "Claim").click();
    harness.run_steps(3);
    harness.get_by_label("Claiming\u{2026}");
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Link, "Claim")
            .is_none(),
        "Claim: gone while its press flies"
    );
    assert_eq!(handles.actions.lock().unwrap().len(), 1);
    handles.answer_first_held(Ok("done".into()));
    harness.run_steps(4);
    assert_eq!(
        *handles.actions.lock().unwrap(),
        [ticket("API-203", 11, TicketPress::Unclaim)],
        "once"
    );
    assert!(
        !harness
            .state()
            .state
            .folds
            .open(&Folds::ticket("API-203"), false),
        "the press is not a click on the row"
    );
    assert!(
        reads_of(&reads).len() > before
            && reads_of(&reads).last() == Some(&prw_window::tickets::TicketsRead::Kept),
        "the kept list is read after"
    );
}

#[test]
fn a_refused_row_press_puts_its_link_back_with_its_reason() {
    let (mut harness, _, handles) = window_on("action-refused.json", only(&["API-203"]));
    *handles.answer.lock().unwrap() = None;
    link(&harness, "Claim").click();
    harness.run_steps(4);
    button(&harness, "Claim").click();
    harness.run_steps(3);
    handles.answer_first_held(Err("This ticket changed: reload".into()));
    harness.run_steps(6);
    link(&harness, "Claim");
    assert_eq!(
        harness
            .query_all_by_label("This ticket changed: reload")
            .count(),
        2,
        "beside the link, and in the status bar"
    );
}

#[test]
fn the_note_is_written_in_jira_and_sends_nothing() {
    let (mut harness, _, handles) = window_on("action-note.json", only(&["API-205"]));
    button(&harness, "Write the note").click();
    let mut opened = false;
    for _ in 0..4 {
        harness.step();
        opened |= harness
            .output()
            .platform_output
            .commands
            .iter()
            .any(|command| {
                matches!(command, egui::OutputCommand::OpenUrl(open)
                if open.url == "https://jira.example/browse/API-205" && open.new_tab)
            });
    }
    assert!(handles.actions.lock().unwrap().is_empty());
    assert!(opened, "its page in Jira opens in a new tab");
}

fn world_after_auto(full: bool) -> Tickets {
    let mut tickets = only(&["API-202"]);
    tickets.groups[0].rows[0].card.as_mut().unwrap().prs.full = full;
    tickets
}

fn full_of(harness: &Harness<'static, App>) -> bool {
    let switch = harness.get_by_label("Fully automatic");
    switch.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn the_fully_automatic_switch_sends_auto_and_shows_at_once() {
    let answers = vec![Ok(world_after_auto(false))];
    let (mut harness, _, handles) = window_answering("action-auto.json", answers);
    *handles.answer.lock().unwrap() = None;
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 1 item")
        .click();
    harness.run_steps(3);
    assert!(!full_of(&harness));
    harness.get_by_label("Fully automatic").click();
    harness.run_steps(3);
    assert_eq!(
        *handles.actions.lock().unwrap(),
        [ticket("API-202", 22, TicketPress::Auto { on: true })],
        "once"
    );
    assert!(full_of(&harness), "on before `prw` has answered");

    handles.answer_first_held(Err("This ticket changed: reload".into()));
    harness.run_steps(4);
    assert!(!full_of(&harness), "refused: the switch is back off");
    assert_eq!(
        harness.state().said.words(),
        Some("This ticket changed: reload"),
        "a refusal stays in the status bar"
    );
}

#[test]
fn the_fully_automatic_switch_keeps_what_prw_kept() {
    let answers = vec![
        Ok(world_after_auto(false)),
        Ok(world_after_auto(false)),
        Ok(world_after_auto(true)),
    ];
    let (mut harness, _, handles) = window_answering("action-auto-kept.json", answers);
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 1 item")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Fully automatic").click();
    harness.run_steps(6);
    assert_eq!(handles.actions.lock().unwrap().len(), 1);
    assert!(full_of(&harness), "the kept list says on");
}

#[test]
fn the_fully_automatic_switch_keeps_its_new_state_when_follow_up_read_fails() {
    let answers = vec![
        Ok(world_after_auto(false)),
        Ok(world_after_auto(false)),
        Err("offline".into()),
    ];
    let (mut harness, _, _) = window_answering("action-auto-read-fail.json", answers);
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 1 item")
        .click();
    harness.run_steps(3);
    assert!(!full_of(&harness));
    harness.get_by_label("Fully automatic").click();
    harness.run_steps(6);
    assert!(full_of(&harness));
    assert!(!harness
        .get_by_label("Fully automatic")
        .accesskit_node()
        .is_busy());
}

fn screens(handles: &Handles) -> Vec<String> {
    handles.screens.lock().unwrap().clone()
}

#[test]
fn open_terminal_shows_its_session_once() {
    let (mut harness, _, handles) =
        window_answering("open-terminal.json", vec![Ok(started_world())]);
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 2 items")
        .click();
    harness.run_steps(3);
    assert!(
        screens(&handles).is_empty(),
        "nothing is read before the press"
    );
    assert!(
        harness.query_by_label("Refresh Sessions").is_none(),
        "the Sessions pane is behind the others"
    );

    harness
        .get_by_role_and_label(egui::Role::Link, "Open terminal")
        .click();
    harness.run_steps(12);
    assert_eq!(
        screens(&handles),
        ["build-API-191"],
        "its screen is read once, by the session's id"
    );
    let shown = harness.state().state.sessions.screen.as_ref();
    assert_eq!(
        shown.map(|view| view.name.as_str()),
        Some("API-191: PR Watch's session on it")
    );
    harness.get_by_label("Refresh Sessions");
    assert!(
        handles.actions.lock().unwrap().is_empty(),
        "Open terminal presses nothing of prw's"
    );
}

#[test]
fn a_ticket_with_no_session_has_no_open_terminal_on_its_card() {
    let mut tickets = started_world();
    tickets.groups[0].rows[0].card.as_mut().unwrap().term = None;
    let (mut harness, _, _) = window_on("open-terminal-none.json", tickets);
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 2 items")
        .click();
    harness.run_steps(3);
    harness.get_by_role_and_label(egui::Role::Link, "Stop");
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Open terminal")
        .is_none());
}

#[test]
fn the_rows_open_terminal_shows_your_session() {
    let (mut harness, _, handles) = window_on("open-terminal-row.json", only(&["API-210"]));
    link(&harness, "Open terminal").click();
    harness.run_steps(12);
    assert_eq!(
        screens(&handles),
        ["mine-API-210"],
        "your session's screen, once"
    );
    harness.get_by_label("Refresh Sessions");
}

#[test]
fn expanded_parked_ticket_shows_reason_and_resume_beside_stop() {
    let mut tickets = only(&["API-202"]);
    let row = &mut tickets.groups[0].rows[0];
    row.stop = true;
    row.stop_ask = Some(prw_window::tickets::StopAsk {
        title: "Stop API-202?".into(),
        sub: "Ends the session.".into(),
    });
    let stage = row.stage.get_or_insert_with(Default::default);
    stage.parked = true;
    stage.text = "Planning \u{b7} parked: watch closed stuck session".into();
    if row.work.is_none() {
        row.work = Some(prw_window::tickets::Work {
            key: "API-202".into(),
            parts: vec![prw_window::tickets::WorkPart {
                name: "Plan".into(),
                state: "you".into(),
            }],
        });
    }
    let (mut harness, _, _) = window_on("action-parked-open.json", tickets);
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel the order state")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan \u{b7} 1 item")
        .click();
    harness.run_steps(3);
    let mut texts = Vec::new();
    for clipped in &harness.output().shapes {
        push_texts(&clipped.shape, &mut texts);
    }
    assert!(
        texts
            .iter()
            .any(|t| t.galley.text() == "Planning \u{b7} parked: watch closed stuck session"),
        "expanded parked card keeps stage + reason visible"
    );
    button(&harness, "Resume");
    link(&harness, "Stop");
}
