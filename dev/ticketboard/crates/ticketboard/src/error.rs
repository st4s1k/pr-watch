use crate::jiraapi::Fail;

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
    #[error("{0}")]
    JiraLogin(String),
    #[error("Jira did not answer ({0}). The board asks again in 2 minutes.")]
    JiraCall(String),
    #[error("Jira did not answer. The board asks again in 2 minutes.")]
    JiraSilent,
    #[error("{key} returned {bytes} bytes that are not issue XML (a login page means the token is wrong). The first 200: {head}")]
    NotIssueXml {
        key: String,
        bytes: usize,
        head: String,
    },
    #[error("{file}: {why}")]
    Write { file: String, why: String },
    #[error("{file} cannot be read as the ticket board's settings ({why}). Fix or delete it.")]
    Config { file: String, why: String },
}

impl Error {
    pub(crate) fn jira_call(fail: &Fail) -> Error {
        Error::JiraCall(fail.to_string().chars().take(100).collect())
    }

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
