//! The replies table: what a session wrote to a teammate's thread, kept until the push carries the fixes it tells
//! about and the reply is posted.
use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::store::broken;
use crate::wire::Failure;

/// A reply a session wrote to a teammate's thread, posted after the push.
pub struct Reply {
    pub id: i64,
    pub thread: String,
    pub body: String,
    /// When the session wrote it: a comment after this one was not seen by the session.
    pub at: i64,
}

/// The values of a reply's status column; `Standing` names them.
const WRITTEN: i64 = 0;
const DUE: i64 = 1;
pub(crate) const POSTED: i64 = 2;

/// Where a reply stands on its way up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    /// Waits for the push of the fixes it tells about.
    Written,
    /// Posts at the next check.
    Due,
    Posted,
}

/// The replies table of one connection.
pub struct Replies<'a> {
    conn: &'a Connection,
}

impl<'a> Replies<'a> {
    pub fn on(conn: &'a Connection) -> Self {
        Replies { conn }
    }

    /// A reply written for a thread; the thread's draft that is not posted yet is replaced.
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

    /// The draft of a thread taken back: true when there was one. A reply that is posted stays.
    pub fn drop_draft(&self, key: &str, thread: &str) -> Result<bool, Failure> {
        self.conn
            .execute(
                "DELETE FROM replies WHERE key = ?1 AND thread = ?2 AND status != ?3",
                params![key, thread, POSTED],
            )
            .map(|gone| gone > 0)
            .map_err(broken)
    }

    /// The draft of a thread that is not posted yet, written or due.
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

    /// The last reply written for a thread: its words and whether it is posted.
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

    /// The push carried the fixes: every reply written so far is due.
    pub fn all_due(&self, key: &str) -> Result<(), Failure> {
        self.conn
            .execute(
                "UPDATE replies SET status = ?2 WHERE key = ?1 AND status = ?3",
                params![key, DUE, WRITTEN],
            )
            .map(|_| ())
            .map_err(broken)
    }

    /// One written reply is due now, with no push to wait for.
    pub fn due_now(&self, id: i64) -> Result<(), Failure> {
        self.conn
            .execute(
                "UPDATE replies SET status = ?2 WHERE id = ?1 AND status = ?3",
                params![id, DUE, WRITTEN],
            )
            .map(|_| ())
            .map_err(broken)
    }

    /// Every reply kept for a PR in the order written, with where it stands; of the posted ones only a thread's last.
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

    /// The replies of a PR written and waiting for a push, in the order they were written.
    pub fn written(&self, key: &str) -> Result<Vec<Reply>, Failure> {
        self.in_status(key, WRITTEN)
    }

    /// The push was lost: the replies written told about fixes that were not pushed.
    pub fn drop_written(&self, key: &str) -> Result<(), Failure> {
        self.conn
            .execute(
                "DELETE FROM replies WHERE key = ?1 AND status = ?2",
                params![key, WRITTEN],
            )
            .map(|_| ())
            .map_err(broken)
    }

    /// A PR ended: its replies that never went up are gone.
    pub fn drop_unposted(&self, key: &str) -> Result<(), Failure> {
        self.conn
            .execute(
                "DELETE FROM replies WHERE key = ?1 AND status != ?2",
                params![key, POSTED],
            )
            .map(|_| ())
            .map_err(broken)
    }

    /// The replies of a PR due and not posted yet, in the order they were written.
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

    pub fn posted(&self, id: i64) -> Result<(), Failure> {
        self.conn
            .execute(
                "UPDATE replies SET status = ?2 WHERE id = ?1",
                params![id, POSTED],
            )
            .map(|_| ())
            .map_err(broken)
    }

    /// The keys with a reply due.
    pub fn keys_due(&self) -> Result<Vec<String>, Failure> {
        let mut query = self
            .conn
            .prepare("SELECT DISTINCT key FROM replies WHERE status = ?1 ORDER BY key")
            .map_err(broken)?;
        let rows = query.query_map([DUE], |row| row.get(0)).map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }
}
