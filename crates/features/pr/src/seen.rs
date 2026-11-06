//! What a session has read of a teammate's thread and what it said about it. Both hold only while no newer comment of a
//! teammate came: they are kept against the thread's mark (`Thread::mark`), not its bare id.
use prw_core::keep;
use prw_core::store::Connection;

use crate::picture::{Say, Thread};

/// The note of the read (key: `<pr>/<mark>`), written by `prw ack`.
pub const READ: &str = "read";
/// The note of the mark a word was given at (key: `<pr>/<thread>`).
pub const SAID_FOR: &str = "saidfor";

fn has(conn: &Connection, kind: &str, key: &str) -> bool {
    keep::note_get(conn, kind, key).is_ok_and(|kept| kept.is_some())
}

/// The session has read the thread's newest teammate comment (nothing to read when no comment id is known).
pub fn read(conn: &Connection, key: &str, thread: &Thread) -> bool {
    thread.newest() == 0 || has(conn, READ, &format!("{key}/{}", thread.mark()))
}

/// A word of the session covers the thread: given, and given at the thread's mark.
pub fn holds(conn: &Connection, key: &str, thread: &Thread) -> bool {
    let note = format!("{key}/{}", thread.id);
    if !has(conn, "said", &note) {
        return false;
    }
    match keep::note_get(conn, SAID_FOR, &note) {
        Ok(Some(mark)) => mark == thread.mark(),
        Ok(None) => thread.mark() == thread.id,
        Err(_) => false,
    }
}

/// The session gives the thread a word now: it covers what the thread holds now.
pub fn said_for(
    conn: &mut Connection,
    key: &str,
    thread: &Thread,
) -> Result<(), prw_core::wire::Failure> {
    keep::note_put(
        conn,
        SAID_FOR,
        &format!("{key}/{}", thread.id),
        &thread.mark(),
    )
}

/// The refusal of a reply on a comment nobody has read.
pub fn unread(thread: &Thread) -> String {
    let newest = thread.newest();
    let last = thread.comments.iter().find(|say| say.id == newest);
    format!(
        "{} commented at {} and you have not read it: run `prw open`, then `prw ack` for {}",
        last.map_or("a teammate", Say::who),
        last.map_or("", |say| say.at.as_str()),
        thread.id
    )
}
