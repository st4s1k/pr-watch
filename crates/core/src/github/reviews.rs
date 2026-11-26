pub struct Facts {
    pub open: bool,
    pub head: String,
    pub author: String,
    pub base: String,
    pub default_branch: String,
}

impl Facts {
    pub fn to_default(&self) -> bool {
        self.default_branch.is_empty() || self.base == self.default_branch
    }
}

pub struct Inline {
    pub path: String,
    pub line: u64,
    pub body: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Standing {
    Active,
    Dismissed,
    Gone,
}

pub(super) const ALREADY: &str = "dismissed pull request review";

pub(super) const NODES: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 100) { nodes { id databaseId state isMinimized body author { login } } } comments(last: 100) { nodes { id databaseId isMinimized body author { login } } } } } }";
