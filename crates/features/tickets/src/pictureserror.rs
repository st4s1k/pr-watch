use prw_core::jira::Fail;

#[derive(Debug, thiserror::Error)]
pub enum PicturesError {
    #[error("That is not a Jira key.")]
    NotAKey,
    #[error("Can't read Jira pictures: no Jira login")]
    NoLogin,
    #[error("Can't read Jira pictures: {0}")]
    Board(Fail),
}

impl From<Fail> for PicturesError {
    fn from(fail: Fail) -> Self {
        Self::Board(fail)
    }
}
