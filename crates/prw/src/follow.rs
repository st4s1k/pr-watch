//! `prw events --follow` and `prw logs open`: the stream tools read, and the log shown with the system's opener.
//! The stream is versioned (PR Watch's public interface): a line of JSON each, `kind` says what: `follow` (the stream is
//! open), `move` (a key moved), `error` (an occurrence of an error), `session` (a session's event).
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use prw_core::store::Connection;
use prw_core::wire::{usage, Reply, VERSION};
use prw_core::{clock, log, open, paths, store};
use serde_json::{json, Value};

const LOOK: Duration = Duration::from_millis(100);

/// `prw logs open events|actions`.
pub fn open_log(state_dir: &Path, name: &str) -> Reply {
    if ![log::EVENTS, log::ACTIONS].contains(&name) {
        return Err(usage("usage: prw logs open events|actions"));
    }
    let file = paths::log(state_dir, name);
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file);
    open::path(&file).map_err(usage)?;
    Ok(format!("{}\n", file.display()))
}

fn line(kind: &str, mut fields: Value) -> Value {
    fields["version"] = json!(VERSION);
    fields["kind"] = json!(kind);
    fields
}

/// The numbers the stream goes on from: the last move, the last occurrence of an error and the last session event.
struct Seen {
    moves: i64,
    errors: i64,
    session: i64,
}

fn newest(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap_or(0)
}

fn news(conn: &Connection, seen: &mut Seen) -> rusqlite::Result<Vec<Value>> {
    let mut out = Vec::new();
    let mut moves = conn.prepare(
        "SELECT id, tbl, key, event, frm, \"to\", \"by\", at, refused FROM moves WHERE id > ?1 ORDER BY id",
    )?;
    for row in moves.query_map([seen.moves], |row| {
        Ok((row.get::<_, i64>(0)?, line("move", json!({
            "table": row.get::<_, String>(1)?, "key": row.get::<_, String>(2)?, "event": row.get::<_, String>(3)?,
            "from": row.get::<_, String>(4)?, "to": row.get::<_, String>(5)?, "by": row.get::<_, String>(6)?,
            "at": clock::stamp(row.get(7)?), "refused": row.get::<_, i64>(8)? != 0,
        }))))
    })? {
        let (id, value) = row?;
        seen.moves = id;
        out.push(value);
    }
    for one in prw_errors::history(conn, seen.errors, 1000).unwrap_or_default() {
        seen.errors = one.n;
        out.push(line("error", prw_errors::json::occurrence(&one)));
    }
    let mut sessions = conn.prepare(
        "SELECT id, event, event_at FROM sessions WHERE event_at > ?1 ORDER BY event_at",
    )?;
    for row in sessions.query_map([seen.session], |row| {
        Ok((row.get::<_, i64>(2)?, line("session", json!({
            "id": row.get::<_, String>(0)?, "event": row.get::<_, String>(1)?, "at": clock::stamp(row.get(2)?),
        }))))
    })? {
        let (at, value) = row?;
        seen.session = at;
        out.push(value);
    }
    Ok(out)
}

/// `prw events --follow`: prints until its reader goes away.
pub fn events(state_dir: &Path) -> Reply {
    let conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let mut seen = Seen {
        moves: newest(&conn, "SELECT COALESCE(MAX(id), 0) FROM moves"),
        errors: newest(&conn, "SELECT COALESCE(MAX(id), 0) FROM error_history"),
        session: newest(&conn, "SELECT COALESCE(MAX(event_at), 0) FROM sessions"),
    };
    let mut out = std::io::stdout().lock();
    let mut say = |value: &Value| writeln!(out, "{value}").and_then(|_| out.flush()).is_ok();
    if !say(&line("follow", json!({}))) {
        return Ok(String::new());
    }
    loop {
        for value in news(&conn, &mut seen).map_err(|why| usage(format!("pr-watch.db: {why}")))? {
            if !say(&value) {
                return Ok(String::new());
            }
        }
        std::thread::sleep(LOOK);
    }
}
