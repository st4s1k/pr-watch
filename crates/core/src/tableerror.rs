//! What a state table check found wrong.

/// What a state table check found wrong.
#[derive(Debug, thiserror::Error)]
pub enum TableError {
    #[error("{table}: row '{event}' names {id}, no state")]
    RowNamesNoState {
        table: String,
        event: String,
        id: String,
    },
    #[error("{table}: {state} is never reached")]
    Unreached { table: String, state: String },
    #[error("{table}: {state} is not an end and has no way out")]
    NoWayOut { table: String, state: String },
    #[error("{0}: two states share an id")]
    SharedId(String),
    #[error("{table}: {link} has no sender")]
    NoSender { table: String, link: String },
    #[error("{table}: {event} is no link's event")]
    NoLinkEvent { table: String, event: String },
}
