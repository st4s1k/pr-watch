//! What reading a ticket board could not do (DECISIONS "Errors are typed inside a crate and carried with context at the
//! edge"). The pattern is `crates/features/firstrun/src/error.rs`; each message is the words people read.

/// What the ticketboard crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Where git is not found: its words, a `String` until the core converts it.
    #[error("{0}")]
    Git(String),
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
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
