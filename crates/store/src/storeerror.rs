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
    #[error(
        "{} is from a newer PR Watch (schema {schema}, this build knows {known}): update PR Watch",
        path.display()
    )]
    Newer {
        path: PathBuf,
        schema: usize,
        known: usize,
    },
    #[error("cannot make {}: {why}", folder.display())]
    NotMade {
        folder: PathBuf,
        #[source]
        why: std::io::Error,
    },
    #[error("pr-watch.db is at schema {found}, expected {expected}: start the PR Watch app first")]
    VersionMismatch { found: u32, expected: u32 },
    #[error("row changed before write: read it again")]
    Stale,
}
