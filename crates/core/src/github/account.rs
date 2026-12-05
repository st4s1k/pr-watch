use crate::reach::Reach;
use crate::GithubError;

const REASON: usize = 160;

pub(super) fn brief(why: &str) -> String {
    why.chars().take(REASON).collect()
}

pub(super) fn brief_error(error: GithubError) -> GithubError {
    match error {
        GithubError::NoNode(line) => GithubError::NoNode(brief(&line)),
        GithubError::Gone(line) => GithubError::Gone(brief(&line)),
        GithubError::NotModified(line) => GithubError::NotModified(brief(&line)),
        GithubError::Gh(line) => GithubError::Gh(brief(&line)),
        other @ (GithubError::NoGh
        | GithubError::GhTimedOut
        | GithubError::Garbled { .. }
        | GithubError::NotJson
        | GithubError::Json { .. }) => other,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub why: String,
    pub reach: Reach,
}

#[cfg(test)]
#[path = "tests/account.rs"]
mod tests;
