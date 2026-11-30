use std::io;
use std::path::PathBuf;

use crate::{HookError, SkillsError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{} is not made: {why}", path.display())]
    NotMade { path: PathBuf, why: io::Error },
    #[error("{} is not removed: {why}", path.display())]
    NotRemoved { path: PathBuf, why: io::Error },
    #[error("not purging: the state folder is {}", .0.display())]
    NotPurging(PathBuf),
    #[error("{what} not found; install it: {fix}")]
    Missing { what: String, fix: String },
    #[error("gh is not signed in to {host} ({why}): run gh auth login --hostname {host}")]
    NotSignedIn { host: String, why: String },
    #[error("config.json is not written: {field}: {why}")]
    BadConfig { field: String, why: String },
    #[error(transparent)]
    Programs(#[from] prw_core::ProgramsError),
    #[error(transparent)]
    Config(#[from] prw_core::ConfigError),
    #[error("{0}")]
    SettingsFile(#[from] prw_settings::Error),
    #[error(transparent)]
    Hook(#[from] HookError),
    #[error(transparent)]
    Skills(#[from] SkillsError),
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
