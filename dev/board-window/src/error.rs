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
    /// The reader could not read a file of `state/` or make sense of it: its words say which.
    #[error("{0}")]
    Unread(String),
    #[error(transparent)]
    Time(#[from] jiff::Error),
    /// A queue file that does not pass its checks: its path under `dev/queue` and the first fault, said as `<rel>: <why>`.
    #[error("{rel}: {why}")]
    Item { rel: String, why: String },
    /// A queue file whose lane is not the folder it lies in: `<rel>: lane "<lane>" but its folder is <folder>`. The lane repair acts on it.
    #[error("{rel}: lane \"{lane}\" but its folder is {folder}")]
    WrongLane {
        rel: String,
        lane: String,
        folder: String,
    },
    /// The words of a `Told` command (its code, its out and its err), which `cmds/told.rs` turns into an error.
    #[error("{0}")]
    Part(String),
}

impl Error {
    /// The same error again, for a table or a record that every reader of a read gets its own copy of: the variant and the
    /// words stay; a cause that cannot be copied is made again from its words (an io error keeps its kind), and an HTTP
    /// error, which cannot be, becomes `Failed`.
    pub fn again(&self) -> Error {
        use serde::de::Error as _;
        let io = |e: &std::io::Error| std::io::Error::new(e.kind(), e.to_string());
        match self {
            Error::Usage(w) => Error::Usage(w.clone()),
            Error::Waits(w) => Error::Waits(w.clone()),
            Error::IoAt { at, source } => Error::IoAt {
                at: at.clone(),
                source: io(source),
            },
            Error::Io(e) => Error::Io(io(e)),
            Error::Json(e) => Error::Json(serde_json::Error::custom(e)),
            Error::Http(e) => Error::Failed(e.to_string()),
            Error::Refused(w) => Error::Refused(w.clone()),
            Error::Failed(w) => Error::Failed(w.clone()),
            Error::Unread(w) => Error::Unread(w.clone()),
            Error::Time(e) => Error::Time(e.clone()),
            Error::Item { rel, why } => Error::Item {
                rel: rel.clone(),
                why: why.clone(),
            },
            Error::WrongLane { rel, lane, folder } => Error::WrongLane {
                rel: rel.clone(),
                lane: lane.clone(),
                folder: folder.clone(),
            },
            Error::Part(w) => Error::Part(w.clone()),
        }
    }

    /// The exit code of a `prw-dev run` command: 2 for a wrong word or a build that waits, 1 for the rest.
    /// A `Told` command says a wrong word by starting with `usage:`; that goes with `Part`.
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::Usage(_) | Error::Waits(_) => 2,
            Error::Part(words) if words.starts_with("usage:") => 2,
            _ => 1,
        }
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
        self.map_err(|source| Error::IoAt {
            at: at.into(),
            source,
        })
    }
}
