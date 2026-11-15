//! `prw events --follow`: the stream tools read. The stream is versioned (PR Watch's public interface): a line of JSON
//! each, `kind` says what: `follow` (the stream is open), `move` (a key moved), `error` (an occurrence of an error),
//! `session` (a session's event).
use std::io::Write;
use std::time::Duration;

use prw_core::clock;
use prw_core::store::Connection;
use prw_core::wire::{usage, Reply, VERSION};
use serde_json::{json, Value};

use crate::app::App;

const LOOK: Duration = Duration::from_millis(100);

/// The numbers the stream goes on from: the last move, the last occurrence of an error and the last session event.
pub struct Seen {
    moves: i64,
    errors: i64,
    session: i64,
}

impl Seen {
    fn of(conn: &Connection) -> Seen {
        Seen {
            moves: Self::newest(conn, "SELECT COALESCE(MAX(id), 0) FROM moves"),
            errors: Self::newest(conn, "SELECT COALESCE(MAX(id), 0) FROM error_history"),
            session: Self::newest(conn, "SELECT COALESCE(MAX(event_at), 0) FROM sessions"),
        }
    }

    fn newest(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |row| row.get(0)).unwrap_or(0)
    }

    fn line(kind: &str, mut fields: Value) -> Value {
        fields["version"] = json!(VERSION);
        fields["kind"] = json!(kind);
        fields
    }

    fn news(&mut self, conn: &Connection) -> rusqlite::Result<Vec<Value>> {
        let mut out = Vec::new();
        let mut moves = conn.prepare(
            "SELECT id, tbl, key, event, frm, \"to\", \"by\", at, refused FROM moves WHERE id > ?1 ORDER BY id",
        )?;
        for row in moves.query_map([self.moves], |row| {
            Ok((row.get::<_, i64>(0)?, Self::line("move", json!({
                "table": row.get::<_, String>(1)?, "key": row.get::<_, String>(2)?, "event": row.get::<_, String>(3)?,
                "from": row.get::<_, String>(4)?, "to": row.get::<_, String>(5)?, "by": row.get::<_, String>(6)?,
                "at": clock::stamp(row.get(7)?), "refused": row.get::<_, i64>(8)? != 0,
            }))))
        })? {
            let (id, value) = row?;
            self.moves = id;
            out.push(value);
        }
        for one in prw_errors::history(conn, self.errors, 1000).unwrap_or_default() {
            self.errors = one.n;
            out.push(Self::line("error", prw_errors::json::occurrence(&one)));
        }
        let mut sessions = conn.prepare(
            "SELECT id, event, event_at FROM sessions WHERE event_at > ?1 ORDER BY event_at",
        )?;
        for row in sessions.query_map([self.session], |row| {
            Ok((row.get::<_, i64>(2)?, Self::line("session", json!({
                "id": row.get::<_, String>(0)?, "event": row.get::<_, String>(1)?, "at": clock::stamp(row.get(2)?),
            }))))
        })? {
            let (at, value) = row?;
            self.session = at;
            out.push(value);
        }
        Ok(out)
    }

    /// `prw events --follow`: prints until its reader goes away.
    pub fn follow(app: &App) -> Reply {
        let conn = app.open()?;
        let mut seen = Seen::of(&conn);
        let mut out = std::io::stdout().lock();
        let mut say = |value: &Value| writeln!(out, "{value}").and_then(|_| out.flush()).is_ok();
        if !say(&Self::line("follow", json!({}))) {
            return Ok(String::new());
        }
        loop {
            for value in seen
                .news(&conn)
                .map_err(|why| usage(format!("pr-watch.db: {why}")))?
            {
                if !say(&value) {
                    return Ok(String::new());
                }
            }
            std::thread::sleep(LOOK);
        }
    }
}
