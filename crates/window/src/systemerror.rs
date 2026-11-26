#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    #[error("{0}")]
    Login(String),
    #[error("{0}")]
    Trash(String),
    #[error("this copy is a checkout, not an app")]
    NotAnApp,
    #[error("{0} cannot be moved to the Trash from here")]
    NoTrash(String),
}
