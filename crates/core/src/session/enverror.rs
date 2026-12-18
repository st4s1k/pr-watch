use std::path::PathBuf;

use prw_types::conversationid::BadConversationId;

#[derive(Debug, thiserror::Error)]
pub enum EnvError {
    #[error("claude is not installed: PR Watch's sessions run it")]
    NoClaude,
    #[error("agy is not installed: PR Watch's sessions run it")]
    NoAgy,
    #[error("the home folder is not known")]
    NoUserHome,
    #[error("{} cannot be written: {why}", path.display())]
    CannotWrite {
        path: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{} cannot be read, so it is left as it is: {why}", path.display())]
    NotRead { path: PathBuf, why: String },
    #[error("no random bytes: {0}")]
    NoRandom(#[from] getrandom::Error),
    #[error(transparent)]
    BadId(#[from] BadConversationId),
}
