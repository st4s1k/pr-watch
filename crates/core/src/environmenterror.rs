#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EnvironmentError {
    #[error("write name | GitOps repo | file | pattern")]
    BadLine,
    #[error("the name is empty")]
    EmptyName,
    #[error("the GitOps repo must be owner/name")]
    BadRepo,
    #[error("the file is empty")]
    EmptyFile,
    #[error("the pattern does not compile: {0}")]
    BadPattern(String),
    #[error("the pattern needs exactly one capture group")]
    WrongCaptures,
}
