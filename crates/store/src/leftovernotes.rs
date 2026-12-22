use std::collections::HashSet;

use crate::keep::{OWED_TIME, SESSION_ENDED_AT};
use crate::notename::NoteName;
use crate::store::{Params, SqlResult, Tx};

const KEPT_PRS: &str = "SELECT key FROM states WHERE tbl IN ('pr', 'pass')
     UNION SELECT key FROM pictures WHERE tbl = 'pr'
     UNION SELECT pr FROM sessions WHERE state != 'ended' OR began >= ?1";
const KEPT_JOBS: &str = "SELECT owner_job FROM states";

#[derive(Default)]
struct Forgotten {
    names: Vec<String>,
    owners: HashSet<String>,
}

impl Forgotten {
    fn add(&mut self, name: &str, owner: &str) {
        self.names.push(name.to_string());
        self.owners.insert(owner.to_string());
    }

    fn part(&self, owners: &str) -> Option<String> {
        (!self.names.is_empty()).then(|| {
            format!(
                "{} notes of {} {owners}",
                self.names.len(),
                self.owners.len()
            )
        })
    }
}

#[derive(Default)]
pub(crate) struct LeftoverNotes {
    prs: Forgotten,
    sessions: Forgotten,
}

impl LeftoverNotes {
    pub(crate) fn delete(tx: &Tx<'_>, cutoff: i64) -> SqlResult<LeftoverNotes> {
        let left = Self::find(tx, cutoff)?;
        for name in left.prs.names.iter().chain(&left.sessions.names) {
            tx.exec("DELETE FROM serve WHERE name = ?1", [name])?;
        }
        Ok(left)
    }

    fn find(tx: &Tx<'_>, cutoff: i64) -> SqlResult<LeftoverNotes> {
        let kept_prs = Self::keys(tx, KEPT_PRS, [cutoff])?;
        let kept_jobs = Self::keys(tx, KEPT_JOBS, [])?;
        let ended_sessions = Self::keys(
            tx,
            &format!(
                "SELECT id FROM sessions
                 WHERE state = 'ended' AND kind != 'chat' AND {SESSION_ENDED_AT} < ?1"
            ),
            [cutoff],
        )?;
        let mut left = LeftoverNotes::default();
        for name in NoteName::all(tx)? {
            let Some(note) = NoteName::read(&name) else {
                continue;
            };
            let forgotten = |pr: &&str| !kept_prs.contains(*pr) && !kept_jobs.contains(note.key);
            if let Some(pr) = note.pr().filter(forgotten) {
                left.prs.add(&name, pr);
            } else if let Some(session) = Self::session_of(&note, &ended_sessions) {
                left.sessions.add(&name, session);
            }
        }
        Ok(left)
    }

    fn keys(tx: &Tx<'_>, sql: &str, params: impl Params) -> SqlResult<HashSet<String>> {
        let found = tx.rx().query_map(sql, params, |row| row.get(0))?;
        Ok(found.into_iter().collect())
    }

    fn session_of<'a>(note: &NoteName<'a>, ended: &HashSet<String>) -> Option<&'a str> {
        let id = note.key.split_once('/').map_or(note.key, |(id, _)| id);
        (note.kind != OWED_TIME && ended.contains(id)).then_some(id)
    }

    pub(crate) fn line(&self) -> Option<String> {
        let parts: Vec<String> = [
            self.prs.part("forgotten PRs"),
            self.sessions.part("ended sessions"),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!parts.is_empty()).then(|| format!("{} deleted", parts.join(", ")))
    }
}
