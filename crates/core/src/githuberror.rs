use crate::process::Failed;

#[derive(Debug, thiserror::Error)]
pub enum GithubError {
    #[error("gh is not installed: PR Watch reads GitHub through it")]
    NoGh,
    #[error("gh did not answer in time")]
    GhTimedOut,
    #[error("{0}")]
    NoNode(String),
    #[error("{0}")]
    Gone(String),
    #[error("{0}")]
    NotModified(String),
    #[error("{0}")]
    Gh(String),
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
    pub(crate) fn from_gh(failed: Failed) -> GithubError {
        match failed {
            Failed::TimedOut => GithubError::GhTimedOut,
            Failed::Said(line) => GithubError::from_line(line),
        }
    }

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

pub(crate) fn says_gone(line: &str) -> bool {
    line.contains("404") || line.contains("Not Found")
}
