use crate::process::Failed;

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("gh is not installed: PR Watch reads GitHub through it")]
    NoProgram,
    #[error("gh did not answer in time")]
    TimedOut,
    #[error("{0}")]
    NoNode(String),
    #[error("{0}")]
    Gone(String),
    #[error("{0}")]
    NotModified(String),
    #[error("{0}")]
    Said(String),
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

impl HostError {
    pub fn from_failed(failed: Failed) -> HostError {
        match failed {
            Failed::TimedOut => HostError::TimedOut,
            Failed::Said(line) => HostError::from_line(line),
        }
    }

    pub fn from_line(line: String) -> HostError {
        if line == HostError::TimedOut.to_string() {
            HostError::TimedOut
        } else if line.contains("Could not resolve to a node") {
            HostError::NoNode(line)
        } else if says_gone(&line) {
            HostError::Gone(line)
        } else if line.contains("304") {
            HostError::NotModified(line)
        } else {
            HostError::Said(line)
        }
    }
}

pub fn says_gone(line: &str) -> bool {
    line.contains("404") || line.contains("Not Found")
}
