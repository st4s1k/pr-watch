use crate::failure::{refused, Failure};
use crate::reponame::RepoName;
use crate::reporef::RepoRef;
use crate::reposlug::RepoSlug;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::str::FromStr;

#[repr(transparent)]
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct PrNumber(u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotANumber(String);

impl PrNumber {
    pub fn new(number: u64) -> PrNumber {
        PrNumber(number)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PrNumber {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.0)
    }
}

impl FromStr for PrNumber {
    type Err = NotANumber;

    fn from_str(text: &str) -> Result<PrNumber, NotANumber> {
        text.trim_start_matches('#')
            .parse()
            .map(PrNumber)
            .map_err(|_| NotANumber(text.to_string()))
    }
}

impl fmt::Display for NotANumber {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a PR number", self.0)
    }
}

impl std::error::Error for NotANumber {}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PrKey {
    repo: Option<RepoRef>,
    number: PrNumber,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAKey(String);

impl PrKey {
    pub fn new(repo: RepoName, number: PrNumber) -> PrKey {
        PrKey {
            repo: Some(RepoRef::Name(repo)),
            number,
        }
    }

    pub fn from_slug(repo: RepoSlug, number: PrNumber) -> PrKey {
        PrKey {
            repo: Some(RepoRef::Slug(repo)),
            number,
        }
    }

    pub fn of(repo: RepoRef, number: PrNumber) -> PrKey {
        PrKey {
            repo: Some(repo),
            number,
        }
    }

    pub fn empty(number: PrNumber) -> PrKey {
        PrKey { repo: None, number }
    }

    pub fn said(repo: &str, number: &str) -> Result<PrKey, Failure> {
        let number = number
            .parse()
            .map_err(|_| refused(format!("{number} is not a PR number")))?;
        let repo = repo.parse::<RepoRef>()?;
        Ok(PrKey::of(repo, number))
    }

    pub fn pressed(request: &Value) -> PrKey {
        PrKey {
            repo: request["repo"].as_str().and_then(|repo| repo.parse().ok()),
            number: PrNumber::new(request["pr"].as_u64().unwrap_or_default()),
        }
    }

    pub fn repo(&self) -> &str {
        self.repo.as_ref().map_or("", RepoRef::as_str)
    }

    pub fn repo_ref(&self) -> Option<&RepoRef> {
        self.repo.as_ref()
    }

    pub fn repo_name(&self) -> Option<RepoName> {
        self.repo.as_ref().map(RepoRef::short_name)
    }

    pub fn number(&self) -> PrNumber {
        self.number
    }

    pub fn shown(&self) -> String {
        format!("{} #{}", self.repo(), self.number)
    }

    pub fn shown_of(key: &str) -> String {
        key.parse::<PrKey>()
            .map_or_else(|_| key.to_string(), |pr| pr.shown())
    }

    pub fn parts_of(key: &str) -> (&str, PrNumber) {
        key.split_once('#')
            .and_then(|(repo, number)| Some((repo, PrNumber::new(number.parse::<u64>().ok()?))))
            .unwrap_or((key, PrNumber::default()))
    }

    pub fn number_in(key: &str, repo: &RepoName) -> Option<PrNumber> {
        let pr: PrKey = key.parse().ok()?;
        (pr.repo() == repo.as_str()).then_some(pr.number)
    }

    pub fn same_repo(one: &str, other: &str) -> bool {
        PrKey::repo_of(one).is_some_and(|repo| PrKey::repo_of(other) == Some(repo))
    }

    pub fn repo_of(key: &str) -> Option<&str> {
        key.split_once('#').map(|(repo, _)| repo)
    }
}

impl fmt::Display for PrKey {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}#{}", self.repo(), self.number)
    }
}

impl FromStr for PrKey {
    type Err = NotAKey;

    fn from_str(key: &str) -> Result<PrKey, NotAKey> {
        key.split_once('#')
            .and_then(|(repo, number)| {
                Some(PrKey::of(
                    repo.parse().ok()?,
                    PrNumber::new(number.parse::<u64>().ok()?),
                ))
            })
            .ok_or_else(|| NotAKey(key.to_string()))
    }
}

impl fmt::Display for NotAKey {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a PR (repo#number)", self.0)
    }
}

impl std::error::Error for NotAKey {}

#[cfg(test)]
#[path = "tests/prkey.rs"]
mod tests;
