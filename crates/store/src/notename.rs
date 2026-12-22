use crate::keep::{note_name, NOTE};
use crate::store::{SqlResult, Tx};
use prw_types::reponame::RepoName;

const ENDS_THE_PR: [char; 3] = ['/', '@', ' '];
const READ_BY_OTHER_CARDS: [&str; 2] = ["wait", "met"];

pub(crate) struct NoteName<'a> {
    pub(crate) kind: &'a str,
    pub(crate) key: &'a str,
}

impl<'a> NoteName<'a> {
    pub(crate) fn all(tx: &Tx<'_>) -> SqlResult<Vec<String>> {
        tx.query_map(
            "SELECT name FROM serve WHERE name LIKE 'note:%'",
            [],
            |row| row.get(0),
        )
    }

    pub(crate) fn read(name: &'a str) -> Option<NoteName<'a>> {
        let (kind, key) = name.strip_prefix(NOTE)?.split_once(':')?;
        Some(NoteName { kind, key })
    }

    pub(crate) fn pr(&self) -> Option<&'a str> {
        Self::pr_in(self.key)
    }

    pub(crate) fn only_pr_changed(&self) -> Option<&'a str> {
        (!READ_BY_OTHER_CARDS.contains(&self.kind)).then(|| self.pr())?
    }

    pub(crate) fn is_under(&self, pr: &str) -> bool {
        self.after(pr).is_some()
    }

    pub(crate) fn moved(&self, from: &str, to: &str) -> Option<String> {
        Some(note_name(self.kind, &self.moved_key(from, to)?))
    }

    pub(crate) fn moved_key(&self, from: &str, to: &str) -> Option<String> {
        Some(format!("{to}{}", self.after(from)?))
    }

    pub(crate) fn pr_in(key: &'a str) -> Option<&'a str> {
        let (repo, after) = key.split_once('#')?;
        let rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        if rest.len() == after.len() || repo.contains(':') || repo.parse::<RepoName>().is_err() {
            return None;
        }
        let head = &key[..key.len() - rest.len()];
        if Self::ends_the_pr(rest) {
            return Some(head);
        }
        rest.strip_prefix('-')?.parse::<i64>().ok()?;
        Some(Self::pr_of_job(head))
    }

    fn after(&self, pr: &str) -> Option<&'a str> {
        self.key
            .strip_prefix(pr)
            .filter(|rest| Self::ends_the_pr(rest))
    }

    fn ends_the_pr(rest: &str) -> bool {
        rest.is_empty() || rest.starts_with(ENDS_THE_PR)
    }

    fn pr_of_job(head: &str) -> &str {
        head.split_once('-').map_or(head, |(_job_kind, pr)| pr)
    }
}

#[cfg(test)]
#[path = "tests/notename.rs"]
mod tests;
