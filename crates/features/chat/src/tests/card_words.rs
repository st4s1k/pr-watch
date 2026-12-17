use super::*;
use crate::world::{World, MINE, NOW};
use prw_core::sessions::MockSessions;

fn tell(w: &mut World, who: &str) -> String {
    let id = w.chat.id.clone();
    let talk = CardTalk {
        chat: &id,
        asks: Ok(TalkWord::Tell {
            who,
            text: &["Pull", "first"],
        }),
    };
    CardWords::new(&w.state_dir, &MockSessions::new(), MINE, NOW)
        .run(&mut w.conn, talk, |_, _| Card::default())
        .unwrap_err()
        .line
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
