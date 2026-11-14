//! What finding prw's own place or its upstream branch could not do.
use crate::GitError;

/// What finding prw's own place or its upstream branch could not do.
#[derive(Debug, thiserror::Error)]
pub enum HereError {
    #[error("prw's own place is not known: {0}")]
    NoOwnPlace(#[source] std::io::Error),
    #[error("this copy has a VERSION file but is in no .app: it cannot swap itself")]
    NoApp,
    #[error("this copy is neither the app nor a git checkout: it does not update itself")]
    NotHere,
    #[error("the current branch has no upstream; set update_branch (e.g. main)")]
    NoUpstream,
    #[error(transparent)]
    Git(#[from] GitError),
}
