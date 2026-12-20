use prw_answers::logs::LogLine;
use prw_core::log::OrLog;
use prw_store::store::{self, params, AsRx, SqlResult};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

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
    pub fn history(conn: &impl AsRx, after: i64, limit: usize) -> Result<Vec<Occurrence>, Error> {
        conn.as_rx()
            .query_map(
                "SELECT id, at, error_id, source, severity, repo, message, detail FROM error_history WHERE id > ?1 ORDER BY id LIMIT ?2",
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
            )
            .map_err(Error::from)
    }

    pub fn forget_old(state_dir: &StateDir, days: u32) {
        if let Ok(conn) = store::open(&state_dir.db()) {
            conn.write(|tx| -> SqlResult<_> {
                tx.exec(
                    "DELETE FROM error_history WHERE at < ?1",
                    [clock::now() - i64::from(days) * clock::DAY],
                )
            })
            .or_log("prune error history");
        }
    }

    pub fn log_line(&self) -> LogLine {
        LogLine {
            n: self.n,
            at: clock::stamp(self.at),
            id: Some(self.id.clone()),
            source: self.source.clone(),
            severity: self.severity.clone(),
            repo: self.repo.clone(),
            message: self.message.clone(),
            detail: self.detail.clone(),
            ..LogLine::default()
        }
    }

    pub fn json(&self) -> Value {
        serde_json::to_value(self.log_line()).unwrap_or(Value::Null)
    }
}
