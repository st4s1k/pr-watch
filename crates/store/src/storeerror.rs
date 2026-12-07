use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{} cannot be opened: {why}", path.display())]
    NotOpened {
        path: PathBuf,
        #[source]
        why: rusqlite::Error,
    },
    #[error("{} cannot be read: {why}", path.display())]
    NotRead {
        path: PathBuf,
        #[source]
        why: rusqlite::Error,
    },
    #[error("cannot make {}: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
}
