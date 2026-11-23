// Why the system did not do what the app asked of it: the login item said no, or the file manager could not move the app to the Trash.
// The words are the system's own.

#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    /// The system's login item refused to be turned on or off.
    #[error("{0}")]
    Login(String),
    /// The file manager could not move the app to the Trash.
    #[error("{0}")]
    Trash(String),
    /// This copy is a git checkout: there is no app to move.
    #[error("this copy is a checkout, not an app")]
    NotAnApp,
    /// The system has no Trash to move the app to from here (not a Mac).
    #[error("{0} cannot be moved to the Trash from here")]
    NoTrash(String),
}
