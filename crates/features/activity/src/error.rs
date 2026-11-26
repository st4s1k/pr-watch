use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}: {why}", path.display())]
    File { path: PathBuf, why: io::Error },
    #[error("the support bundle was not made: {0}")]
    NotBundled(#[source] io::Error),
    #[error("the support bundle was not made: {0}")]
    NotZipped(#[from] zip::result::ZipError),
    #[error("{0}")]
    Errors(#[from] prw_errors::Error),
}
