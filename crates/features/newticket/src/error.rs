use crate::update::UpdateSends;
use prw_core::jira::Fail;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] prw_store::store::SqlError),
    #[error("{0}")]
    Store(prw_types::failure::Failure),
    #[error("{0}")]
    Chat(#[from] prw_store::ChatError),
    #[error("{0}")]
    Lane(#[from] prw_sessions::Error),
    #[error("{0}")]
    DraftUnread(#[from] prw_tickets::DraftUnread),
    #[error("the draft's note of its made ticket cannot be read: {0}")]
    Created(#[source] serde_json::Error),
    #[error("{0}")]
    Jira(Fail),
    #[error("{0}")]
    TicketKey(#[from] prw_types::ticketkey::BadTicketKey),
    #[error("{0:?} is not a number")]
    NotANumber(String),
    #[error("this ticket type's create screen has no Sprint field")]
    NoSprintField,
    #[error("{project} has no ticket type {type_name}; it has: {has}")]
    NoTicketType {
        project: String,
        type_name: String,
        has: String,
    },
    #[error("Jira has no link called {kind:?}; it has: {has}")]
    NoLinkKind { kind: String, has: String },
    #[error("{0:?} is not name=value")]
    NotNameValue(String),
    #[error("link= takes \"<kind> <KEY>\", for example \"is blocked by SHOP-12\"")]
    LinkTakes,
    #[error("unlink= takes a ticket key")]
    UnlinkTakesKey,
    #[error(
        "{name} is not a field of the draft; its fields: {fields}, link, unlink, customfield_<n>"
    )]
    NotAField { name: String, fields: String },
    #[error(
        "{key} exists: Update changes its {} only, so {} {} not set. {}",
        UpdateSends::WORDS,
        .names.join(", "),
        if .names.len() == 1 { "is" } else { "are" },
        UpdateSends::elsewhere(.names)
    )]
    NotOnUpdate { key: String, names: Vec<String> },
    #[error("{0} takes a ticket key such as SHOP-12")]
    TakesKey(String),
    #[error("project takes the project's key such as SHOP")]
    ProjectTakesKey,
}

impl From<prw_types::failure::Failure> for Error {
    fn from(why: prw_types::failure::Failure) -> Self {
        Self::Store(why)
    }
}

impl From<Fail> for Error {
    fn from(fail: Fail) -> Self {
        Self::Jira(fail)
    }
}

impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
