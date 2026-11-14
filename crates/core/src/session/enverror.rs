//! What preparing a session's environment could not do.
use std::path::PathBuf;

/// What preparing a session's environment could not do.
#[derive(Debug, thiserror::Error)]
pub enum EnvError {
    #[error("claude is not installed: PR Watch's sessions run it")]
    NoClaude,
    #[error("the home folder is not known")]
    NoUserHome,
    #[error("{} cannot be written: {why}", path.display())]
    CannotWrite {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("no random bytes: {0}")]
    NoRandom(#[from] getrandom::Error),
}
