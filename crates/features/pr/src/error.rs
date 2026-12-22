use prw_core::reach::Reach;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("reading {repo} took over {limit}: stopped, tried again at the next check")]
    TimedOut { repo: String, limit: String },
    #[error("reading {repo} failed: {why}")]
    Failed {
        repo: String,
        why: String,
        reach: Reach,
        network: bool,
    },
    #[error("reading {repo} gave no JSON: {why}")]
    NoJson {
        repo: String,
        #[source]
        why: serde_json::Error,
    },
    #[error("a read panicked")]
    Panicked,
}

impl Error {
    pub fn failed(repo: String, why: impl Into<String>) -> Error {
        Error::Failed {
            repo,
            why: why.into(),
            reach: Reach::Answered,
            network: false,
        }
    }

    pub fn why(&self) -> String {
        match self {
            Error::Failed { why, .. } => why.clone(),
            Error::TimedOut { .. } | Error::NoJson { .. } | Error::Panicked => self.to_string(),
        }
    }

    pub fn reach(&self) -> Reach {
        match self {
            Error::Failed { reach, .. } => *reach,
            Error::TimedOut { .. } | Error::NoJson { .. } | Error::Panicked => Reach::Answered,
        }
    }

    pub fn is_network(&self) -> bool {
        match self {
            Error::Failed { network, .. } => *network,
            Error::TimedOut { .. } | Error::NoJson { .. } | Error::Panicked => false,
        }
    }
}
