//! What reading a ticket board could not do (DECISIONS "Errors are typed inside a crate and carried with context at the
//! edge"). Each message is the words people read.
use crate::jiraapi::Fail;

/// What the ticketboard crate could not do. The Jira ones are the card's why.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("git is not installed: the board reads branches through it")]
    NoGit,
    #[error("usage: {}", crate::call::USAGE)]
    WrongCall,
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
    /// No Jira site or login: the login's own line.
    #[error("{0}")]
    JiraLogin(String),
    /// A Jira call failed: the first 100 characters of its line.
    #[error("Jira did not answer ({0}). The board asks again in 2 minutes.")]
    JiraCall(String),
    /// Jira gave no answer to keep.
    #[error("Jira did not answer. The board asks again in 2 minutes.")]
    JiraSilent,
    /// Jira answered, but not with the ticket's XML.
    #[error("{key} returned {bytes} bytes that are not issue XML (a login page means the token is wrong). The first 200: {head}")]
    NotIssueXml {
        key: String,
        bytes: usize,
        head: String,
    },
    /// An export could not be written.
    #[error("{file}: {why}")]
    Write { file: String, why: String },
}

impl Error {
    /// A Jira call that failed.
    pub(crate) fn jira_call(fail: &Fail) -> Error {
        Error::JiraCall(fail.to_string().chars().take(100).collect())
    }

    /// A Jira that did not open: no site or no login says its own line, any other is a call that failed.
    pub(crate) fn jira_open(fail: &Fail) -> Error {
        match fail {
            Fail::NoLogin(line) => Error::JiraLogin(line.clone()),
            Fail::Refused(_) | Fail::Failed { .. } => Error::jira_call(fail),
        }
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
