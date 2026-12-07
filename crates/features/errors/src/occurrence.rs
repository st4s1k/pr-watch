use prw_store::store::{self, Connection};
use prw_types::clock;
use prw_types::statedir::StateDir;
use rusqlite::params;
use serde_json::{json, Value};

use crate::Error;

pub struct Occurrence {
    pub n: i64,
    pub at: i64,
    pub id: String,
    pub source: String,
    pub severity: String,
    pub repo: Option<String>,
    pub message: String,
    pub detail: Option<String>,
}

impl Occurrence {
    pub fn history(conn: &Connection, after: i64, limit: usize) -> Result<Vec<Occurrence>, Error> {
        let mut statement = conn
            .prepare("SELECT id, at, error_id, source, severity, repo, message, detail FROM error_history WHERE id > ?1 ORDER BY id LIMIT ?2")?;
        let rows = statement.query_map(
            params![after, i64::try_from(limit).unwrap_or(i64::MAX)],
            |row| {
                Ok(Occurrence {
                    n: row.get(0)?,
                    at: row.get(1)?,
                    id: row.get(2)?,
                    source: row.get(3)?,
                    severity: row.get(4)?,
                    repo: row.get(5)?,
                    message: row.get(6)?,
                    detail: row.get(7)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn forget_old(state_dir: &StateDir, days: u32) {
        if let Ok(conn) = store::open(&state_dir.db()) {
            let _ = conn.execute(
                "DELETE FROM error_history WHERE at < ?1",
                [clock::now() - i64::from(days) * clock::DAY],
            );
        }
    }

    pub fn json(&self) -> Value {
        json!({
            "n": self.n, "at": clock::stamp(self.at), "id": self.id, "source": self.source, "severity": self.severity,
            "repo": self.repo, "message": self.message, "detail": self.detail,
        })
    }
}
