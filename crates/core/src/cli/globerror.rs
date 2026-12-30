use thiserror::Error;

#[derive(Debug, Error)]
pub(crate) enum GlobError {
    #[error("{0} must be a string")]
    NotString(&'static str),
    #[error("{0} must be a string or list of strings")]
    NotStrings(&'static str),
    #[error("{0} has unmatched braces")]
    UnmatchedBraces(String),
    #[error("{0} has too many brace alternatives")]
    TooManyBraces(String),
    #[error("{0} cannot traverse parent folders")]
    ParentTraversal(String),
    #[error("{0} cannot use ~user paths")]
    UserTilde(String),
    #[error("{0} cannot use drive-rooted patterns")]
    DriveRooted(String),
    #[error("{0} cannot use rooted patterns")]
    Rooted(String),
}
