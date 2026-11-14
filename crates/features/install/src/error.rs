//! What an install, an uninstall or an update of the skills could not do (the pattern:
//! `crates/features/firstrun/src/error.rs`). The parts with a job of their own
//! have their enums: the ticket board, the hook and the rules, the skills.
use std::io;
use std::path::PathBuf;

use crate::{BoardError, HookError, SkillsError};

/// Why an install step, an uninstall or an update stopped.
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
    /// What the settings crate said.
    #[error("{0}")]
    SettingsFile(#[from] prw_settings::Error),
    #[error(transparent)]
    Board(#[from] BoardError),
    #[error(transparent)]
    Hook(#[from] HookError),
    #[error(transparent)]
    Skills(#[from] SkillsError),
}
