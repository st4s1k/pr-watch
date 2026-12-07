use prw_types::failure::Failure;

#[derive(Debug, thiserror::Error)]
#[allow(clippy::enum_variant_names)]
pub enum Start {
    #[error("no runtime: {0}")]
    NoRuntime(std::io::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum Read {
    #[error(transparent)]
    Store(#[from] prw_store::StoreError),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error("{0}")]
    Fix(#[from] prw_fix::Error),
    #[error("{0}")]
    Activity(#[from] prw_activity::Error),
    #[error("{0}")]
    Errors(#[from] prw_errors::Error),
    #[error("{0}")]
    Task(#[from] tokio::task::JoinError),
    #[error("{}", .0.line)]
    Answered(Failure),
}

impl From<Failure> for Read {
    fn from(failure: Failure) -> Self {
        Self::Answered(failure)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Uninstall {
    #[error("{0}")]
    Task(#[from] tokio::task::JoinError),
    #[error("{0}")]
    Install(#[from] prw_install::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum Restart {
    #[error("{0}")]
    NotStarted(std::io::Error),
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum Hold {
    #[error("{0}")]
    Failed(String),
}
