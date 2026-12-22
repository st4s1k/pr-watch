use std::collections::HashSet;

use crate::keep::{OWED_TIME, SESSION_ENDED_AT};
use crate::store::{SqlResult, Tx};
use prw_types::reponame::RepoName;

const NOTES: &str = "SELECT name FROM serve WHERE name LIKE 'note:%'";
const KEPT_PRS: &str = "SELECT key FROM states WHERE tbl IN ('pr', 'pass')
     UNION SELECT key FROM pictures WHERE tbl = 'pr'
     UNION SELECT pr FROM sessions WHERE state != 'ended' OR began >= ?1";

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
        let kept_prs = Self::keys(tx, KEPT_PRS, cutoff)?;
        let ended_sessions = Self::keys(
            tx,
            &format!(
                "SELECT id FROM sessions
                 WHERE state = 'ended' AND kind != 'chat' AND {SESSION_ENDED_AT} < ?1"
            ),
            cutoff,
        )?;
        let mut left = LeftoverNotes::default();
        for name in tx
            .rx()
            .query_map(NOTES, [], |row| row.get::<_, String>(0))?
        {
            let Some((kind, key)) = Self::kind_and_key(&name) else {
                continue;
            };
            if let Some(pr) = Self::pr_of(key).filter(|pr| !kept_prs.contains(*pr)) {
                left.prs.add(&name, pr);
            } else if let Some(session) = Self::session_of(kind, key, &ended_sessions) {
                left.sessions.add(&name, session);
            }
        }
        Ok(left)
    }

    fn keys(tx: &Tx<'_>, sql: &str, cutoff: i64) -> SqlResult<HashSet<String>> {
        let found = tx.rx().query_map(sql, [cutoff], |row| row.get(0))?;
        Ok(found.into_iter().collect())
    }

    fn kind_and_key(name: &str) -> Option<(&str, &str)> {
        name.strip_prefix("note:")?.split_once(':')
    }

    fn session_of<'a>(kind: &str, key: &'a str, ended: &HashSet<String>) -> Option<&'a str> {
        let id = key.split_once('/').map_or(key, |(id, _)| id);
        (kind != OWED_TIME && ended.contains(id)).then_some(id)
    }

    fn pr_of(key: &str) -> Option<&str> {
        let (repo, after) = key.split_once('#')?;
        let rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        if rest.len() == after.len() || repo.contains(':') || repo.parse::<RepoName>().is_err() {
            return None;
        }
        let head = &key[..key.len() - rest.len()];
        match rest.strip_prefix('-') {
            Some(version) => version
                .parse::<i64>()
                .is_ok()
                .then(|| Self::pr_of_job(head)),
            None => (rest.is_empty() || rest.starts_with(['/', '@', ' '])).then_some(head),
        }
    }

    fn pr_of_job(head: &str) -> &str {
        head.split_once('-').map_or(head, |(_job_kind, pr)| pr)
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
