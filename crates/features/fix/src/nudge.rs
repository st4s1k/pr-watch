use prw_core::sessions::Sessions;
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;

use crate::rules::holder::{HolderRule, NudgeSnap};
use crate::tell::{Tell, TOLD, TOLD_AT};
use crate::Error;

const AFTER: i64 = 10 * 60;
pub(crate) const NUDGED: &str = "nudged";

pub(crate) struct Nudge;

impl Nudge {
    fn read(conn: &Db, key: &str, id: &str) -> bool {
        keep::Keep::on(conn)
            .note_get("read", &format!("{key}/{id}"))
            .is_ok_and(|at| at.is_some())
    }

    pub fn when(conn: &Db, key: &str, id: &str, told: i64) -> Option<i64> {
        let kept = keep::Keep::on(conn)
            .note_get(NUDGED, &format!("{key}/{id}"))
            .ok()??;
        let (at, reminded) = kept.split_once(':')?;
        (at.parse::<i64>().ok()? == told)
            .then(|| reminded.parse().ok())
            .flatten()
    }

    pub fn run(
        conn: &mut Db,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        now: i64,
        key: &str,
        session: &Record,
        open: &str,
    ) -> Result<(), Error> {
        let note = format!("{}/{key}", session.id);
        let get = |kind: &str| keep::Keep::on(conn).note_get(kind, &note).ok().flatten();
        let told_at = get(TOLD_AT).and_then(|at| at.parse::<i64>().ok());
        let heard = get(TOLD).unwrap_or_default();
        let due_ids: Vec<String> = told_at
            .map(|told| {
                open.split(',')
                    .filter(|id| !id.is_empty() && heard.split(',').any(|one| one == *id))
                    .filter(|id| {
                        !Self::read(conn, key, id) && Self::when(conn, key, id, told).is_none()
                    })
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let suffix =
            " Answer now, one command each: `ticket-workflow ack`, or `ticket-workflow settled <repo> <pr> <id> <outcome>` (fixed, no-code, no-change, not-mine).";
        let Some((decision, text)) = HolderRule::decide_nudge(
            &NudgeSnap {
                key: key.into(),
                for_person: session.line.for_a_person(),
                stopped: Tell::of(session.id.as_str(), key).stopped(conn)?,
                told_at,
                due_ids,
                now,
                after: AFTER,
            },
            suffix,
        ) else {
            return Ok(());
        };
        if Sender::new(state_dir, sessions).send(session, &text)? != Sent::Typed {
            return Ok(());
        }
        for change in decision.changes {
            if let prw_store::decision::Change::NoteText { kind, key, value } = change {
                keep::Keep::on(conn).note_put(kind, &key, &value)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/nudge.rs"]
mod tests;
