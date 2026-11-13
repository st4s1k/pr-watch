//! The pattern for a crate's errors (DECISIONS "Errors are typed inside a crate and carried with context at the edge"),
//! for the crates that follow to copy:
//! - one `Error` enum per crate, in `error.rs`, made with thiserror, re-exported as `Error` from `lib.rs`;
//! - a variant for each error a caller acts on, named for what failed;
//! - `#[from]` for a cause that has a type of its own (`std::io::Error`, `serde_json::Error`, another crate's `Error`);
//!   a `String` cause only while its crate is not converted, wrapped by hand (`.map_err(Error::Github)`);
//! - the message is the words people read today: a test holds them;
//! - `.context("what was being done")` (anyhow) goes only at an edge (`main`, a serve handler, a `prw` word, a
//!   devboard command), and never where the error's words go on a screen or into a stored row: `{}` of an anyhow error
//!   shows only the context, which would change them.

/// What the first run could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("gh is not installed")]
    NoGh,
    #[error("gh cannot run: {0}")]
    GhRun(#[from] std::io::Error),
    /// What gh or GitHub answered through the core.
    #[error("{0}")]
    Core(#[from] prw_core::Error),
    /// What the settings crate answered, a `String` until it is converted.
    #[error("{0}")]
    Github(String),
    /// What installing the review skills said.
    #[error("{0}")]
    Skills(#[from] prw_install::Error),
    /// What the first check said, with the repos that failed.
    #[error("{0}")]
    FirstCheck(String),
}
