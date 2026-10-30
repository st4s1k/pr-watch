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
