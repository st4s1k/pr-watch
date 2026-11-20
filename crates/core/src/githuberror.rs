//! What a GitHub read or write could not do.
use crate::process::Failed;

/// What a GitHub read or write could not do.
#[derive(Debug, thiserror::Error)]
pub enum GithubError {
    #[error("gh is not installed: PR Watch reads GitHub through it")]
    NoGh,
    #[error("gh did not answer in time")]
    GhTimedOut,
    /// GitHub has no such node: a thread or comment deleted since.
    #[error("{0}")]
    NoNode(String),
    /// GitHub answered 404: what was asked for is not there.
    #[error("{0}")]
    Gone(String),
    /// GitHub answered 304: nothing changed since the last look.
    #[error("{0}")]
    NotModified(String),
    /// Any other line gh printed.
    #[error("{0}")]
    Gh(String),
    /// GitHub's answer is not the JSON it should be: what was read, and why not.
    #[error("{what}: {why}")]
    Garbled {
        what: String,
        #[source]
        why: serde_json::Error,
    },
    #[error("GitHub's answer is not JSON")]
    NotJson,
    #[error("{step}: {why}")]
    Json {
        step: &'static str,
        why: serde_json::Error,
    },
}

impl GithubError {
    /// What a failed gh call is, sorted for the callers that act on it.
    pub(crate) fn from_gh(failed: Failed) -> GithubError {
        match failed {
            Failed::TimedOut => GithubError::GhTimedOut,
            Failed::Said(line) => GithubError::from_line(line),
        }
    }

    /// What one line gh printed (or the time-out's words) is, sorted for the callers that act on it. A read and a
    /// write sort alike.
    pub(crate) fn from_line(line: String) -> GithubError {
        if line == GithubError::GhTimedOut.to_string() {
            GithubError::GhTimedOut
        } else if line.contains("Could not resolve to a node") {
            GithubError::NoNode(line)
        } else if says_gone(&line) {
            GithubError::Gone(line)
        } else if line.contains("304") {
            GithubError::NotModified(line)
        } else {
            GithubError::Gh(line)
        }
    }
}

/// A refusal that says what was asked for is not there (404).
pub(crate) fn says_gone(line: &str) -> bool {
    line.contains("404") || line.contains("Not Found")
}
