//! What a session's job could not do (DECISIONS "Errors are typed inside a crate and carried with context at the
//! edge"). The pattern is `crates/features/firstrun/src/error.rs`; each message is the words people read.
use std::path::PathBuf;

/// What the sessions crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("pr-watch.db: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{} cannot be made: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    /// What the keep's notes said, as the words of a failure.
    #[error("{0}")]
    Stored(String),
    /// What the core said: store::open, the session host, claude's env.
    #[error(transparent)]
    Start(#[from] prw_core::session::StartError),
    #[error(transparent)]
    Client(#[from] prw_core::session::ClientError),
    #[error(transparent)]
    Env(#[from] prw_core::session::EnvError),
    #[error(transparent)]
    Store(#[from] prw_core::StoreError),
    #[error("{0} is not an event: stop, approval, idle, end, tool, status, prompt")]
    NotAnEvent(String),
    #[error("{}", crate::now::SAY)]
    SayFirst,
    #[error("Your user reads only the chat, not your window. Answer with `prw chat {0} say \"<text>\"` before you stop.")]
    SayInChat(String),
    #[error("no session {0} is kept")]
    NoSession(String),
    #[error("{0} is not kept")]
    NotKept(String),
    #[error("{0} is not a live session")]
    NotLive(String),
    #[error("mine is no kind of session")]
    MineIsNoKind,
    #[error("session {0} is still running")]
    StillRunning(String),
    #[error("your session on it runs already")]
    MineRuns,
    /// The usage limit's sentence.
    #[error("{0}")]
    Held(String),
    #[error("{0} takes no session messages")]
    NoMessages(String),
    #[error("the send took more than {0} s")]
    SendTimedOut(u64),
    /// What the messenger said it could not send.
    #[error("{0}")]
    Messenger(String),
    #[error("the messenger said neither SENT nor FAILED")]
    NoVerdict,
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Self {
        Self::Stored(failure.line)
    }
}

/// Until every caller crate is converted: a caller that still returns `String` keeps its `?` and its words.
impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}
