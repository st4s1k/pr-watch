//! What reading a ticket board could not do (DECISIONS "Errors are typed inside a crate and carried with context at the
//! edge"). The pattern is `crates/features/firstrun/src/error.rs`; each message is the words people read.
use prw_core::jira::Fail;

/// What the ticketboard crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Git(#[from] prw_core::GitError),
    #[error("{here} has no tickets folder in {shown}. Type /ticketboard with a ticket key, such as ABC-123.")]
    NoTicketsFolder { here: String, shown: String },
    #[error("{key} has no story folder in {shown}. Save the export with the jira-ticket skill.")]
    NoStoryFolder { key: String, shown: String },
    #[error("{key} belongs to {service}, and no repo of that name is beside {here}.")]
    NoRepoBeside {
        key: String,
        service: String,
        here: String,
    },
    /// No Jira site or login: core's own line says what to do.
    #[error("{0}")]
    NoJiraLogin(String),
    /// A Jira call failed; `line` is the first 100 characters of its why.
    #[error("Jira did not answer ({line}). The board asks again in 2 minutes.")]
    JiraFailed { line: String },
    /// A Jira call failed and its why was not kept.
    #[error("Jira did not answer. The board asks again in 2 minutes.")]
    JiraSilent,
}

impl From<&Fail> for Error {
    /// The card's words for a Jira that did not open or a call that failed.
    fn from(fail: &Fail) -> Error {
        match fail {
            Fail::NoLogin(line) => Error::NoJiraLogin(line.clone()),
            Fail::Refused(line) | Fail::Failed { line, .. } => Error::JiraFailed {
                line: line.chars().take(100).collect(),
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
