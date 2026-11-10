//! The small facts prw keeps beside the states, in `pr-watch.db`: a PR's latest picture, the dones that wait for
//! their turn, a change asked in a chat, the kind of each item of a PR, and the authors' names. Each is replaced or
//! deleted, never a list of past facts.
use rusqlite::{params, Connection, OptionalExtension};

use crate::wire::{usage, Failure};
use crate::{clock, store};

fn broken(why: rusqlite::Error) -> Failure {
    usage(format!("pr-watch.db: {why}"))
}

/// Keep `facts` as the latest picture of `key`, replacing the one before.
pub fn put_picture(
    conn: &mut Connection,
    tbl: &str,
    key: &str,
    now: i64,
    facts: &str,
) -> Result<(), Failure> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "INSERT INTO pictures (tbl, key, at, facts) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (tbl, key) DO UPDATE SET at = excluded.at, facts = excluded.facts",
        params![tbl, key, now, facts],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

pub fn picture(conn: &Connection, tbl: &str, key: &str) -> Result<Option<String>, Failure> {
    conn.query_row(
        "SELECT facts FROM pictures WHERE tbl = ?1 AND key = ?2",
        params![tbl, key],
        |row| row.get(0),
    )
    .optional()
    .map_err(broken)
}

/// When the latest picture of `key` was kept.
/// The keys that have a picture in `tbl`.
pub fn picture_keys(conn: &Connection, tbl: &str) -> Result<Vec<String>, Failure> {
    let mut query = conn
        .prepare("SELECT key FROM pictures WHERE tbl = ?1 ORDER BY key")
        .map_err(broken)?;
    let rows = query.query_map([tbl], |row| row.get(0)).map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

pub fn picture_at(conn: &Connection, tbl: &str, key: &str) -> Result<Option<i64>, Failure> {
    conn.query_row(
        "SELECT at FROM pictures WHERE tbl = ?1 AND key = ?2",
        params![tbl, key],
        |row| row.get(0),
    )
    .optional()
    .map_err(broken)
}

/// What a done from a job that did not own the state turned into.
pub enum Done {
    /// Never seen.
    New,
    /// Kept, waiting for its turn.
    Waiting,
    /// Already taken: sent twice, it changes nothing.
    Taken,
}

pub fn done_state(conn: &Connection, key: &str, job: &str) -> Result<Done, Failure> {
    let taken: Option<i64> = conn
        .query_row(
            "SELECT taken FROM dones WHERE key = ?1 AND job = ?2",
            params![key, job],
            |row| row.get(0),
        )
        .optional()
        .map_err(broken)?;
    Ok(match taken {
        None => Done::New,
        Some(0) => Done::Waiting,
        Some(_) => Done::Taken,
    })
}

/// Keep a done (its outcome word) for `job`; `taken` says it has been acted on.
pub fn put_done(
    conn: &mut Connection,
    key: &str,
    job: &str,
    outcome: &str,
    taken: bool,
    now: i64,
) -> Result<(), Failure> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "INSERT INTO dones (key, job, outcome, at, taken) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (key, job) DO UPDATE SET taken = excluded.taken",
        params![key, job, outcome, now, taken],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// The outcome word kept for `job` while it waits for its turn.
pub fn waiting_done(conn: &Connection, key: &str, job: &str) -> Result<Option<String>, Failure> {
    conn.query_row(
        "SELECT outcome FROM dones WHERE key = ?1 AND job = ?2 AND taken = 0",
        params![key, job],
        |row| row.get(0),
    )
    .optional()
    .map_err(broken)
}

/// The change you asked for in a chat, open until its owner's done.
pub fn put_change(conn: &mut Connection, key: &str, why: &str, now: i64) -> Result<(), Failure> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "INSERT INTO changes (key, why, at) VALUES (?1, ?2, ?3) ON CONFLICT (key) DO NOTHING",
        params![key, why, now],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

pub fn change_open(conn: &Connection, key: &str) -> Result<bool, Failure> {
    conn.query_row("SELECT 1 FROM changes WHERE key = ?1", [key], |_| Ok(()))
        .optional()
        .map(|found| found.is_some())
        .map_err(broken)
}

pub fn clear_change(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    conn.execute("DELETE FROM changes WHERE key = ?1", [key])
        .map(|_| ())
        .map_err(broken)
}

/// Remember an item of a PR and its kind. Err(owner) when another PR already has an item with that id.
pub fn put_item(conn: &mut Connection, pr: &str, item: &str, kind: &str) -> Result<(), Failure> {
    conn.execute(
        "INSERT INTO items (pr, item, kind) VALUES (?1, ?2, ?3) ON CONFLICT (pr, item) DO NOTHING",
        params![pr, item, kind],
    )
    .map(|_| ())
    .map_err(broken)
}

/// The PRs that have an item with this id.
pub fn item_owners(conn: &Connection, item: &str) -> Result<Vec<String>, Failure> {
    let mut query = conn
        .prepare("SELECT pr FROM items WHERE item = ?1 ORDER BY pr")
        .map_err(broken)?;
    let owners = query.query_map([item], |row| row.get(0)).map_err(broken)?;
    owners.collect::<Result<_, _>>().map_err(broken)
}

/// The items of a PR with their kind, in the order they were found.
pub fn items_of(conn: &Connection, pr: &str) -> Result<Vec<(String, String)>, Failure> {
    let mut query = conn
        .prepare("SELECT item, kind FROM items WHERE pr = ?1 ORDER BY rowid")
        .map_err(broken)?;
    let rows = query
        .query_map([pr], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

/// The LIKE pattern (escape `\`) for the keys of a PR's items, `<pr>/<item>`.
pub fn items_like(pr: &str) -> String {
    format!(
        "{}/%",
        pr.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

/// How many items of the PR are in `state`.
pub fn items_in(conn: &Connection, pr: &str, state: &str) -> Result<usize, Failure> {
    conn.query_row(
        "SELECT COUNT(*) FROM states WHERE tbl = 'item' AND key LIKE ?1 ESCAPE '\\' AND state = ?2",
        params![items_like(pr), state],
        |row| row.get::<_, i64>(0),
    )
    .map(|count| usize::try_from(count).unwrap_or(0))
    .map_err(broken)
}

/// An author's name, kept a week; the ones older go.
pub const NAMES_KEPT: i64 = 7 * clock::DAY;

pub fn put_names(
    conn: &mut Connection,
    names: &[(String, String)],
    now: i64,
) -> Result<usize, Failure> {
    let tx = store::write(conn).map_err(broken)?;
    for (login, name) in names {
        tx.execute(
            "INSERT INTO names (login, name, at) VALUES (?1, ?2, ?3)
             ON CONFLICT (login) DO UPDATE SET name = excluded.name, at = excluded.at",
            params![login, name, now],
        )
        .map_err(broken)?;
    }
    tx.execute("DELETE FROM names WHERE at < ?1", [now - NAMES_KEPT])
        .map_err(broken)?;
    let kept = tx
        .query_row("SELECT COUNT(*) FROM names", [], |row| row.get::<_, i64>(0))
        .map_err(broken)?;
    tx.commit().map_err(broken)?;
    Ok(usize::try_from(kept).unwrap_or(0))
}

/// The display name GitHub gave for `login` that a check kept (`put_names`); none while it kept none.
pub fn name_of(conn: &Connection, login: &str) -> Result<Option<String>, Failure> {
    conn.query_row("SELECT name FROM names WHERE login = ?1", [login], |row| {
        row.get(0)
    })
    .optional()
    .map_err(broken)
}

/// What `prw serve` keeps to start the same next time: its port and token, whether the phone's listener is on and the
/// network it was turned on in, the look the pages keep (the theme).
pub fn serve_get(conn: &Connection, name: &str) -> Result<Option<String>, Failure> {
    conn.query_row("SELECT value FROM serve WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .optional()
    .map_err(broken)
}

pub fn serve_put(conn: &mut Connection, name: &str, value: &str) -> Result<(), Failure> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "INSERT INTO serve (name, value) VALUES (?1, ?2)
         ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        params![name, value],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// Fixes a session staged in `folder`, on a branch whose head its owner read; kept until they are pushed or their
/// lease is lost.
pub struct Staged {
    pub folder: String,
    pub head: String,
}

pub fn put_staged(
    conn: &mut Connection,
    key: &str,
    folder: &str,
    head: &str,
    now: i64,
) -> Result<(), Failure> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "INSERT INTO staged (key, folder, head, at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (key) DO UPDATE SET folder = excluded.folder, head = excluded.head, at = excluded.at",
        params![key, folder, head, now],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

pub fn staged(conn: &Connection, key: &str) -> Result<Option<Staged>, Failure> {
    conn.query_row(
        "SELECT folder, head FROM staged WHERE key = ?1",
        [key],
        |row| {
            Ok(Staged {
                folder: row.get(0)?,
                head: row.get(1)?,
            })
        },
    )
    .optional()
    .map_err(broken)
}

pub fn clear_staged(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    conn.execute("DELETE FROM staged WHERE key = ?1", [key])
        .map(|_| ())
        .map_err(broken)
}

/// A reply a session wrote to a teammate's thread, posted after the push.
pub struct Reply {
    pub id: i64,
    pub thread: String,
    pub body: String,
    /// When the session wrote it: a comment after this one was not seen by the session.
    pub at: i64,
}

pub fn put_reply(
    conn: &mut Connection,
    key: &str,
    thread: &str,
    body: &str,
    now: i64,
) -> Result<(), Failure> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "DELETE FROM replies WHERE key = ?1 AND thread = ?2 AND status != ?3",
        params![key, thread, POSTED],
    )
    .map_err(broken)?;
    tx.execute(
        "INSERT INTO replies (key, thread, body, at) VALUES (?1, ?2, ?3, ?4)",
        params![key, thread, body, now],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// The draft of a thread taken back: true when there was one. A reply that is posted stays.
pub fn drop_draft(conn: &mut Connection, key: &str, thread: &str) -> Result<bool, Failure> {
    conn.execute(
        "DELETE FROM replies WHERE key = ?1 AND thread = ?2 AND status != ?3",
        params![key, thread, POSTED],
    )
    .map(|gone| gone > 0)
    .map_err(broken)
}

/// The draft of a thread that is not posted yet, written or due.
pub fn draft_reply(conn: &Connection, key: &str, thread: &str) -> Result<Option<Reply>, Failure> {
    conn.query_row(
        "SELECT id, thread, body, at FROM replies WHERE key = ?1 AND thread = ?2 AND status != ?3 ORDER BY id DESC",
        params![key, thread, POSTED],
        |row| {
            Ok(Reply {
                id: row.get(0)?,
                thread: row.get(1)?,
                body: row.get(2)?,
                at: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(broken)
}

/// The last reply written for a thread: its words and whether it is posted.
pub fn last_reply(
    conn: &Connection,
    key: &str,
    thread: &str,
) -> Result<Option<(String, bool)>, Failure> {
    conn.query_row(
        "SELECT body, status FROM replies WHERE key = ?1 AND thread = ?2 ORDER BY id DESC",
        params![key, thread],
        |row| Ok((row.get(0)?, row.get::<_, i64>(1)? == POSTED)),
    )
    .optional()
    .map_err(broken)
}

/// The replies of a PR written and not yet due: they wait for the push of the fixes they tell about.
const WRITTEN: i64 = 0;
const DUE: i64 = 1;
const POSTED: i64 = 2;

/// The push carried the fixes: every reply written so far is due.
pub fn replies_due(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    conn.execute(
        "UPDATE replies SET status = ?2 WHERE key = ?1 AND status = ?3",
        params![key, DUE, WRITTEN],
    )
    .map(|_| ())
    .map_err(broken)
}

/// One written reply is due now, with no push to wait for.
pub fn reply_due(conn: &mut Connection, id: i64) -> Result<(), Failure> {
    conn.execute(
        "UPDATE replies SET status = ?2 WHERE id = ?1 AND status = ?3",
        params![id, DUE, WRITTEN],
    )
    .map(|_| ())
    .map_err(broken)
}

/// Where a reply stands on its way up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    /// Waits for the push of the fixes it tells about.
    Written,
    /// Posts at the next check.
    Due,
    Posted,
}

/// Every reply kept for a PR in the order written, with where it stands; of the posted ones only a thread's last.
pub fn replies_of(conn: &Connection, key: &str) -> Result<Vec<(Reply, Standing)>, Failure> {
    let mut query = conn
        .prepare("SELECT id, thread, body, at, status FROM replies WHERE key = ?1 ORDER BY id")
        .map_err(broken)?;
    let rows = query
        .query_map([key], |row| {
            let standing = match row.get::<_, i64>(4)? {
                WRITTEN => Standing::Written,
                DUE => Standing::Due,
                _ => Standing::Posted,
            };
            let reply = Reply {
                id: row.get(0)?,
                thread: row.get(1)?,
                body: row.get(2)?,
                at: row.get(3)?,
            };
            Ok((reply, standing))
        })
        .map_err(broken)?;
    let mut all: Vec<(Reply, Standing)> = rows.collect::<Result<_, _>>().map_err(broken)?;
    let last_posted: std::collections::HashMap<String, i64> = all
        .iter()
        .filter(|(_, standing)| *standing == Standing::Posted)
        .map(|(reply, _)| (reply.thread.clone(), reply.id))
        .collect();
    all.retain(|(reply, standing)| {
        *standing != Standing::Posted || last_posted.get(&reply.thread) == Some(&reply.id)
    });
    Ok(all)
}

/// The replies of a PR written and waiting for a push, in the order they were written.
pub fn written_replies(conn: &Connection, key: &str) -> Result<Vec<Reply>, Failure> {
    replies_in(conn, key, WRITTEN)
}

/// The push was lost: the replies written told about fixes that were not pushed.
pub fn replies_drop(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    conn.execute(
        "DELETE FROM replies WHERE key = ?1 AND status = ?2",
        params![key, WRITTEN],
    )
    .map(|_| ())
    .map_err(broken)
}

/// A PR ended: its replies that never went up are gone.
pub fn drop_unposted_replies(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    conn.execute(
        "DELETE FROM replies WHERE key = ?1 AND status != ?2",
        params![key, POSTED],
    )
    .map(|_| ())
    .map_err(broken)
}

/// The PRs with a reply not posted yet or fixes staged.
pub fn keys_with_unsent(conn: &Connection) -> Result<Vec<String>, Failure> {
    let mut query = conn
        .prepare(
            "SELECT key FROM replies WHERE status != ?1 UNION SELECT key FROM staged ORDER BY key",
        )
        .map_err(broken)?;
    let rows = query
        .query_map([POSTED], |row| row.get(0))
        .map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

/// The replies of a PR due and not posted yet, in the order they were written.
pub fn due_replies(conn: &Connection, key: &str) -> Result<Vec<Reply>, Failure> {
    replies_in(conn, key, DUE)
}

fn replies_in(conn: &Connection, key: &str, status: i64) -> Result<Vec<Reply>, Failure> {
    let mut query = conn
        .prepare(
            "SELECT id, thread, body, at FROM replies WHERE key = ?1 AND status = ?2 ORDER BY id",
        )
        .map_err(broken)?;
    let rows = query
        .query_map(params![key, status], |row| {
            Ok(Reply {
                id: row.get(0)?,
                thread: row.get(1)?,
                body: row.get(2)?,
                at: row.get(3)?,
            })
        })
        .map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

pub fn posted_reply(conn: &mut Connection, id: i64) -> Result<(), Failure> {
    conn.execute(
        "UPDATE replies SET status = ?2 WHERE id = ?1",
        params![id, POSTED],
    )
    .map(|_| ())
    .map_err(broken)
}

/// The keys with a reply due.
pub fn keys_with_due_replies(conn: &Connection) -> Result<Vec<String>, Failure> {
    let mut query = conn
        .prepare("SELECT DISTINCT key FROM replies WHERE status = ?1 ORDER BY key")
        .map_err(broken)?;
    let rows = query.query_map([DUE], |row| row.get(0)).map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

/// A card's switch: None while its owner never flipped it.
pub fn switch(conn: &Connection, key: &str, name: &str) -> Result<Option<bool>, Failure> {
    conn.query_row(
        "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
        params![key, name],
        |row| row.get::<_, i64>(0),
    )
    .optional()
    .map(|found| found.map(|value| value != 0))
    .map_err(broken)
}

pub fn put_switch(conn: &mut Connection, key: &str, name: &str, on: bool) -> Result<(), Failure> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "INSERT INTO switches (key, name, value) VALUES (?1, ?2, ?3)
         ON CONFLICT (key, name) DO UPDATE SET value = excluded.value",
        params![key, name, on],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// The small notes of a PR's jobs, one value per kind and key: a claim, a read item, a mark, what a session was told,
/// a step that failed on the network. They live in the table `prw serve` keeps its own in, under `note:<kind>:<key>`.
fn note_name(kind: &str, key: &str) -> String {
    format!("note:{kind}:{key}")
}

/// The notes of a repo whose read fails (key: the repo): `READ_FAILING` holds `since|loggedAt|why` in seconds, `READ_TRIED`
/// the second of its last try. The check writes them (`faillog`), the cards read them.
pub const READ_FAILING: &str = "read-failing";
pub const READ_TRIED: &str = "read-tried";

pub fn note_put(conn: &mut Connection, kind: &str, key: &str, value: &str) -> Result<(), Failure> {
    serve_put(conn, &note_name(kind, key), value)
}

/// Takes a note for `value` in one write, so two processes never both take it: the note's earlier value (none: it was
/// not kept) when it was changed, none at all when it held `value` already.
pub fn note_claim(
    conn: &mut Connection,
    kind: &str,
    key: &str,
    value: &str,
) -> Result<Option<Option<String>>, Failure> {
    let name = note_name(kind, key);
    let tx = store::write(conn).map_err(broken)?;
    let before = serve_get(&tx, &name)?;
    if before.as_deref() == Some(value) {
        return Ok(None);
    }
    tx.execute(
        "INSERT INTO serve (name, value) VALUES (?1, ?2)
         ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        params![name, value],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)?;
    Ok(Some(before))
}

pub fn note_get(conn: &Connection, kind: &str, key: &str) -> Result<Option<String>, Failure> {
    serve_get(conn, &note_name(kind, key))
}

pub fn note_del(conn: &mut Connection, kind: &str, key: &str) -> Result<(), Failure> {
    conn.execute("DELETE FROM serve WHERE name = ?1", [note_name(kind, key)])
        .map(|_| ())
        .map_err(broken)
}

/// The notes of a kind: (key, value), by key.
pub fn notes(conn: &Connection, kind: &str) -> Result<Vec<(String, String)>, Failure> {
    notes_under(conn, kind, "")
}

/// The notes of a kind whose key begins with `under`: (key, value), by key.
pub fn notes_under(
    conn: &Connection,
    kind: &str,
    under: &str,
) -> Result<Vec<(String, String)>, Failure> {
    let (kind_len, prefix) = (note_name(kind, "").len(), note_name(kind, under));
    let mut query = conn
        .prepare("SELECT name, value FROM serve WHERE substr(name, 1, ?1) = ?2 ORDER BY name")
        .map_err(broken)?;
    let rows = query
        .query_map(
            params![i64::try_from(prefix.len()).unwrap_or(0), prefix],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .map_err(broken)?;
    let found: Vec<(String, String)> = rows.collect::<Result<_, _>>().map_err(broken)?;
    Ok(found
        .into_iter()
        .map(|(name, value)| (name[kind_len..].to_string(), value))
        .collect())
}

/// Delete the notes of a kind whose key begins with `under`.
pub fn note_del_under(conn: &mut Connection, kind: &str, under: &str) -> Result<(), Failure> {
    let prefix = note_name(kind, under);
    conn.execute(
        "DELETE FROM serve WHERE substr(name, 1, ?1) = ?2",
        params![i64::try_from(prefix.len()).unwrap_or(0), prefix],
    )
    .map(|_| ())
    .map_err(broken)
}
