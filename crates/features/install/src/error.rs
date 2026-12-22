use std::io;
use std::path::{Path, PathBuf};

use crate::{HookError, SkillsError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{} is not made: {why}", path.display())]
    NotMade { path: PathBuf, why: io::Error },
    #[error("{} is not removed: {why}", path.display())]
    NotRemoved { path: PathBuf, why: io::Error },
    #[error("the state folder {} is the root, it is or holds your home folder, or its real place is not known: nothing was removed. You can still uninstall and keep your settings (--keep in a terminal).", .0.display())]
    NotPurging(PathBuf),
    #[error("{} holds files that are not PR Watch's ({yours}): nothing was removed. Remove PR Watch's files there by hand, or keep your settings (--keep in a terminal).", folder.display())]
    NotOnlyOurs { folder: PathBuf, yours: String },
    #[error("{} is not a state folder of PR Watch: it has no config.json and no pr-watch.db. Nothing was removed. Check the folder you named.", .0.display())]
    NotAStateFolder(PathBuf),
    #[error("{what} not found; install it: {fix}")]
    Missing { what: String, fix: String },
    #[error("not signed in to {host} ({why}): paste a token in Settings › Accounts")]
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

impl Error {
    pub(crate) fn not_removed(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
        |why| Error::NotRemoved {
            path: path.to_path_buf(),
            why,
        }
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
