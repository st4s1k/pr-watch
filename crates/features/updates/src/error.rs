use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error(transparent)]
    Here(#[from] prw_core::HereError),
    #[error("the release {0} names no commit")]
    NoCommit(String),
    #[error("the release list is not JSON: {0}")]
    NotJson(#[source] serde_json::Error),
    #[error("{}", crate::look::NO_UPSTREAM)]
    NoUpstream,
    #[error("git is not installed")]
    NoGit,
    #[error("git is not installed: a checkout updates through it")]
    NoGitCheckout,
    #[error("{0}")]
    Build(String),
    #[error("bin/build-app.sh ran past its limit")]
    BuildTimedOut,
    #[error("{0}")]
    Copy(#[from] io::Error),
}

impl From<prw_core::git::Failed> for Error {
    fn from(failed: prw_core::git::Failed) -> Error {
        Error::Git(prw_core::here::said(failed))
    }
}
