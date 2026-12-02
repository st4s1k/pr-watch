use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum LocalWorkError {
    #[error("a part has no \"part\" text")]
    NoPart,
    #[error("\"{part}\" has result \"{result}\": use pass, fail or yours")]
    BadResult { part: String, result: String },
    #[error("{} cannot be read: {why}", file.display())]
    Unread {
        file: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("{} is not JSON: {why}", file.display())]
    NotJson {
        file: PathBuf,
        #[source]
        why: serde_json::Error,
    },
    #[error("it has no \"parts\" list")]
    NoList,
    #[error("its \"parts\" list is empty")]
    Empty,
}
