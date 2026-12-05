use std::io;

#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    #[error("prw's own place is not known: {0}")]
    OwnPlace(#[source] io::Error),
    #[error("the release's skills are not found: set PRW_RELEASE_DIR")]
    NotFound,
}
