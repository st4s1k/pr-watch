//! What the core could not do. The pattern is the one of `crates/features/firstrun/src/error.rs`: one `Error` enum, a
//! variant for each error a caller acts on, the words people read today in each message (a test holds them).
use crate::process::Failed;

/// What the core could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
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
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    /// GitHub's answer is not the JSON it should be: what was read, and why not.
    #[error("{what}: {why}")]
    Garbled {
        what: String,
        #[source]
        why: serde_json::Error,
    },
    #[error("GitHub's answer is not JSON")]
    NotJson,
}

impl Error {
    /// What a failed gh call is, sorted for the callers that act on it.
    pub(crate) fn from_gh(failed: Failed) -> Error {
        match failed {
            Failed::TimedOut => Error::GhTimedOut,
            Failed::Said(line) => Error::from_line(line),
        }
    }

    /// What one line gh printed (or the time-out's words) is, sorted for the callers that act on it. A read and a
    /// write sort alike.
    pub(crate) fn from_line(line: String) -> Error {
        if line == Error::GhTimedOut.to_string() {
            Error::GhTimedOut
        } else if line.contains("Could not resolve to a node") {
            Error::NoNode(line)
        } else if says_gone(&line) {
            Error::Gone(line)
        } else if line.contains("304") {
            Error::NotModified(line)
        } else {
            Error::Gh(line)
        }
    }
}

/// A refusal that says what was asked for is not there (404).
pub(crate) fn says_gone(line: &str) -> bool {
    line.contains("404") || line.contains("Not Found")
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
