use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::keep::Keep;
use crate::store::broken;
use prw_types::failure::Failure;

pub struct Reply {
    pub id: i64,
    pub thread: String,
    pub body: String,
    pub at: i64,
}

const WRITTEN: i64 = 0;
const DUE: i64 = 1;
pub(crate) const POSTED: i64 = 2;

const CLAIM: &str = "reply-claim";
const CLAIM_LASTS: i64 = 600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    Written,
    Due,
    Posted,
}

pub struct Replies<'a> {
    conn: &'a Connection,
}

impl<'a> Replies<'a> {
    pub fn on(conn: &'a Connection) -> Self {
        Replies { conn }
    }

    pub fn put(&self, key: &str, thread: &str, body: &str, now: i64) -> Result<(), Failure> {
        let tx = Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate)
            .map_err(broken)?;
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

    pub fn drop_draft(&self, key: &str, thread: &str) -> Result<bool, Failure> {
        self.conn
            .execute(
                "DELETE FROM replies WHERE key = ?1 AND thread = ?2 AND status != ?3",
                params![key, thread, POSTED],
            )
            .map(|gone| gone > 0)
            .map_err(broken)
    }

    pub fn draft(&self, key: &str, thread: &str) -> Result<Option<Reply>, Failure> {
        self.conn
            .query_row(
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

    pub fn last(&self, key: &str, thread: &str) -> Result<Option<(String, bool)>, Failure> {
        self.conn
            .query_row(
                "SELECT body, status FROM replies WHERE key = ?1 AND thread = ?2 ORDER BY id DESC",
                params![key, thread],
                |row| Ok((row.get(0)?, row.get::<_, i64>(1)? == POSTED)),
            )
            .optional()
            .map_err(broken)
    }

    pub fn all_due(&self, key: &str) -> Result<(), Failure> {
        self.conn
            .execute(
                "UPDATE replies SET status = ?2 WHERE key = ?1 AND status = ?3",
                params![key, DUE, WRITTEN],
            )
            .map(|_| ())
            .map_err(broken)
    }

    pub fn due_now(&self, id: i64) -> Result<(), Failure> {
        self.conn
            .execute(
                "UPDATE replies SET status = ?2 WHERE id = ?1 AND status = ?3",
                params![id, DUE, WRITTEN],
            )
            .map(|_| ())
            .map_err(broken)
    }

    pub fn of(&self, key: &str) -> Result<Vec<(Reply, Standing)>, Failure> {
        let mut query = self
            .conn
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
        let last_posted: HashMap<String, i64> = all
            .iter()
            .filter(|(_, standing)| *standing == Standing::Posted)
            .map(|(reply, _)| (reply.thread.clone(), reply.id))
            .collect();
        all.retain(|(reply, standing)| {
            *standing != Standing::Posted || last_posted.get(&reply.thread) == Some(&reply.id)
        });
        Ok(all)
    }

    pub fn written(&self, key: &str) -> Result<Vec<Reply>, Failure> {
        self.in_status(key, WRITTEN)
    }

    pub fn drop_written(&self, key: &str) -> Result<(), Failure> {
        self.conn
            .execute(
                "DELETE FROM replies WHERE key = ?1 AND status = ?2",
                params![key, WRITTEN],
            )
            .map(|_| ())
            .map_err(broken)
    }

    pub fn drop_unposted(&self, key: &str) -> Result<(), Failure> {
        self.conn
            .execute(
                "DELETE FROM replies WHERE key = ?1 AND status != ?2",
                params![key, POSTED],
            )
            .map(|_| ())
            .map_err(broken)
    }

    pub fn due(&self, key: &str) -> Result<Vec<Reply>, Failure> {
        self.in_status(key, DUE)
    }

    fn in_status(&self, key: &str, status: i64) -> Result<Vec<Reply>, Failure> {
        let mut query = self
            .conn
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

    pub fn claim(&self, key: &str, thread: &str, id: i64, now: i64) -> Result<bool, Failure> {
        let at = format!("{key}/{thread}");
        if !Keep::on(self.conn).note_lease(CLAIM, &at, now, CLAIM_LASTS)? {
            return Ok(false);
        }
        let unposted = self.draft(key, thread)?.is_some_and(|draft| draft.id == id);
        if !unposted {
            self.release(key, thread)?;
        }
        Ok(unposted)
    }

    pub fn release(&self, key: &str, thread: &str) -> Result<(), Failure> {
        Keep::on(self.conn).note_del(CLAIM, &format!("{key}/{thread}"))
    }

    pub fn posted(&self, id: i64) -> Result<(), Failure> {
        self.conn
            .execute(
                "UPDATE replies SET status = ?2 WHERE id = ?1",
                params![id, POSTED],
            )
            .map(|_| ())
            .map_err(broken)
    }

    pub fn keys_due(&self) -> Result<Vec<String>, Failure> {
        let mut query = self
            .conn
            .prepare("SELECT DISTINCT key FROM replies WHERE status = ?1 ORDER BY key")
            .map_err(broken)?;
        let rows = query.query_map([DUE], |row| row.get(0)).map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }
}

#[cfg(test)]
#[path = "tests/keepreply.rs"]
mod tests;
