//! A PR's key, `<repo>#<number>` (or `<owner>/<repo>#<number>`): the one parse and the one build of it.

use crate::wire::{refused, Failure};
use serde_json::Value;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PrKey {
    repo: String,
    number: u64,
}

/// A word that is not `repo#number`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAKey(String);

impl PrKey {
    pub fn new(repo: impl Into<String>, number: u64) -> PrKey {
        PrKey {
            repo: repo.into(),
            number,
        }
    }

    /// The PR two arguments of a word name, `<repo> <number>`, the number with or without its `#`.
    pub fn said(repo: &str, number: &str) -> Result<PrKey, Failure> {
        number
            .trim_start_matches('#')
            .parse()
            .map(|number| PrKey::new(repo, number))
            .map_err(|_| refused(format!("{number} is not a PR number")))
    }

    /// The PR a press of the page names, `{"repo", "pr"}`. One left out is repo "" and number 0: its owner says it
    /// is not yours.
    pub fn pressed(request: &Value) -> PrKey {
        PrKey::new(
            request["repo"].as_str().unwrap_or_default(),
            request["pr"].as_u64().unwrap_or_default(),
        )
    }

    pub fn repo(&self) -> &str {
        &self.repo
    }

    pub fn number(&self) -> u64 {
        self.number
    }

    /// `<repo> #<number>`, as a line for a person names the PR.
    pub fn shown(&self) -> String {
        format!("{} #{}", self.repo, self.number)
    }

    /// A key's text as a line for a person names it, `<repo> #<number>`: the text as it is when it is no key.
    pub fn shown_of(key: &str) -> String {
        key.parse::<PrKey>()
            .map_or_else(|_| key.to_string(), |pr| pr.shown())
    }

    /// The repo and number of a key's text, for a row that is shown whatever it holds: the whole text and 0 when it
    /// is no key.
    pub fn parts_of(key: &str) -> (&str, u64) {
        key.split_once('#')
            .and_then(|(repo, number)| Some((repo, number.parse().ok()?)))
            .unwrap_or((key, 0))
    }

    /// The number of a key's text when it is a PR of `repo`.
    pub fn number_in(key: &str, repo: &str) -> Option<u64> {
        let pr: PrKey = key.parse().ok()?;
        (pr.repo == repo).then_some(pr.number)
    }

    /// Whether two keys' texts name PRs of one repo; a text with no `#` is of no repo.
    pub fn same_repo(one: &str, other: &str) -> bool {
        PrKey::repo_of(one).is_some_and(|repo| PrKey::repo_of(other) == Some(repo))
    }

    /// The repo a key's text names, read without its number, to group rows by repo: none when the text has no `#`.
    pub fn repo_of(key: &str) -> Option<&str> {
        key.split_once('#').map(|(repo, _)| repo)
    }
}

impl fmt::Display for PrKey {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}#{}", self.repo, self.number)
    }
}

impl FromStr for PrKey {
    type Err = NotAKey;

    fn from_str(key: &str) -> Result<PrKey, NotAKey> {
        key.split_once('#')
            .and_then(|(repo, number)| Some(PrKey::new(repo, number.parse().ok()?)))
            .ok_or_else(|| NotAKey(key.to_string()))
    }
}

impl fmt::Display for NotAKey {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a PR (repo#number)", self.0)
    }
}

impl std::error::Error for NotAKey {}

impl From<NotAKey> for Failure {
    fn from(bad: NotAKey) -> Failure {
        refused(bad.to_string())
    }
}

#[cfg(test)]
#[path = "tests/prkey.rs"]
mod tests;
