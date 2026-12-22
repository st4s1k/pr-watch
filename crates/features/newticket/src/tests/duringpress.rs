use prw_core::ticketboard::MockTicketBoard;
use prw_store::store;
use prw_tickets::Asks;

use crate::draft::Draft;
use crate::world::{made, screen_board, World, NOW, SITE};

const CHANGES_MISSING: &str =
    "PRJ-2300 was made by your earlier press, as \"A task\". Your changes since are not in it.";
const CREATED: &str = "PRJ-2300 created.";

fn creating_while(work: impl Fn() + Send + 'static) -> MockTicketBoard {
    let mut board = screen_board();
    board.expect_create_ticket().times(1).returning(move |_| {
        work();
        Ok(made())
    });
    board
}

fn pressed_while_set(w: &mut World, pairs: &'static [&'static str]) -> String {
    let board = creating_while(w.setting(pairs));
    w.titled(&board);
    message(w, &board)
}

fn message(w: &mut World, board: &MockTicketBoard) -> String {
    let pressed = w.press(board);
    assert_eq!(pressed["key"], "PRJ-2300", "{pressed}");
    assert!(w.draft().is_none(), "the draft is done");
    pressed["message"].as_str().unwrap().to_string()
}

fn status(w: &World) -> String {
    let rows = w.rows("status");
    rows.last().unwrap()["text"].as_str().unwrap().to_string()
}

#[test]
fn a_label_set_while_jira_makes_the_ticket_is_said_to_be_missing_from_it() {
    let mut w = World::new("during-label");
    let heard = w.hearing();

    let said = pressed_while_set(&mut w, &["labels=urgent"]);

    assert_eq!(said, CHANGES_MISSING);
    let shown = w.rows("status").pop().unwrap();
    assert_eq!(
        shown["text"],
        format!("{CHANGES_MISSING} · {SITE}/browse/PRJ-2300")
    );
    assert_eq!(shown["fields"]["said"], CHANGES_MISSING);
    let heard = heard.lock().unwrap();
    let [line] = heard.as_slice() else {
        panic!("one line, not {heard:?}");
    };
    for part in ["not in Jira", "`edit PRJ-2300`", "Update"] {
        assert!(line.contains(part), "{part} in {line}");
    }
}

#[test]
fn a_title_changed_while_jira_makes_the_ticket_names_the_title_that_was_sent() {
    let mut w = World::new("during-title");

    let said = pressed_while_set(&mut w, &["summary=Another title"]);

    assert_eq!(said, CHANGES_MISSING);
}

#[test]
fn a_body_written_while_jira_makes_the_ticket_is_said_to_be_missing_from_it() {
    let mut w = World::new("during-body");
    let board = creating_while(w.changing(|one| {
        Draft::set_body(one, "The new words.\n");
    }));
    w.titled(&board);

    assert_eq!(message(&mut w, &board), CHANGES_MISSING);
}

#[test]
fn a_label_set_while_the_links_are_sent_is_said_to_be_missing_from_the_ticket() {
    let mut w = World::new("during-links");
    let mut board = creating_while(|| ());
    let set = w.setting(&["labels=urgent"]);
    board.expect_link_tickets().returning(move |_, _, _| {
        set();
        Ok(())
    });
    w.titled(&board);
    w.set(&board, &["link=is blocked by PRJ-2122"]).unwrap();

    assert_eq!(message(&mut w, &board), CHANGES_MISSING);
}

#[test]
fn a_field_set_and_emptied_again_while_jira_makes_the_ticket_is_no_change() {
    let mut w = World::new("during-emptied");

    let said = pressed_while_set(&mut w, &["labels=urgent", "labels="]);

    assert_eq!(said, CREATED);
    assert_eq!(
        status(&w),
        format!("PRJ-2300 created · {SITE}/browse/PRJ-2300")
    );
}

#[test]
fn a_link_added_while_jira_makes_the_ticket_is_named_as_not_linked() {
    let mut w = World::new("during-link");

    let said = pressed_while_set(&mut w, &["link=is blocked by PRJ-2122"]);

    assert_eq!(said, CREATED);
    let shown = status(&w);
    assert!(
        shown.contains("not linked: is blocked by PRJ-2122 (added after the press)"),
        "{shown}"
    );
}

#[test]
fn an_ask_named_while_jira_makes_the_ticket_is_closed_by_it() {
    let mut w = World::new("during-answers");
    let (ask, _) = Asks::ask(
        &mut w.conn,
        "PRJ-2121",
        "PRJ-2121",
        "A task",
        "outside this story",
        "PRJ-2121-build",
        NOW,
    )
    .unwrap();
    let id = ask["id"].as_str().unwrap().to_string();
    let board = creating_while(w.changing({
        let id = id.clone();
        move |one| {
            Draft::set_fields(one, &[("answers".to_string(), id.clone())]).unwrap();
        }
    }));
    w.titled(&board);

    assert_eq!(message(&mut w, &board), CREATED);
    let ask = Asks::get(&w.conn, &id).unwrap();
    assert_eq!(ask["created"], "PRJ-2300", "{ask}");
}

#[test]
fn an_ask_of_a_draft_turned_to_a_change_while_jira_makes_the_ticket_is_closed_by_it() {
    let mut w = World::new("during-edit-answers");
    let (ask, _) = Asks::ask(
        &mut w.conn,
        "PRJ-2121",
        "PRJ-2121",
        "A task",
        "outside this story",
        "PRJ-2121-build",
        NOW,
    )
    .unwrap();
    let id = ask["id"].as_str().unwrap().to_string();
    let board = creating_while(w.changing(|one| {
        one["mode"] = "edit".into();
        Draft::drop_unsent(one);
    }));
    w.titled(&board);
    Draft::new(&mut w.conn, &w.chat.id)
        .set(&[("answers".to_string(), id.clone())])
        .unwrap();

    let pressed = w.press(&board);

    assert_eq!(pressed["key"], "PRJ-2300", "{pressed}");
    let ask = Asks::get(&w.conn, &id).unwrap();
    assert_eq!(ask["state"], "created", "{ask}");
    assert_eq!(ask["created"], "PRJ-2300", "{ask}");
}

#[test]
fn a_draft_discarded_while_jira_makes_the_ticket_has_no_changes_to_name() {
    let mut w = World::new("during-discard");
    let (db, chat) = (w.state_dir.db(), w.chat.id.clone());
    let board = creating_while(move || {
        let mut conn = store::open(&db).unwrap();
        assert!(Draft::new(&mut conn, &chat).discard(NOW).unwrap());
    });
    w.titled(&board);

    assert_eq!(message(&mut w, &board), CREATED);
}
