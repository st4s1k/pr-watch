//! What an install, an uninstall or an update of the skills could not do (the pattern:
//! `crates/features/firstrun/src/error.rs`).
use std::io;
use std::path::PathBuf;

/// Why an install step, an uninstall or an update stopped.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("your home folder is not known")]
    NoHome,
    #[error("prw's own place is not known: {0}")]
    OwnPlace(#[source] io::Error),
    #[error("the release's skills are not found: set PRW_RELEASE_DIR")]
    NoRelease,
    #[error("{}: {why}", path.display())]
    File { path: PathBuf, why: io::Error },
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("{} is not made: {why}", path.display())]
    NotMade { path: PathBuf, why: io::Error },
    #[error("{} is not removed: {why}", path.display())]
    NotRemoved { path: PathBuf, why: io::Error },
    #[error("not purging: the state folder is {}", .0.display())]
    NotPurging(PathBuf),
    #[error("{} has hooks that are not shaped as Claude Code's settings", .0.display())]
    Misshaped(PathBuf),
    #[error("{what} not found; install it: {fix}")]
    Missing { what: String, fix: String },
    #[error("gh is not signed in to {host} ({why}): run gh auth login --hostname {host}")]
    NotSignedIn { host: String, why: String },
    #[error("config.json is not written: {field}: {why}")]
    BadConfig { field: String, why: String },
    #[error("Claude Code was not found")]
    NoClaude,
    #[error("claude did not answer in time")]
    ClaudeTimedOut,
    /// What the claude module or `claude plugin` said, a `String` until core is converted.
    #[error("{0}")]
    Claude(String),
    /// What the settings said, a `String` until it is converted.
    #[error("{0}")]
    Settings(String),
    /// What the settings crate said.
    #[error("{0}")]
    SettingsFile(#[from] prw_settings::Error),
    /// What the system's installer said, a `String` until core is converted.
    #[error("{0}")]
    Fix(String),
    #[error("ticket board: not installed, {0}")]
    BoardNotInstalled(#[source] Box<Error>),
    #[error("ticket board: not removed, {0}")]
    BoardNotRemoved(#[source] Box<Error>),
    #[error("skill {name}: {step}: {why}")]
    Skill {
        name: String,
        step: String,
        why: io::Error,
    },
    #[error("Which skill?")]
    WhichSkill,
    #[error("Which file?")]
    WhichFile,
}
