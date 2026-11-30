#[derive(Debug, thiserror::Error)]
pub enum Undo {
    #[error("That change cannot be undone any more.")]
    Gone,
    #[error("{0}")]
    Refused(String),
}
