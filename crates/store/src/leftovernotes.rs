use std::collections::HashSet;

use crate::store::{SqlResult, Tx};
use prw_types::reponame::RepoName;

const NOTES: &str = "SELECT name FROM serve WHERE name LIKE 'note:%'";
const KEPT_PRS: &str = "SELECT key FROM states WHERE tbl IN ('pr', 'pass')
     UNION SELECT key FROM pictures WHERE tbl = 'pr'
     UNION SELECT pr FROM sessions WHERE state != 'ended' OR began >= ?1";

#[derive(Default)]
pub(crate) struct LeftoverNotes {
    names: Vec<String>,
    prs: HashSet<String>,
}

impl LeftoverNotes {
    pub(crate) fn delete(tx: &Tx<'_>, cutoff: i64) -> SqlResult<LeftoverNotes> {
        let left = Self::find(tx, cutoff)?;
        for name in &left.names {
            tx.exec("DELETE FROM serve WHERE name = ?1", [name])?;
        }
        Ok(left)
    }

    fn find(tx: &Tx<'_>, cutoff: i64) -> SqlResult<LeftoverNotes> {
        let rx = tx.rx();
        let kept: HashSet<String> = rx
            .query_map(KEPT_PRS, [cutoff], |row| row.get(0))?
            .into_iter()
            .collect();
        let mut left = LeftoverNotes::default();
        for name in rx.query_map(NOTES, [], |row| row.get::<_, String>(0))? {
            if let Some(pr) = Self::pr_of(&name).filter(|pr| !kept.contains(*pr)) {
                left.prs.insert(pr.to_string());
                left.names.push(name);
            }
        }
        Ok(left)
    }

    fn pr_of(name: &str) -> Option<&str> {
        let (_kind, key) = name.strip_prefix("note:")?.split_once(':')?;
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
        (!self.names.is_empty()).then(|| {
            format!(
                "{} notes of {} forgotten PRs deleted",
                self.names.len(),
                self.prs.len()
            )
        })
    }
}
