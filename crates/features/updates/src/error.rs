//! What an update's look, its release list or its skill edits could not do (the pattern:
//! `crates/features/firstrun/src/error.rs`).
use std::io;

/// Why a look at the releases, or the keeping of skill edits, did not go through.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// What git said, with the words the here module gives it.
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error(transparent)]
    Here(#[from] prw_core::HereError),
    #[error("the release list is not JSON: {0}")]
    NotJson(#[source] serde_json::Error),
    #[error("{}", crate::look::NO_UPSTREAM)]
    NoUpstream,
    #[error("git is not installed")]
    NoGit,
    #[error("git is not installed: a checkout updates through it")]
    NoGitCheckout,
    #[error("{0}")]
    Copy(#[from] io::Error),
}

impl From<prw_core::git::Failed> for Error {
    fn from(failed: prw_core::git::Failed) -> Error {
        Error::Git(prw_core::here::said(failed))
    }
}
