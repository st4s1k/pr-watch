use prw_core::jira::Fail;
use prw_core::ticketboard::signedout::SignedOut;

#[derive(Debug, thiserror::Error)]
pub enum PicturesError {
    #[error("That is not a Jira key.")]
    NotAKey,
    #[error("Can't read Jira pictures: {0}")]
    Refused(String),
    #[error("Can't read Jira pictures: {0}")]
    SignedOut(SignedOut),
    #[error("Can't read Jira pictures: {0}")]
    Board(Fail),
}

impl From<SignedOut> for PicturesError {
    fn from(out: SignedOut) -> Self {
        Self::SignedOut(out)
    }
}

impl From<Fail> for PicturesError {
    fn from(fail: Fail) -> Self {
        Self::Board(fail)
    }
}
