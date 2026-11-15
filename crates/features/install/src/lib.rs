//! `prw install` and `prw uninstall` (and the first run's and Settings' switches that do the same): config.json when
//! there is none, the review skills as your copy, the ticket-workflow skill and the ticket board when asked, and the
//! waiting-PRs hook in Claude's settings. A second install changes nothing; `--dry-run` writes nothing.
pub mod board;
mod boarderror;
pub mod check;
mod config;
mod error;
pub mod extras;
pub mod hook;
mod hookerror;
pub mod howto;
mod install;
pub mod merge;
pub mod release;
mod releaseerror;
pub mod rules;
mod skill;
pub mod skills;
mod skillserror;
pub mod uninstall;

pub use boarderror::BoardError;
pub use error::Error;
pub use hookerror::HookError;
pub use install::Install;
pub use releaseerror::ReleaseError;
pub use skillserror::SkillsError;
