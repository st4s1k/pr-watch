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
    #[error("{table}: {state} is not an end and says no limit")]
    NoLimit { table: String, state: String },
    #[error("{table}: {state} is not an end and its owner is nobody")]
    NobodyActs { table: String, state: String },
    #[error("{table}: {state} is not an end and names no mover")]
    NoMover { table: String, state: String },
    #[error("{table}: {state} is an end and names a mover")]
    EndHasMover { table: String, state: String },
    #[error("{table}: {state}'s owner disagrees with its mover")]
    OwnerMismatch { table: String, state: String },
    #[error("{table}: {state}'s mover names {to}, no state")]
    MoverNamesNoState {
        table: String,
        state: String,
        to: String,
    },
    #[error("{table}: {state}'s limit sends {event}, which no row out of it lets the app send")]
    LimitSendsNothing {
        table: String,
        state: String,
        event: String,
    },
    #[error("{0}: two states share an id")]
    SharedId(String),
    #[error("{table}: {link} has no sender")]
    NoSender { table: String, link: String },
    #[error("{table}: {event} is no link's event")]
    NoLinkEvent { table: String, event: String },
}
