//! A PR's key, `<repo>#<number>` (or `<owner>/<repo>#<number>`): the one parse and the one build of it.

use crate::wire::{refused, Failure};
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

    pub fn repo(&self) -> &str {
        &self.repo
    }

    pub fn number(&self) -> u64 {
        self.number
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
mod tests {
    use super::*;

    #[test]
    fn a_key_parses_and_builds_back_the_same() {
        for key in ["acme-orders#171", "acme/acme-orders#3"] {
            let pr: PrKey = key.parse().unwrap();
            assert_eq!(pr.to_string(), key);
        }
        let pr: PrKey = "acme-orders#171".parse().unwrap();
        assert_eq!((pr.repo(), pr.number()), ("acme-orders", 171));
        assert_eq!(PrKey::new("acme-orders", 171), pr);
    }

    #[test]
    fn a_bad_key_is_one_refusal_naming_it() {
        for key in ["acme-orders", "acme-orders#", "acme-orders#x", "#5x"] {
            let bad = key.parse::<PrKey>().unwrap_err();
            assert_eq!(bad.to_string(), format!("{key} is not a PR (repo#number)"));
            assert_eq!(Failure::from(bad).code, 1);
        }
    }
}
