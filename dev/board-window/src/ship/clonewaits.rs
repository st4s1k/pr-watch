#[derive(Debug, thiserror::Error)]
pub enum CloneWaits {
    #[error("the clone is not on main")]
    OffMain,
    #[error("the clone has commits of its own not on GitHub")]
    OwnCommits,
    #[error("your edits to {} in the clone", .0.join(" "))]
    OwnEdits(Vec<String>),
    #[error("your edits to {0} in the clone clash with main")]
    NoteClash(String),
    #[error("no worktree for the clone's notes")]
    NoNotesTree,
    #[error("the clone's notes could not be committed")]
    NotesNotCommitted,
    #[error("the clone's notes could not be pushed to main")]
    NotesNotPushed,
    #[error("{0}")]
    NoFastForward(String),
}
