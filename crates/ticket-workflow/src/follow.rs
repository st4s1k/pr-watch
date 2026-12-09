use std::io::Write;
use std::time::Duration;

use prw_action::wire::VERSION;
use prw_store::store::{Db, SqlResult};
use prw_types::clock;
use prw_types::failure::{usage, Reply};
use serde_json::{json, Value};

use crate::app::App;

const LOOK: Duration = Duration::from_millis(100);

pub struct Seen {
    moves: i64,
    errors: i64,
    session: i64,
}

impl Seen {
    fn of(conn: &Db) -> Seen {
        Seen {
            moves: Self::newest(conn, "SELECT COALESCE(MAX(id), 0) FROM moves"),
            errors: Self::newest(conn, "SELECT COALESCE(MAX(id), 0) FROM error_history"),
            session: Self::newest(conn, "SELECT COALESCE(MAX(event_at), 0) FROM sessions"),
        }
    }

    fn newest(conn: &Db, sql: &str) -> i64 {
        conn.rx().query_row(sql, [], |row| row.get(0)).unwrap_or(0)
    }

    fn line(kind: &str, mut fields: Value) -> Value {
        fields["version"] = json!(VERSION);
        fields["kind"] = json!(kind);
        fields
    }

    fn news(&mut self, conn: &Db) -> SqlResult<Vec<Value>> {
        let mut out = Vec::new();
        let rows = conn.rx().query_map(
            "SELECT id, tbl, key, event, frm, \"to\", \"by\", at, refused FROM moves WHERE id > ?1 ORDER BY id",
            [self.moves],
            |row| {
                Ok((row.get::<_, i64>(0)?, Self::line("move", json!({
                    "table": row.get::<_, String>(1)?, "key": row.get::<_, String>(2)?, "event": row.get::<_, String>(3)?,
                    "from": row.get::<_, String>(4)?, "to": row.get::<_, String>(5)?, "by": row.get::<_, String>(6)?,
                    "at": clock::stamp(row.get(7)?), "refused": row.get::<_, i64>(8)? != 0,
                }))))
            },
        )?;
        for (id, value) in rows {
            self.moves = id;
            out.push(value);
        }
        for one in prw_errors::Occurrence::history(conn, self.errors, 1000).unwrap_or_default() {
            self.errors = one.n;
            out.push(Self::line("error", one.json()));
        }
        let session_rows = conn.rx().query_map(
            "SELECT id, event, event_at FROM sessions WHERE event_at > ?1 ORDER BY event_at",
            [self.session],
            |row| {
                Ok((row.get::<_, i64>(2)?, Self::line("session", json!({
                    "id": row.get::<_, String>(0)?, "event": row.get::<_, String>(1)?, "at": clock::stamp(row.get(2)?),
                }))))
            },
        )?;
        for (at, value) in session_rows {
            self.session = at;
            out.push(value);
        }
        Ok(out)
    }

    pub fn follow(app: &App) -> Reply {
        let conn = app.open()?;
        let mut seen = Seen::of(&conn);
        let mut out = std::io::stdout().lock();
        let mut say = |value: &Value| writeln!(out, "{value}").and_then(|()| out.flush()).is_ok();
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
