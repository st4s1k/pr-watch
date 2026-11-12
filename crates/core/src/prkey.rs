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
mod tests {
    use super::*;
    use serde_json::json;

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
    fn a_press_names_its_pr_and_one_left_out_or_of_a_wrong_kind_is_no_pr() {
        assert_eq!(
            PrKey::pressed(&json!({"repo": "acme-orders", "pr": 171})),
            PrKey::new("acme-orders", 171)
        );
        for request in [
            json!({}),
            json!({"repo": 5, "pr": "171"}),
            json!({"pr": -1}),
            json!({"pr": 171.0}),
            json!([]),
        ] {
            assert_eq!(PrKey::pressed(&request), PrKey::new("", 0), "{request}");
        }
        // each field is read by itself
        assert_eq!(
            PrKey::pressed(&json!({"repo": "acme-orders", "pr": "171"})),
            PrKey::new("acme-orders", 0)
        );
    }

    #[test]
    fn the_repo_of_a_key_is_read_without_its_number() {
        assert_eq!(PrKey::repo_of("acme-orders#171"), Some("acme-orders"));
        assert_eq!(
            PrKey::repo_of("acme/acme-orders#3"),
            Some("acme/acme-orders")
        );
        assert_eq!(PrKey::repo_of("acme-orders#"), Some("acme-orders"));
        assert_eq!(PrKey::repo_of("acme-orders"), None);
    }

    #[test]
    fn a_key_text_that_is_no_key_still_reads_for_a_row() {
        assert_eq!(PrKey::parts_of("acme-orders#171"), ("acme-orders", 171));
        assert_eq!(PrKey::parts_of("acme-orders"), ("acme-orders", 0));
        assert_eq!(PrKey::parts_of("acme-orders#x"), ("acme-orders#x", 0));
    }

    #[test]
    fn keys_are_told_apart_by_repo() {
        assert_eq!(
            PrKey::number_in("acme-orders#171", "acme-orders"),
            Some(171)
        );
        assert_eq!(PrKey::number_in("acme-orders#171", "orders"), None);
        assert_eq!(PrKey::number_in("acme-orders", "acme-orders"), None);
        assert!(PrKey::same_repo("acme-orders#171", "acme-orders#3"));
        assert!(!PrKey::same_repo("acme-orders#171", "acme-web#171"));
        assert!(!PrKey::same_repo("acme-orders", "acme-orders"));
    }

    #[test]
    fn a_key_is_shown_with_a_space_before_its_number() {
        assert_eq!(PrKey::new("acme-orders", 171).shown(), "acme-orders #171");
        assert_eq!(PrKey::shown_of("acme-orders#171"), "acme-orders #171");
        assert_eq!(PrKey::shown_of("SHOP-12"), "SHOP-12");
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
