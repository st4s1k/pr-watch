//! What the check tells as it goes, so its steps move while it runs: the read ended, the cards ended, the act ended.
use crate::acts::Said;
use crate::repo::Call;

/// One repo's read: when it ran (wall milliseconds), how it came out and its gh calls.
pub struct RepoRead {
    pub name: String,
    pub start: i64,
    pub end: i64,
    pub error: Option<String>,
    pub prs: usize,
    pub calls: Vec<Call>,
}

/// A step of the check ended.
pub enum Progress<'a> {
    /// GitHub is read, every repo.
    Read { repos: &'a [RepoRead] },
    /// The cards are written.
    Cards { cards: usize },
    /// The switches acted: one line each.
    Act { lines: Vec<Said> },
}
