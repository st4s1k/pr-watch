use super::*;
use crate::world::{World, MINE, NOW};
use prw_core::sessions::MockSessions;

fn answer(w: &mut World, card: Card, word: TalkWord) -> Result<String, String> {
    let id = w.chat.id.clone();
    let talk = CardTalk {
        chat: &id,
        asks: Ok(word),
    };
    CardWords::new(&w.state_dir, &MockSessions::new(), MINE, NOW)
        .run(&mut w.conn, talk, |_, _| Ok(card))
        .map_err(|why| why.line)
}

fn tell(w: &mut World, who: &str) -> String {
    let text = &["Pull", "first"];
    answer(w, Card::default(), TalkWord::Tell { who, text }).unwrap_err()
}

#[test]
fn a_private_review_is_never_messaged() {
    let mut w = World::new("words-review");
    w.live("chat", "working");
    w.session("rev-9", "review", "idle");

    assert_eq!(
        tell(&mut w, "rev-9"),
        "rev-9 is a private review, which holds a lock on GitHub: it is never messaged"
    );
}

#[test]
fn a_fix_session_is_never_messaged() {
    let mut w = World::new("words-fix");
    w.live("chat", "working");
    w.session("fix-9", "fix", "idle");

    assert!(
        tell(&mut w, "fix-9").starts_with("fix-9 hears only about its own findings"),
        "{}",
        tell(&mut w, "fix-9")
    );
}

#[test]
fn the_chats_own_session_is_no_session_to_tell() {
    let mut w = World::new("words-own");
    w.live("chat", "working");

    assert!(
        tell(&mut w, MINE).starts_with(&format!("no session called {MINE}")),
        "{}",
        tell(&mut w, MINE)
    );
}

#[test]
fn an_ended_session_points_to_its_history() {
    let mut w = World::new("words-ended");
    w.live("chat", "working");
    w.session("PRJ-1-plan", "plan", "ended");
    let id = w.chat.id.clone();

    assert_eq!(
        tell(&mut w, "PRJ-1-plan"),
        format!("PRJ-1-plan has ended: read its history with `ticket-workflow sessions {id} read PRJ-1-plan`")
    );
}

#[test]
fn a_sessions_read_that_fails_is_the_answer_of_every_word() {
    let mut w = World::new("words-unread");
    w.live("chat", "working");
    w.session("PRJ-1-plan", "plan", "idle");
    prw_store::testhelp::TestDb::rename_table(&w.state_dir.db(), "sessions", "sessions_gone")
        .unwrap();
    let who = "PRJ-1-plan";
    let text = &["Pull", "first"];
    let why = "the sessions could not be read: pr-watch.db: no such table: sessions";

    for word in [
        TalkWord::List,
        TalkWord::Read { who, last: None },
        TalkWord::Tell { who, text },
    ] {
        let said = answer(&mut w, Card::default(), word).unwrap_err();
        assert!(said.starts_with(why), "{said}");
    }
}

fn holding(ids: &[&str]) -> Card {
    Card {
        ids: ids.iter().map(|id| (*id).to_string()).collect(),
        ..Card::default()
    }
}

fn damaged(name: &str) -> World {
    let mut w = World::new(name);
    w.live("chat", "working");
    w.session("PRJ-1-plan", "plan", "idle");
    w.session("PRJ-2-fix", "fix", "ended");
    w.conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET kind = 'unread' WHERE id = 'PRJ-2-fix'",
                [],
            )
        })
        .unwrap();
    w
}

fn read(who: &str) -> TalkWord<'_> {
    TalkWord::Read { who, last: None }
}

#[test]
fn a_damaged_session_of_other_work_stops_no_word() {
    let mut w = damaged("words-damaged-other");
    let card = || holding(&["PRJ-1-plan"]);

    let listed = answer(&mut w, card(), TalkWord::List).unwrap();
    assert!(listed.starts_with("story  PRJ-1-plan  idle"), "{listed}");
    let history = answer(&mut w, card(), read("PRJ-1-plan"));
    assert!(
        history
            .as_ref()
            .is_ok_and(|text| text.contains("PRJ-1-plan")),
        "{history:?}"
    );
    assert_eq!(answer(&mut w, card(), read("story")), history);
}

#[test]
fn a_damaged_session_of_the_card_is_named_and_the_others_answer_by_their_id() {
    let mut w = damaged("words-damaged-own");
    let card = || holding(&["PRJ-1-plan", "PRJ-2-fix"]);

    let history = answer(&mut w, card(), read("PRJ-1-plan"));
    assert!(
        history
            .as_ref()
            .is_ok_and(|text| text.contains("PRJ-1-plan")),
        "{history:?}"
    );
    let why = answer(&mut w, card(), TalkWord::List).unwrap_err();
    assert!(why.contains("session PRJ-2-fix could not be read"), "{why}");
}
