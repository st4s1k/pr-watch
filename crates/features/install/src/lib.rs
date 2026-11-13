//! `prw install` and `prw uninstall` (and the first run's and Settings' switches that do the same): config.json when
//! there is none, the review skills as your copy, the ticket-workflow skill and the ticket board when asked, and the
//! waiting-PRs hook in Claude's settings. A second install changes nothing; `--dry-run` writes nothing.
pub mod board;
pub mod check;
mod config;
mod error;
pub mod extras;
pub mod hook;
pub mod howto;
mod install;
pub mod merge;
pub mod release;
pub mod rules;
pub mod skills;
pub mod uninstall;

pub use error::Error;
pub use install::{fix, Install};
