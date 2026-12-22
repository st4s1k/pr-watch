use mockall::predicate::{always, eq};
use prw_action::action::DraftWord;
use prw_core::jira::ticket::Ticket;
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store;
use prw_tickets::MadeInChat;
use prw_types::clock::LOCK_STUCK;
use prw_types::TicketKey;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

use crate::draft::Draft;
use crate::world::{
    answering, lost, made, parent, screen_board, yours_already, yours_made_at, World, GONE_PID,
    MINUTE, NOW, SITE,
};

const CHANGED: &str =
    "PRJ-2290 was made by your earlier press, as \"A task\". Your changes since are not in it.";

fn listing(answers: Vec<Result<TicketKey, Fail>>, listed: Vec<Ticket>) -> MockTicketBoard {
    let mut board = answering(answers);
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(Some(parent())), always())
        .returning(move |_, _, _| Ok(listed.clone()));
    board
}

fn a_task_is_there(answers: Vec<Result<TicketKey, Fail>>) -> MockTicketBoard {
    listing(answers, vec![yours_already("PRJ-2290", "A task")])
}

fn mark(w: &mut World, mark: &Value) {
    Draft::new(&mut w.conn, &w.chat.id)
        .update(|one| one["unanswered"] = mark.clone())
        .unwrap();
}

fn status(w: &World) -> String {
    let rows = w.rows("status");
    rows.last().unwrap()["text"].as_str().unwrap().to_string()
}

#[test]
fn a_title_changed_after_a_lost_answer_still_finds_the_ticket_jira_made() {
    let mut w = World::new("lost-title");
    let board = a_task_is_there(vec![Err(lost()), Ok(made())]);
    w.titled(&board);

    w.press(&board);
    w.set(&board, &["summary=Another title"]).unwrap();
    let again = w.press(&board);

    assert_eq!(again["key"], "PRJ-2290", "never a second ticket: {again}");
    assert!(w.draft().is_none(), "the draft is done");
    let made_in_chat = MadeInChat::read(&w.conn).unwrap();
    assert!(made_in_chat.has("PRJ-2290", ""), "its Start is yours");
}

#[test]
fn the_changes_since_the_lost_press_are_said_to_be_missing_from_the_ticket() {
    let mut w = World::new("lost-title-words");
    let heard = w.hearing();
    let board = a_task_is_there(vec![Err(lost())]);
    w.titled(&board);

    w.press(&board);
    w.set(&board, &["summary=Another title"]).unwrap();
    let again = w.press(&board);

    assert_eq!(again["message"], CHANGED);
    let shown = status(&w);
    assert!(shown.contains(CHANGED), "{shown}");
    assert!(
        shown.contains(&format!("{SITE}/browse/PRJ-2290")),
        "{shown}"
    );
    let heard = heard.lock().unwrap();
    let [line] = heard.as_slice() else {
        panic!("one line, not {heard:?}");
    };
    for part in [
        "PRJ-2290 is created in Jira",
        &format!("{SITE}/browse/PRJ-2290"),
        "\"A task\"",
        "not in Jira",
        "`edit PRJ-2290`",
        "Update",
    ] {
        assert!(line.contains(part), "{part} in {line}");
    }
}

#[test]
fn a_ticket_found_for_an_unchanged_draft_keeps_the_words_of_a_create() {
    let mut w = World::new("lost-same-words");
    let heard = w.hearing();
    let board = a_task_is_there(vec![Err(lost())]);
    w.titled(&board);

    w.press(&board);
    let again = w.press(&board);

    let link = format!("{SITE}/browse/PRJ-2290");
    assert_eq!(again["message"], "PRJ-2290 created.");
    assert_eq!(status(&w), format!("PRJ-2290 created · {link}"));
    assert_eq!(
        *heard.lock().unwrap(),
        [format!("PR Watch: PRJ-2290 is created in Jira, {link}. Go on: push and open the PR if that is next. Do not ask for Create again.")]
    );
}

#[test]
fn a_body_changed_after_a_lost_answer_is_said_to_be_missing() {
    let mut w = World::new("lost-body");
    let board = a_task_is_there(vec![Err(lost())]);
    w.titled(&board);

    w.press(&board);
    w.say(&board, DraftWord::Body(Ok("The new words.\n")))
        .unwrap();
    let again = w.press(&board);

    assert_eq!(again["message"], CHANGED);
}

#[test]
fn a_field_set_and_emptied_again_after_a_lost_answer_is_no_change() {
    let mut w = World::new("lost-emptied");
    let board = a_task_is_there(vec![Err(lost())]);
    w.titled(&board);

    w.press(&board);
    w.set(&board, &["customfield_10300=1 (Orders)"]).unwrap();
    w.set(&board, &["customfield_10300="]).unwrap();
    let again = w.press(&board);

    assert_eq!(again["message"], "PRJ-2290 created.");
}

#[test]
fn a_link_added_after_a_lost_answer_is_sent_and_is_no_change() {
    let mut w = World::new("lost-link");
    let mut board = a_task_is_there(vec![Err(lost())]);
    board
        .expect_link_tickets()
        .with(
            eq("Blocks"),
            eq("PRJ-2122".parse::<TicketKey>().unwrap()),
            eq("PRJ-2290".parse::<TicketKey>().unwrap()),
        )
        .times(1)
        .returning(|_, _, _| Ok(()));
    w.titled(&board);

    w.press(&board);
    w.set(&board, &["link=is blocked by PRJ-2122"]).unwrap();
    let again = w.press(&board);

    assert_eq!(again["message"], "PRJ-2290 created.");
}

#[test]
fn a_draft_moved_to_a_project_that_needs_more_still_finds_the_lost_ticket() {
    let mut w = World::new("lost-project");
    let board = a_task_is_there(vec![Err(lost())]);
    w.titled(&board);

    w.press(&board);
    w.set(&board, &["project=OPS"]).unwrap();
    let again = w.press(&board);

    assert_eq!(again["message"], CHANGED);
}

fn pressed_after_two_lost_titles(name: &str, listed: Vec<Ticket>) -> Value {
    let mut w = World::new(name);
    let board = listing(vec![Err(lost()), Err(lost()), Ok(made())], Vec::new());
    w.titled(&board);
    w.press(&board);
    w.now += MINUTE;
    w.set(&board, &["summary=Another title"]).unwrap();
    w.press(&board);
    w.now += MINUTE;

    w.press(&listing(vec![Ok(made())], listed))
}

#[test]
fn after_two_lost_titles_the_ticket_of_the_first_is_found() {
    let again =
        pressed_after_two_lost_titles("lost-two", vec![yours_already("PRJ-2290", "A task")]);

    assert_eq!(again["message"], CHANGED);
}

#[test]
fn after_two_lost_titles_the_ticket_of_the_second_is_found() {
    let second = yours_made_at("PRJ-2291", "Another title", NOW + MINUTE);
    let again = pressed_after_two_lost_titles("lost-two-second", vec![second]);

    assert_eq!(again["message"], "PRJ-2291 created.");
}

#[test]
fn after_two_lost_titles_that_jira_never_made_one_ticket_is_posted() {
    let again = pressed_after_two_lost_titles("lost-two-none", Vec::new());

    assert_eq!(again["key"], "PRJ-2300", "{again}");
}

#[test]
fn a_look_that_fails_keeps_the_draft_and_every_lost_press() {
    let mut w = World::new("lost-two-look-fails");
    let board = listing(vec![Err(lost()), Err(lost())], Vec::new());
    w.titled(&board);
    w.press(&board);
    w.set(&board, &["summary=Another title"]).unwrap();
    w.press(&board);
    let mut broken = answering(Vec::new());
    broken
        .expect_recent_created()
        .returning(|_, _, _| Err(lost()));

    let failed = w.press(&broken);
    let again = w.press(&a_task_is_there(Vec::new()));

    assert_eq!(failed["ok"], false, "{failed}");
    assert_eq!(again["message"], CHANGED);
}

#[test]
fn a_ticket_found_is_yours_by_the_assignee_that_was_sent() {
    let mut w = World::new("lost-assignee");
    let ask = prw_tickets::Asks::ask(
        &mut w.conn,
        "PRJ-2121",
        "PRJ-2121",
        "A task",
        "outside this story",
        "PRJ-2121-build",
        NOW,
    )
    .unwrap()
    .0["id"]
        .as_str()
        .unwrap()
        .to_string();
    let board = a_task_is_there(vec![Err(lost())]);
    w.titled(&board);
    w.set(&board, &[&format!("answers={ask}")]).unwrap();

    w.press(&board);
    w.set(&board, &["assignee=Dora Kay"]).unwrap();
    w.press(&board);

    let ask = prw_tickets::Asks::get(&w.conn, &ask).unwrap();
    assert_eq!(ask["yours"], true, "{ask}");
}

fn pressed_under_an_older_mark(name: &str, old: &Value, minutes: u64) {
    let mut w = World::new(name);
    let mut board = answering(Vec::new());
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(Some(parent())), eq(minutes))
        .times(1)
        .returning(|_, _, _| Ok(vec![yours_already("PRJ-2290", "A task")]));
    w.titled(&board);
    mark(&mut w, old);
    w.now += 2 * MINUTE;

    let pressed = w.press(&board);

    assert_eq!(pressed["message"], "PRJ-2290 created.");
}

#[test]
fn a_mark_with_only_a_time_looks_for_the_draft_of_now() {
    pressed_under_an_older_mark("lost-old-number", &json!(NOW), 12);
}

#[test]
fn a_mark_with_no_time_looks_ten_minutes_back_for_the_draft_of_now() {
    pressed_under_an_older_mark("lost-old-true", &json!(true), 10);
}

#[test]
fn a_mark_that_cannot_be_read_stops_the_press_and_says_so() {
    let mut w = World::new("lost-unreadable");
    let board = answering(Vec::new());
    w.titled(&board);
    mark(&mut w, &json!([{"at": "noon"}]));

    let pressed = w.press(&board);

    assert_eq!(pressed["ok"], false, "{pressed}");
    let said = pressed["message"].as_str().unwrap();
    assert!(
        said.starts_with("the draft's lost press cannot be read: "),
        "{said}"
    );
    assert!(w.draft().is_some(), "the draft is kept");
}

type Left = Arc<Mutex<Option<Value>>>;

fn leaving(w: &World) -> (Left, impl Fn() + Send + 'static) {
    let (db, chat) = (w.state_dir.db(), w.chat.id.clone());
    let left = Left::default();
    let kept = Arc::clone(&left);
    let keep = move || {
        let conn = store::open(&db).unwrap();
        *kept.lock().unwrap() = Draft::find(&conn, &chat).unwrap();
    };
    (left, keep)
}

fn quit_there(w: &mut World, left: &Left) {
    let left = left.lock().unwrap().take().unwrap();
    Draft::new(&mut w.conn, &w.chat.id)
        .update(|one| *one = left)
        .unwrap();
    w.now += LOCK_STUCK;
}

#[test]
fn a_title_changed_after_a_quit_still_finds_the_ticket_jira_made() {
    let mut w = World::new("quit-title");
    let board = a_task_is_there(vec![Ok(made())]);
    w.titled(&board);
    let (left, keep) = leaving(&w);
    let mut quitting = screen_board();
    quitting.expect_create_ticket().returning(move |_| {
        keep();
        Err(lost())
    });
    w.press(&quitting);
    quit_there(&mut w, &left);

    w.set(&board, &["summary=Another title"]).unwrap();
    let again = w.press(&board);

    assert_eq!(again["message"], CHANGED);
}

#[test]
fn a_press_cut_off_before_presses_kept_their_content_looks_for_the_draft_of_now() {
    let mut w = World::new("quit-old");
    let board = a_task_is_there(vec![Ok(made())]);
    w.titled(&board);
    w.pressing(GONE_PID, NOW);

    let again = w.press(&board);

    assert_eq!(again["message"], "PRJ-2290 created.");
}

#[test]
fn a_found_ticket_whose_press_was_cut_off_still_says_the_changes_are_missing() {
    let mut w = World::new("found-then-quit");
    let (left, keep) = leaving(&w);
    let mut board = a_task_is_there(vec![Err(lost())]);
    board.expect_link_tickets().returning(move |_, _, _| {
        keep();
        Ok(())
    });
    w.titled(&board);
    w.press(&board);
    w.set(
        &board,
        &["summary=Another title", "link=is blocked by PRJ-2122"],
    )
    .unwrap();
    w.press(&board);
    quit_there(&mut w, &left);

    let again = w.press(&board);

    assert_eq!(again["message"], CHANGED);
}

fn pressed_again_after_a_quit_while_links_were_sent(name: &str, change: &[&str]) -> Value {
    let mut w = World::new(name);
    let (left, keep) = leaving(&w);
    let mut board = answering(vec![Ok(made())]);
    board.expect_link_tickets().returning(move |_, _, _| {
        keep();
        Ok(())
    });
    w.titled(&board);
    w.set(&board, &["link=is blocked by PRJ-2122"]).unwrap();
    w.press(&board);
    quit_there(&mut w, &left);
    if !change.is_empty() {
        w.set(&board, change).unwrap();
    }

    w.press(&board)
}

#[test]
fn a_title_changed_after_a_quit_with_the_ticket_made_is_said_to_be_missing() {
    let again = pressed_again_after_a_quit_while_links_were_sent(
        "made-then-quit-title",
        &["summary=Another title"],
    );

    assert_eq!(
        again["message"],
        "PRJ-2300 was made by your earlier press, as \"A task\". Your changes since are not in it."
    );
}

#[test]
fn links_and_answers_changed_after_a_quit_with_the_ticket_made_are_no_change() {
    for (name, change) in [
        ("made-then-quit-same", &[][..]),
        ("made-then-quit-links", &["unlink=PRJ-2122"][..]),
        ("made-then-quit-like", &["looks-like=PRJ-7"][..]),
    ] {
        let again = pressed_again_after_a_quit_while_links_were_sent(name, change);

        assert_eq!(again["message"], "PRJ-2300 created.", "{name}");
    }
}

#[test]
fn a_title_changed_while_jira_was_asked_still_finds_the_ticket_jira_made() {
    let mut w = World::new("lost-title-meanwhile");
    let (db, chat) = (w.state_dir.db(), w.chat.id.clone());
    let mut slow = screen_board();
    slow.expect_create_ticket().returning(move |_| {
        let mut conn = store::open(&db).unwrap();
        Draft::new(&mut conn, &chat)
            .update(|one| one["fields"]["summary"] = json!("Another title"))
            .unwrap();
        Err(lost())
    });
    w.titled(&slow);

    w.press(&slow);
    let again = w.press(&a_task_is_there(vec![Ok(made())]));

    assert_eq!(again["message"], CHANGED);
}

#[test]
fn a_note_of_a_made_ticket_that_cannot_be_read_never_posts_a_second_one() {
    let mut w = World::new("made-unreadable");
    let board = answering(Vec::new());
    w.titled(&board);
    Draft::new(&mut w.conn, &w.chat.id)
        .update(|one| one["created"] = json!({"key": "no key"}))
        .unwrap();

    let first = w.press(&board);
    let again = w.press(&board);

    for pressed in [first, again] {
        let said = pressed["message"].as_str().unwrap();
        assert!(
            said.starts_with("the draft's note of its made ticket cannot be read: "),
            "{said}"
        );
    }
}
