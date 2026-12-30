use prw_core::session::Kind;
use prw_store::store::{params, Db};
use prw_types::{clock, ConversationId, SessionId};

use super::{Line, Record, FRESH_RUN};
use crate::debt::Debt;
use crate::worked::Worked;
use crate::{Error, Session};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Restarted {
    Claimed,
    RunsAlready,
}

#[derive(Default)]
pub struct Change<'a> {
    pub state: Option<Session>,
    pub event: &'a str,
    pub now: Option<&'a str>,
    pub tool: Option<&'a str>,
    pub restarted: Option<bool>,
    pub heard: bool,
}

impl Record {
    pub fn set_state(conn: &mut Db, id: &SessionId, state: Session) -> Result<(), Error> {
        conn.write(|tx| {
            if state == Session::Ended {
                Debt::begin(tx, id, clock::now())?;
            }
            tx.exec(
                "UPDATE sessions SET state = ?2 WHERE id = ?1",
                params![id, state.id()],
            )?;
            Ok(())
        })
    }

    pub fn end_as(conn: &mut Db, id: &SessionId, why: &str) -> Result<(), Error> {
        conn.write(|tx| {
            Debt::begin(tx, id, clock::now())?;
            tx.exec(
                "UPDATE sessions SET state = 'ended', ended_why = ?2 WHERE id = ?1",
                params![id, why],
            )?;
            Ok(())
        })
    }

    pub fn remove(conn: &mut Db, id: &SessionId) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec("DELETE FROM sessions WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    pub fn change(conn: &mut Db, id: &SessionId, change: &Change, at: i64) -> Result<(), Error> {
        conn.write(|tx| {
            if change.state == Some(Session::Ended) {
                Debt::begin(tx, id, at)?;
            }
            tx.exec(
                "UPDATE sessions SET state = COALESCE(?2, state), event = ?3, event_at = ?4, now = COALESCE(?5, now),
                     tool = COALESCE(?6, tool), tool_at = IIF(?6 IS NULL, tool_at, ?4),
                     restarted = COALESCE(?7, restarted), first_prompt = IIF(?8, '', first_prompt) WHERE id = ?1 AND state != 'ended'",
                params![
                    id,
                    change.state.map(Session::id),
                    change.event,
                    at,
                    change.now,
                    change.tool,
                    change.restarted,
                    change.heard
                ],
            )?;
            Ok(())
        })
    }

    pub fn retarget(
        conn: &mut Db,
        id: &SessionId,
        kind: Kind,
        folder: &str,
        conversation: Option<&ConversationId>,
    ) -> Result<(), Error> {
        let claude = conversation.map_or("", ConversationId::as_str);
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET kind = ?2, job = ?2, folder = ?3, claude = ?4, restarted = 0 WHERE id = ?1",
                params![id, kind, folder, claude],
            )?;
            Ok(())
        })
    }

    pub fn rename(conn: &mut Db, id: &SessionId, new: &SessionId) -> Result<(), Error> {
        conn.write(|tx| {
            if id != new && Self::is_kept(tx, new)? {
                return Err(Error::Stored(format!(
                    "a session named {new} is kept already"
                )));
            }
            let (old_by, new_by) = (format!("session:{id}"), format!("session:{new}"));
            tx.exec(
                "UPDATE sessions SET id = ?2 WHERE id = ?1",
                params![id, new],
            )?;
            for table in ["states", "moves"] {
                tx.exec(
                    &format!("UPDATE {table} SET \"by\" = ?2 WHERE \"by\" = ?1"),
                    params![old_by, new_by],
                )?;
            }
            for table in ["chats", "chat_asks"] {
                tx.exec(
                    &format!("UPDATE {table} SET session = ?2 WHERE session = ?1"),
                    params![id, new],
                )?;
            }
            Debt::carry(tx, id, new)?;
            Worked::carry_marks(tx, id, new)?;
            Ok(())
        })
    }

    pub fn relabel(conn: &mut Db, id: &SessionId, kind: Kind) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET kind = ?2, job = ?2 WHERE id = ?1",
                params![id, kind],
            )?;
            Ok(())
        })
    }

    pub fn set_restarted(conn: &mut Db, id: &SessionId, spent: bool) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET restarted = ?2 WHERE id = ?1",
                params![id, spent],
            )?;
            Ok(())
        })
    }

    pub fn set_first(conn: &mut Db, id: &SessionId, text: &str) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET first_prompt = ?2, event = '', event_at = 0 WHERE id = ?1",
                params![id, text],
            )?;
            Ok(())
        })
    }

    pub(crate) fn take_first(conn: &mut Db, id: &SessionId, text: &str) -> Result<bool, Error> {
        conn.write(|tx| {
            let kept = tx.exec(
                "UPDATE sessions SET first_prompt = ?2 WHERE id = ?1 AND first_prompt = '' AND event_at = 0",
                params![id, text],
            )?;
            Ok(kept == 1)
        })
    }

    pub fn restart(conn: &mut Db, id: &SessionId, began: i64) -> Result<Restarted, Error> {
        conn.write(|tx| {
            let rows = tx.exec(
                &format!(
                    "UPDATE sessions SET state = 'starting', host = id, began = ?2, {FRESH_RUN}
                     WHERE id = ?1 AND state = 'ended'"
                ),
                params![id, began],
            )?;
            Ok(if rows > 0 {
                Restarted::Claimed
            } else {
                Restarted::RunsAlready
            })
        })
    }

    pub fn set_line(conn: &mut Db, id: &SessionId, line: &Line) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET doing = ?2, waits = ?3, waits_on = ?4, line_at = ?5 WHERE id = ?1",
                params![id, line.doing, line.waits, line.on, line.at],
            )?;
            Ok(())
        })
    }
}
