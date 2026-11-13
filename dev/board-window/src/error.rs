//! The board's errors, in the pattern of `crates/features/firstrun/src/error.rs` (DECISIONS "Errors are typed inside a
//! crate and carried with context at the edge"): one `Error` enum made with thiserror, a variant for each error a caller
//! acts on, `#[from]` for a cause with a type of its own, and the words people read are the messages below.

/// What a devboard command could not do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A wrong word on the command line: its words start with `usage:`.
    #[error("{0}")]
    Usage(String),
    /// The usage gate says a build waits for room: its words start with `usage::gate::WAITS`.
    #[error("{0}")]
    Waits(String),
    /// An io error with where it happened: a path, or the program that was run (`git`, `tar`, `sonar`).
    #[error("{at}: {source}")]
    IoAt {
        at: String,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    /// A check of the command said no: a value out of range, no such item.
    #[error("{0}")]
    Refused(String),
    /// What a program or a service said when it failed: git's stderr, docker, an HTTP status.
    #[error("{0}")]
    Failed(String),
    /// What a devboard part not yet converted said, a `String` until its part is converted.
    #[error("{0}")]
    Part(String),
}

/// A part still on `String` keeps `?`: its words are carried as they are (`#[from]` needs a cause that is an `Error`).
impl From<String> for Error {
    fn from(words: String) -> Error {
        Error::Part(words)
    }
}

impl Error {
    /// The exit code of a `prw-dev run` command: 2 for a wrong word or a build that waits, 1 for the rest.
    /// A part not yet converted says a wrong word by starting with `usage:`; that goes with `Part`.
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::Usage(_) | Error::Waits(_) => 2,
            Error::Part(words) if words.starts_with("usage:") => 2,
            _ => 1,
        }
    }
}

/// The words of the parts still on `String` keep `?` working. Goes when the last part is converted.
impl From<Error> for String {
    fn from(why: Error) -> String {
        why.to_string()
    }
}

/// The figures of `usage --figures` are printed as `{"Err": "<words>"}`.
impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.collect_str(self)
    }
}

/// An io error with where it happened.
pub trait IoAt<T> {
    fn at(self, at: impl Into<String>) -> Result<T, Error>;
}

impl<T> IoAt<T> for std::io::Result<T> {
    fn at(self, at: impl Into<String>) -> Result<T, Error> {
        self.map_err(|source| Error::IoAt { at: at.into(), source })
    }
}
