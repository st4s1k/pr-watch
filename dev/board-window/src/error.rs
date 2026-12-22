#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Usage(String),
    #[error("{0}")]
    Waits(String),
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
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Failed(String),
    #[error("{0}")]
    Unread(String),
    #[error(transparent)]
    Time(#[from] jiff::Error),
    #[error("{rel}: {why}")]
    Item { rel: String, why: String },
    #[error("{rel}: lane \"{lane}\" but its folder is {folder}")]
    WrongLane {
        rel: String,
        lane: String,
        folder: String,
    },
    #[error("{0}")]
    Part(String),
}

impl Error {
    #[must_use]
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

    pub fn exit_code(&self) -> i32 {
        match self {
            Error::Usage(_) | Error::Waits(_) => 2,
            Error::Part(words) if words.starts_with("usage:") => 2,
            _ => 1,
        }
    }
}

impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.collect_str(self)
    }
}

pub trait IoAt<T> {
    fn at(self, at: impl Into<String>) -> Result<T, Error>;
    fn if_there(self, at: impl Into<String>) -> Result<Option<T>, Error>;
}

impl<T> IoAt<T> for std::io::Result<T> {
    fn at(self, at: impl Into<String>) -> Result<T, Error> {
        self.map_err(|source| Error::IoAt {
            at: at.into(),
            source,
        })
    }

    fn if_there(self, at: impl Into<String>) -> Result<Option<T>, Error> {
        match self {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
            read => read.at(at).map(Some),
        }
    }
}
