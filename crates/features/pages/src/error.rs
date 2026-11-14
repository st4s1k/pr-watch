//! What a page could not draw or keep (DECISIONS "Errors are typed inside a crate and carried with context at the edge").
//! The pattern is `crates/features/firstrun/src/error.rs`; each message is the words people read.

/// The error of a function the server hands in: any error that says its words. A `String` goes in as it is.
pub type Handed = Box<dyn std::error::Error + Send + Sync>;

/// What the pages crate could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Settings(#[from] prw_settings::Error),
    #[error("{0}")]
    Install(#[from] prw_install::Error),
    #[error(transparent)]
    Skills(#[from] prw_install::SkillsError),
    #[error("{0}")]
    Firstrun(#[from] prw_firstrun::Error),
    /// What the core said: the store, the page's memory.
    #[error(transparent)]
    Store(#[from] prw_core::StoreError),
    #[error(transparent)]
    Open(#[from] prw_core::OpenError),
    /// A kept row's refusal, with the words it had.
    #[error("{0}")]
    Stored(String),
    /// What a template said, with the causes under it.
    #[error("{0}")]
    Template(String),
    #[error("gh stopped")]
    GhStopped,
    #[error("the read did not finish")]
    NotFinished,
    #[error("It did not finish.")]
    NotDone,
    /// What a function the server handed in answered.
    #[error("{0}")]
    Server(#[source] Handed),
}

impl From<prw_core::wire::Failure> for Error {
    fn from(failure: prw_core::wire::Failure) -> Self {
        Self::Stored(failure.line)
    }
}

impl From<Handed> for Error {
    fn from(handed: Handed) -> Self {
        Self::Server(handed)
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
