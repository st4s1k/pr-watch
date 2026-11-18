//! A PR's reviews on GitHub: its facts, a review posted, edited or dismissed, what a review of ours stands as, and how
//! one head stands to another.

/// A PR as GitHub says it is now.
pub struct Facts {
    pub open: bool,
    pub head: String,
    pub author: String,
    pub base: String,
    pub default_branch: String,
}

impl Facts {
    /// Whether the PR goes into the repo's default branch; an answer without the default branch counts as yes.
    pub fn to_default(&self) -> bool {
        self.default_branch.is_empty() || self.base == self.default_branch
    }
}

/// An inline comment of a review: where, and its text.
pub struct Inline {
    pub path: String,
    pub line: u64,
    pub body: String,
}

/// What GitHub shows of a review of ours now.
#[derive(Debug, PartialEq, Eq)]
pub enum Standing {
    Active,
    Dismissed,
    Gone,
}

/// A refusal that says the review is dismissed already: what was asked is done.
pub(super) const ALREADY: &str = "dismissed pull request review";

pub(super) const NODES: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 100) { nodes { id databaseId state isMinimized body author { login } } } comments(last: 100) { nodes { id databaseId isMinimized body author { login } } } } } }";
