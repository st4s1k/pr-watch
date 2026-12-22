use prw_action::action::DraftWord;
use prw_core::session::Kind;
use prw_sessions::record::{Claim, Record};
use prw_sessions::Session;
use prw_store::chat::Chat;
use prw_store::testhelp::TestDb;
use serde_json::json;

use crate::api::NewTicketApi;
use crate::draft::Draft;
use crate::world::{creating, made, screen_board, World, BODY, NOW, SITE};

fn session_of(w: &mut World) -> prw_types::SessionId {
    let wanted = Record {
        kind: Kind::Chat,
        key: prw_sessions::SessionKey::parse(&w.chat.id),
        ..Record::new("chat-session".parse().unwrap())
    };
    let (Claim::Placed(id) | Claim::Resumed(id) | Claim::Has(id)) =
        Record::claim_chat(&mut w.conn, &wanted, None).unwrap();
    Chat::set(&mut w.conn, &w.chat.id, Some(id.as_str()), "started", "").unwrap();
    w.chat = Chat::get(&w.conn, &w.chat.id).unwrap();
    id
}

#[test]
fn the_draft_read_names_its_fields_and_its_newest_change() {
    let mut w = World::new("api-read");
    let board = screen_board();
    w.set(
        &board,
        &[
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            "summary=Add the retry flag",
            "like=PRJ-2121",
        ],
    )
    .unwrap();
    w.say(&board, DraftWord::Body(Ok(BODY))).unwrap();

    let draft = w.read();

    assert_eq!(draft["project"], "PRJ", "{draft}");
    assert_eq!(draft["lines"][0], "Sub-task in PRJ, under PRJ-2121");
    assert_eq!(draft["parent"], "PRJ-2121", "{draft}");
    assert_eq!(draft["like"], "PRJ-2121", "{draft}");
    assert!(draft["copied"].is_array(), "{draft}");
    assert_eq!(draft["empty"], json!(["Assignee", "Sprint"]), "{draft}");
    assert_eq!(draft["ready"], false, "not shown yet: {draft}");
    let newest = w.rows("changed").pop().unwrap();
    assert_eq!(draft["change"]["n"], newest["n"], "{draft}");
    assert_eq!(draft["change"]["text"], newest["text"], "{draft}");
}

#[test]
fn a_title_typed_in_the_view_is_one_changed_line_undone_from_the_chat() {
    let mut w = World::new("api-title");
    let board = screen_board();
    w.set(&board, &["summary=Add the retry flag"]).unwrap();
    let before = w.draft().unwrap()["version"].as_i64().unwrap();
    let chat = w.chat.id.clone();

    let empty = NewTicketApi::title(&mut w.conn, &json!({"chat": chat, "summary": "  "}), NOW);
    let typed = NewTicketApi::title(
        &mut w.conn,
        &json!({"chat": chat, "summary": "Add the retry flag, capped"}),
        NOW,
    );
    let after = w.draft().unwrap();
    let changed = w.rows("changed");
    let token = changed.last().unwrap()["fields"]["undo"]
        .as_str()
        .unwrap()
        .to_string();
    let chat = w.chat.clone();
    let undone = NewTicketApi::undo(&mut w.conn, &chat, &token);

    assert_eq!(empty.0, 400, "{}", empty.1);
    assert_eq!(typed.1["ok"], true, "{}", typed.1);
    assert_eq!(after["version"].as_i64(), Some(before + 1));
    assert_eq!(after["fields"]["summary"], "Add the retry flag, capped");
    assert_eq!(changed.len(), 2, "{changed:?}");
    assert!(undone.is_some());
    assert_eq!(
        w.draft().unwrap()["fields"]["summary"],
        "Add the retry flag"
    );
}

#[test]
fn draft_is_ready_once_shown_and_hidden_while_edited() {
    let mut w = World::new("api-ready");
    let board = screen_board();
    let session = session_of(&mut w);
    let state = |w: &mut World, state: Session| {
        Record::set_state(&mut w.conn, &session, state).unwrap();
    };

    w.set(&board, &["type=Task"]).unwrap();
    w.show(&board);
    state(&mut w, Session::Idle);
    let untitled = w.read()["ready"].clone();
    state(&mut w, Session::Working);
    w.titled(&board);
    let shown_working = w.read()["ready"].clone();
    state(&mut w, Session::Idle);
    let shown_idle = w.read()["ready"].clone();
    state(&mut w, Session::Working);
    w.set(&board, &["summary=Another"]).unwrap();
    let edited_working = w.read()["ready"].clone();
    state(&mut w, Session::Idle);
    let edited_idle = w.read()["ready"].clone();

    assert_eq!(untitled, false, "an empty title is not ready");
    assert_eq!(
        shown_working, true,
        "shown, the session works on other work"
    );
    assert_eq!(shown_idle, true, "shown and idle");
    assert_eq!(edited_working, false, "edited, not yet shown");
    assert_eq!(edited_idle, true, "a session that is not working");
}

#[test]
fn a_gone_drafts_read_says_what_was_written() {
    let mut w = World::new("api-gone");
    let (board, _) = creating(Ok(made()));
    w.titled(&board);
    w.say(&board, DraftWord::Create { anyway: false }).unwrap();

    let read = w.read();

    assert_eq!(read["ok"], false, "{read}");
    assert_eq!(read["written"]["message"], "PRJ-2300 created.", "{read}");
    assert_eq!(read["written"]["link"], format!("{SITE}/browse/PRJ-2300"));
}

#[test]
fn discard_removes_the_draft_and_returns_missing_when_gone() {
    let mut w = World::new("api-discard");
    let board = screen_board();
    w.titled(&board);
    let chat = w.chat.id.clone();

    let first = NewTicketApi::discard(&mut w.conn, &json!({"chat": chat}), NOW);
    let again = NewTicketApi::discard(&mut w.conn, &json!({"chat": chat}), NOW);

    assert_eq!(first.0, 200, "{}", first.1);
    assert_eq!(first.1["ok"], true, "{}", first.1);
    assert_eq!(again.0, 404, "{}", again.1);
    assert!(w.draft().is_none());
}

#[test]
fn discard_removes_a_draft_that_does_not_read_and_leaves_the_other_chats_draft() {
    let mut w = World::new("api-discard-damaged");
    let board = screen_board();
    w.titled(&board);
    let other = w.another_chat("other").id;
    w.damage_draft(&other);

    let answer = NewTicketApi::discard(&mut w.conn, &json!({"chat": other}), NOW);

    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(w.chats_with_a_draft(), [w.chat.id.clone()]);
}

#[test]
fn discard_of_a_draft_whose_lost_press_is_damaged_says_what_may_start_by_itself() {
    let mut w = World::new("api-discard-damaged-press");
    let board = screen_board();
    w.titled(&board);
    let chat = w.chat.id.clone();
    Draft::new(&mut w.conn, &chat)
        .update(|one| one["unanswered"] = json!([{"at": "noon"}]))
        .unwrap();

    let answer = NewTicketApi::discard(&mut w.conn, &json!({"chat": chat}), NOW);

    assert_eq!(answer.0, 200, "{}", answer.1);
    assert!(w.draft().is_none(), "the draft is gone");
    let row = w.rows("changed").pop().unwrap();
    let said = row["text"].as_str().unwrap();
    assert!(
        said.ends_with("Plan by itself may start the ticket Jira made."),
        "{said}"
    );
}

#[test]
fn discard_says_why_when_the_drafts_cannot_be_reached() {
    let mut w = World::new("api-discard-unreached");
    let chat = w.chat.id.clone();
    TestDb::rename_table(&w.state_dir.db(), "drafts", "drafts_gone").unwrap();

    let answer = NewTicketApi::discard(&mut w.conn, &json!({"chat": chat}), NOW);

    assert_eq!(answer.0, 500, "{}", answer.1);
    let said = answer.1["message"].as_str().unwrap();
    assert!(said.contains("no such table: drafts"), "{said}");
}
