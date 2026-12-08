use std::collections::HashMap;

use rusqlite::{params, Connection};

use crate::door::Sent;
use crate::keep::items_like;
use crate::say::{Say, SayEvent, SayMove, NOTE_SUFFIX};
use crate::store::{broken, Store};
use prw_core::config::Settings;
use prw_core::state::State;
use prw_core::table::{Registry, Who};
use prw_types::failure::Failure;

pub struct Reply {
    pub id: i64,
    pub thread: String,
    pub body: String,
    pub at: i64,
}

pub struct Standing {
    pub reply: Reply,
    pub state: Say,
    pub since: i64,
}

const STANDING: &str = "SELECT r.id, r.thread, r.body, r.at, s.state, s.since FROM replies r
     JOIN states s ON s.tbl = 'say' AND s.key = r.key || '/reply/' || r.id
     WHERE r.key = ?1 ORDER BY r.id";

pub struct Replies<'a> {
    conn: &'a Connection,
}

impl<'a> Replies<'a> {
    pub fn on(conn: &'a Connection) -> Self {
        Replies { conn }
    }

    pub fn put(
        &self,
        reg: &Registry,
        key: &str,
        thread: &str,
        body: &str,
        now: i64,
    ) -> Result<(), Failure> {
        let older = self.open_of(key, thread)?;
        let sent = Store::shared(self.conn, |tx| {
            tx.execute(
                "INSERT INTO replies (key, thread, body, at) VALUES (?1, ?2, ?3, ?4)",
                params![key, thread, body, now],
            )
            .map_err(broken)?;
            let new = Say::reply_key(key, tx.last_insert_rowid());
            let replaced = SayMove {
                event: SayEvent::Drop,
                who: Who::ANY_SESSION,
                why: "a newer reply replaced it",
            };
            let written = SayMove {
                event: SayEvent::Write,
                who: Who::ANY_SESSION,
                why: "its session wrote it",
            };
            let mut sent = Vec::new();
            for reply in &older {
                let old = Say::reply_key(key, reply.id);
                sent.extend(replaced.apply(tx, reg, &old, now)?);
            }
            sent.extend(written.apply(tx, reg, &new, now)?);
            Ok::<_, Failure>(sent)
        })?;
        sent.into_iter().try_for_each(Self::told)
    }

    fn told(sent: Sent) -> Result<(), Failure> {
        sent.told().map(drop)
    }

    pub fn drop_draft(
        &self,
        reg: &Registry,
        key: &str,
        thread: &str,
        now: i64,
    ) -> Result<bool, Failure> {
        let dropped = SayMove {
            event: SayEvent::Drop,
            who: Who::ANY_SESSION,
            why: "its session dropped it",
        };
        let mut any = false;
        for reply in self.open_of(key, thread)? {
            any |= self.move_to(reg, reply.id, &dropped, now)?;
        }
        Ok(any)
    }

    pub fn move_to(
        &self,
        reg: &Registry,
        id: i64,
        say: &SayMove,
        now: i64,
    ) -> Result<bool, Failure> {
        say.send(self.conn, reg, &self.key_of(id)?, now)
    }

    pub fn move_written(
        &self,
        reg: &Registry,
        key: &str,
        say: &SayMove,
        now: i64,
    ) -> Result<(), Failure> {
        for reply in self.written(key)? {
            self.move_to(reg, reply.id, say, now)?;
        }
        Ok(())
    }

    pub fn claim(&self, reg: &Registry, id: i64, now: i64) -> Result<bool, Failure> {
        let claimed = SayMove {
            event: SayEvent::Claim,
            who: Who::App,
            why: "one run posts it",
        };
        self.move_to(reg, id, &claimed, now)
    }

    pub fn state(&self, id: i64) -> Result<Option<Say>, Failure> {
        Say::kept(self.conn, &self.key_of(id)?)
    }

    fn key_of(&self, id: i64) -> Result<String, Failure> {
        let pr: String = self
            .conn
            .query_row("SELECT key FROM replies WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .map_err(broken)?;
        Ok(Say::reply_key(&pr, id))
    }

    fn all(&self, key: &str) -> Result<Vec<Standing>, Failure> {
        let mut query = self.conn.prepare(STANDING).map_err(broken)?;
        let rows = query
            .query_map([key], |row| {
                let reply = Reply {
                    id: row.get(0)?,
                    thread: row.get(1)?,
                    body: row.get(2)?,
                    at: row.get(3)?,
                };
                let state: String = row.get(4)?;
                let since: i64 = row.get(5)?;
                Ok(Say::parse(&state).map(|state| Standing {
                    reply,
                    state,
                    since,
                }))
            })
            .map_err(broken)?;
        rows.filter_map(Result::transpose)
            .collect::<Result<_, _>>()
            .map_err(broken)
    }

    pub fn of(&self, key: &str) -> Result<Vec<Standing>, Failure> {
        let mut all = self.all(key)?;
        let last_ended: HashMap<String, i64> = all
            .iter()
            .filter(|one| !one.state.is_open())
            .map(|one| (one.reply.thread.clone(), one.reply.id))
            .collect();
        all.retain(|one| {
            one.state.is_open() || last_ended.get(&one.reply.thread) == Some(&one.reply.id)
        });
        Ok(all)
    }

    fn open_of(&self, key: &str, thread: &str) -> Result<Vec<Reply>, Failure> {
        self.where_state(key, |one| one.reply.thread == thread && one.state.is_open())
    }

    pub fn draft(&self, key: &str, thread: &str) -> Result<Option<Reply>, Failure> {
        Ok(self.open_of(key, thread)?.pop())
    }

    pub fn last(&self, key: &str, thread: &str) -> Result<Option<Standing>, Failure> {
        Ok(self
            .all(key)?
            .into_iter()
            .rfind(|one| one.reply.thread == thread && one.state != Say::Dropped))
    }

    pub fn written(&self, key: &str) -> Result<Vec<Reply>, Failure> {
        self.where_state(key, |one| one.state == Say::Written)
    }

    pub fn due(&self, key: &str) -> Result<Vec<Reply>, Failure> {
        self.where_state(key, |one| matches!(one.state, Say::Due | Say::Unsure))
    }

    fn where_state(
        &self,
        key: &str,
        wanted: impl Fn(&Standing) -> bool,
    ) -> Result<Vec<Reply>, Failure> {
        Ok(self
            .all(key)?
            .into_iter()
            .filter(|one| wanted(one))
            .map(|one| one.reply)
            .collect())
    }

    pub fn keys_due(&self) -> Result<Vec<String>, Failure> {
        let mut query = self
            .conn
            .prepare(
                "SELECT DISTINCT r.key FROM replies r
                 JOIN states s ON s.tbl = 'say' AND s.key = r.key || '/reply/' || r.id
                 WHERE s.state IN ('due', 'unsure') ORDER BY r.key",
            )
            .map_err(broken)?;
        let rows = query.query_map([], |row| row.get(0)).map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }

    pub fn notes_due(&self) -> Result<Vec<String>, Failure> {
        let keys = self.keys_where(
            "state IN ('due', 'unsure') AND key LIKE '%' || ?1",
            NOTE_SUFFIX,
        )?;
        Ok(keys
            .iter()
            .filter_map(|key| key.strip_suffix(NOTE_SUFFIX))
            .map(String::from)
            .collect())
    }

    pub fn ended(&self, reg: &Registry, pr: &str, now: i64) -> Result<(), Failure> {
        let ended = SayMove {
            event: SayEvent::PrEnded,
            who: Who::App,
            why: "its PR ended",
        };
        let keys = self.keys_where("key LIKE ?1 ESCAPE '\\'", &items_like(pr))?;
        for key in keys {
            ended.send(self.conn, reg, &key, now)?;
        }
        Ok(())
    }

    pub fn stuck(&self, reg: &Registry, now: i64, settings: &Settings) -> Result<(), Failure> {
        let stuck = SayMove {
            event: SayEvent::Stuck,
            who: Who::App,
            why: "it was sending for over 10 minutes",
        };
        for key in self.keys_where("state = ?1", Say::Sending.id())? {
            let late = crate::door::Kept::read(self.conn, Say::TABLE, &key)?
                .is_some_and(|kept| Say::Sending.def().overdue(kept.since, now, settings));
            if late {
                stuck.send(self.conn, reg, &key, now)?;
            }
        }
        Ok(())
    }

    fn keys_where(&self, which: &str, value: &str) -> Result<Vec<String>, Failure> {
        let mut query = self
            .conn
            .prepare(&format!(
                "SELECT key FROM states WHERE tbl = 'say' AND {which} ORDER BY key"
            ))
            .map_err(broken)?;
        let rows = query.query_map([value], |row| row.get(0)).map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }
}

#[cfg(test)]
#[path = "tests/keepreply.rs"]
mod tests;
