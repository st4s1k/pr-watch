use std::sync::Arc;

use prw_action::action::{CardTalk, TalkWord};
use prw_chat::card_words::CardWords;
use prw_store::claimed::{Claims, READ_VERSION};
use prw_store::store::params;
use prw_store::testhelp::TestDb;
use prw_types::failure::Failure;
use serde_json::{json, Value};

use super::*;
use crate::world::{World, NOW};

const UNREAD: &str = "the card's tickets could not be read: pr-watch.db: ";

fn chat_of(name: &str, args: &Value) -> World {
    let mut w = World::new(name);
    w.chat = Chat::open_record(&mut w.conn, args, NOW).unwrap();
    w.hearing();
    w
}

fn session(w: &World, id: &str, key: &str) {
    w.conn
        .write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, now)
                 VALUES (?1, 'build', ?2, '', 'build', ?1, '', ?3, 'working', '', ?3, '')",
                params![id, key, NOW],
            )
        })
        .unwrap();
}

fn run(w: &mut World, word: TalkWord) -> Result<String, Failure> {
    let id = w.chat.id.clone();
    let talk = CardTalk {
        chat: &id,
        asks: Ok(word),
    };
    CardWords::new(&w.state_dir, &w.sessions, "chat-1", NOW).run(&mut w.conn, talk, ChatCard::of)
}

fn assert_unread(answer: Result<String, Failure>, why: &str) {
    let said = answer.unwrap_err();
    assert!(said.line.starts_with(UNREAD), "{said}");
    assert!(said.line.contains(why), "{said}");
    assert!(said.store, "{said}");
}

fn story(name: &str) -> World {
    let w = chat_of(name, &json!({"key": "PRJ-1"}));
    let kept = json!({"rows": [{"key": "PRJ-2", "parent": {"key": "PRJ-1"}}]});
    Claims(&w.conn).keep_read(Arc::new(kept)).unwrap();
    session(&w, "PRJ-1-build", "PRJ-1");
    session(&w, "PRJ-2-build", "PRJ-2");
    w
}

#[test]
fn a_storys_chat_says_that_its_tickets_could_not_be_read_not_a_shorter_list() {
    let mut w = story("card-tickets-unread");
    let listed = run(&mut w, TalkWord::List).unwrap();
    assert!(listed.contains("PRJ-1-build"), "{listed}");
    assert!(listed.contains("PRJ-2-build"), "{listed}");

    TestDb::hide_serve(&w.conn, READ_VERSION).unwrap();
    assert_unread(run(&mut w, TalkWord::List), "");
}

#[test]
fn a_storys_chat_says_that_the_prs_of_its_tickets_could_not_be_read() {
    let mut w = story("card-prs-unread");
    TestDb::rename_table(&w.state_dir.db(), "pictures", "pictures_gone").unwrap();
    assert_unread(run(&mut w, TalkWord::List), "no such table: pictures");
}

#[test]
fn a_session_named_by_its_id_answers_while_the_cards_tickets_cannot_be_read() {
    let mut w = story("card-by-id");
    TestDb::hide_serve(&w.conn, READ_VERSION).unwrap();
    let read = |who| TalkWord::Read { who, last: None };
    let history = run(&mut w, read("PRJ-2-build")).unwrap();
    assert!(history.contains("PRJ-2-build"), "{history}");
    assert_unread(run(&mut w, read("story")), "");
}

#[test]
fn the_chat_of_a_needed_ask_says_that_the_asks_could_not_be_read() {
    let mut w = chat_of("card-asks-unread", &json!({"needed": "a1"}));
    let none = "No session of this card is known.\n";
    assert_eq!(run(&mut w, TalkWord::List).unwrap(), none);

    TestDb::rename_table(&w.state_dir.db(), "ticket_asks", "asks_gone").unwrap();
    assert_unread(run(&mut w, TalkWord::List), "no such table: ticket_asks");
}

#[test]
fn the_chat_of_a_pr_reads_no_tickets_and_no_asks() {
    let mut w = chat_of("card-pr", &json!({"pr": "orders#42"}));
    for table in ["pictures", "ticket_asks"] {
        TestDb::rename_table(&w.state_dir.db(), table, &format!("{table}_gone")).unwrap();
    }
    let none = "No session of this card is known.\n";
    assert_eq!(run(&mut w, TalkWord::List).unwrap(), none);
}
