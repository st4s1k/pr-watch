use std::time::{Duration, Instant};

use prw_core::log;
use prw_types::failure::{usage, Failure};
use serde_json::{json, Value};

use crate::store::{broken, params, Db, SqlError};

const POLL: Duration = Duration::from_millis(25);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Status,
    Shutdown,
    PowerOn,
    Reopen,
    ShowWindow,
    Run,
    Quit,
}

impl Ask {
    pub fn as_str(self) -> &'static str {
        match self {
            Ask::Status => "status",
            Ask::Shutdown => "shutdown",
            Ask::PowerOn => "power-on",
            Ask::Reopen => "reopen",
            Ask::ShowWindow => "show-window",
            Ask::Run => "run",
            Ask::Quit => "quit",
        }
    }

    pub fn parse(raw: &str) -> Option<Ask> {
        match raw {
            "status" => Some(Ask::Status),
            "shutdown" => Some(Ask::Shutdown),
            "power-on" => Some(Ask::PowerOn),
            "reopen" => Some(Ask::Reopen),
            "show-window" => Some(Ask::ShowWindow),
            "run" => Some(Ask::Run),
            "quit" => Some(Ask::Quit),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskRow {
    pub id: i64,
    pub kind: Ask,
    pub body: Value,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskAnswer {
    pub id: i64,
    pub ok: bool,
    pub body: Value,
    pub at: String,
}

pub struct Asks<'a>(&'a Db);

impl<'a> Asks<'a> {
    pub fn on(db: &'a Db) -> Asks<'a> {
        Asks(db)
    }

    pub fn enqueue(&self, kind: Ask, body: &Value, at: &str) -> Result<i64, Failure> {
        let encoded = serde_json::to_string(body).map_err(|why| usage(why.to_string()))?;
        self.0.write(|tx| {
            tx.exec(
                "INSERT INTO asks (kind, body, at) VALUES (?1, ?2, ?3)",
                params![kind.as_str(), encoded, at],
            )
            .map_err(broken)?;
            Ok(tx.last_insert_rowid())
        })
    }

    pub fn drain_unknown(&self) -> Result<Vec<(i64, String)>, Failure> {
        let raw_rows: Vec<(i64, String)> = self
            .0
            .rx()
            .query_map("SELECT id, kind FROM asks ORDER BY id", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .map_err(broken)?;
        let unknown: Vec<(i64, String)> = raw_rows
            .into_iter()
            .filter(|(_, kind)| Ask::parse(kind).is_none())
            .collect();
        if unknown.is_empty() {
            return Ok(unknown);
        }
        self.0.write(|tx| {
            for (id, kind) in &unknown {
                log::action(&format!("asks: ignored unknown ask #{id} ({kind})"));
                tx.exec("DELETE FROM asks WHERE id = ?1", [id])
                    .map_err(broken)?;
            }
            Ok::<_, Failure>(())
        })?;
        Ok(unknown)
    }

    pub fn list(&self) -> Result<Vec<AskRow>, Failure> {
        let _ = self.drain_unknown()?;
        let rows: Vec<(i64, String, String, String)> = self
            .0
            .rx()
            .query_map(
                "SELECT id, kind, body, at FROM asks ORDER BY id",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .map_err(broken)?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, kind_raw, body_raw, at)| {
                let kind = Ask::parse(&kind_raw)?;
                let body = serde_json::from_str(&body_raw).unwrap_or_else(|_| json!({}));
                Some(AskRow { id, kind, body, at })
            })
            .collect())
    }

    pub fn finish_ask(&self, id: i64, ok: bool, body: &Value, at: &str) -> Result<(), Failure> {
        let encoded = serde_json::to_string(body).map_err(|why| usage(why.to_string()))?;
        let ok_num = i64::from(ok);
        self.0.write(|tx| {
            let asked = tx
                .exec("DELETE FROM asks WHERE id = ?1", [id])
                .map_err(broken)?;
            if asked == 0 {
                return Ok(());
            }
            tx.exec(
                "INSERT OR REPLACE INTO ask_answers (id, ok, body, at) VALUES (?1, ?2, ?3, ?4)",
                params![id, ok_num, encoded, at],
            )
            .map_err(broken)?;
            Ok(())
        })
    }

    pub fn finish_no_answer(&self, id: i64) -> Result<(), Failure> {
        self.0.write(|tx| {
            tx.exec("DELETE FROM asks WHERE id = ?1", [id])
                .map_err(broken)?;
            Ok(())
        })
    }

    pub fn answer(&self, id: i64) -> Result<Option<AskAnswer>, Failure> {
        let row: Option<(i64, String, String)> = self
            .0
            .rx()
            .query_opt(
                "SELECT ok, body, at FROM ask_answers WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(broken)?;
        Ok(row.map(|(ok_num, body_raw, at)| AskAnswer {
            id,
            ok: ok_num != 0,
            body: serde_json::from_str(&body_raw).unwrap_or_else(|_| json!({})),
            at,
        }))
    }

    pub fn take_answer(&self, id: i64) -> Result<Option<AskAnswer>, Failure> {
        self.0.write(|tx| {
            let row: Option<(i64, String, String)> = tx
                .query_opt(
                    "SELECT ok, body, at FROM ask_answers WHERE id = ?1",
                    [id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .map_err(broken)?;
            if row.is_some() {
                tx.exec("DELETE FROM ask_answers WHERE id = ?1", [id])
                    .map_err(broken)?;
            }
            Ok(row.map(|(ok_num, body_raw, at)| AskAnswer {
                id,
                ok: ok_num != 0,
                body: serde_json::from_str(&body_raw).unwrap_or_else(|_| json!({})),
                at,
            }))
        })
    }

    pub fn wait_answer(&self, id: i64, timeout: Duration) -> Result<Option<AskAnswer>, Failure> {
        let deadline = Instant::now() + timeout;
        loop {
            if self.answer(id)?.is_some() {
                if let Some(answer) = self.take_answer(id)? {
                    return Ok(Some(answer));
                }
            }
            if Instant::now() >= deadline {
                self.give_up(id)?;
                return Ok(None);
            }
            std::thread::sleep(POLL);
        }
    }

    fn give_up(&self, id: i64) -> Result<(), Failure> {
        self.0
            .write(|tx| -> Result<(), SqlError> {
                tx.exec("DELETE FROM asks WHERE id = ?1", [id])?;
                tx.exec("DELETE FROM ask_answers WHERE id = ?1", [id])?;
                Ok(())
            })
            .map_err(broken)
    }

    pub fn drop_asks_before(&self, before: &str) -> Result<usize, Failure> {
        let dropped = self
            .0
            .write(|tx| -> Result<usize, SqlError> {
                tx.exec("DELETE FROM asks WHERE at < ?1", [before])
            })
            .map_err(broken)?;
        if dropped > 0 {
            log::action(&format!(
                "asks: dropped {dropped} ask(s) made before the app started"
            ));
        }
        Ok(dropped)
    }

    pub fn sweep_answers(&self, before: &str) -> Result<usize, Failure> {
        self.0
            .write(|tx| -> Result<usize, SqlError> {
                tx.exec("DELETE FROM ask_answers WHERE at < ?1", [before])
            })
            .map_err(broken)
    }
}

#[cfg(test)]
#[path = "tests/asks.rs"]
mod tests;
