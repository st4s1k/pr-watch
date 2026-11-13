//! A teammate's comment you closed here: GitHub cannot resolve a review's own text, so the card's Mark (Done or Not
//! relevant) and your "not changed" reply, once it is posted, take it out of the open comments and their count.
use prw_core::keep;
use prw_core::store::Connection;

use crate::picture::{Picture, Thread};
use crate::seen;

/// The word your session gave the comment (`prw settled`): "not changed: <why>".
pub const UNCHANGED: &str = "not changed";
/// The card's Mark words that close a comment here.
const CLOSING: [&str; 2] = ["done", "not relevant"];

/// Your "not changed" word on the thread still holds and its reply went up.
fn answered_no(conn: &Connection, key: &str, thread: &Thread) -> bool {
    keep::note_get(conn, "said", &format!("{key}/{}", thread.id))
        .ok()
        .flatten()
        .is_some_and(|word| word.starts_with(UNCHANGED))
        && seen::holds(conn, key, thread)
        && keep::Replies::on(conn)
            .last(key, &thread.id)
            .ok()
            .flatten()
            .is_some_and(|(_, posted)| posted)
}

/// Read each thread's mark and close the open ones you closed (open again when the mark is taken off), keeping the
/// count of open comments right. Run again it changes nothing.
pub fn settle(conn: &Connection, picture: &mut Picture) {
    let key = picture.key.clone();
    let mut open = i64::from(picture.teammate_comments);
    for thread in &mut picture.threads {
        thread.marked = keep::note_get(conn, "mark", &format!("{key}/{}", thread.id))
            .ok()
            .flatten()
            .unwrap_or_default();
        if thread.answered {
            continue;
        }
        let closed = CLOSING.contains(&thread.marked.as_str()) || answered_no(conn, &key, thread);
        open += i64::from(thread.closed) - i64::from(closed);
        thread.closed = closed;
    }
    picture.teammate_comments = u32::try_from(open.max(0)).unwrap_or(0);
}
