use std::path::PathBuf;

use crate::GitError;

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
    #[error("the app's program folder {} is not read: {why}", .folder.display())]
    ProgramUnread {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("the app's program folder {} holds {files} files, not one", .folder.display())]
    NotOneProgram { folder: PathBuf, files: usize },
    #[error(transparent)]
    Git(#[from] GitError),
}
