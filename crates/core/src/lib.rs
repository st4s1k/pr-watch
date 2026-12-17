pub mod budget;
pub mod changelog;
pub mod claude;
mod claudeerror;
pub mod cli;
pub mod config;
mod configerror;
pub mod environment;
mod environmenterror;
pub mod filelock;
mod filelockerror;
pub mod git;
pub mod giterror;
pub mod githost;
pub mod here;
mod hereerror;
pub mod hosterror;
pub mod jira;
pub mod keymap;
mod keymaperror;
pub mod laststatus;
pub mod lent;
pub mod log;
pub mod login;
pub mod macwait;
pub mod notifier;
pub mod notify;
pub mod open;
mod openerror;
mod overs;
pub mod plan;
mod planerror;
pub mod process;
pub mod programs;
mod programserror;
pub mod reach;
pub mod redact;
pub mod release;
mod releaseerror;
pub mod releasefeed;
pub mod session;
pub mod sessions;
pub mod sessionskills;
pub mod spanday;
pub mod spans;
pub mod started;
pub mod state;
pub mod support;
pub mod systemclock;
pub mod table;
mod tableerror;
pub mod ticketboard;
pub mod trace;
pub mod turn;
mod turnerror;
pub mod weight;

pub use claudeerror::ClaudeError;
pub use configerror::ConfigError;
pub use environmenterror::EnvironmentError;
pub use filelockerror::FileLockError;
pub use giterror::GitError;
pub use hereerror::HereError;
pub use hosterror::HostError;
pub use keymaperror::KeyMapError;
pub use openerror::OpenError;
pub use planerror::PlanError;
pub use programserror::ProgramsError;
pub use releaseerror::ReleaseError;
pub use tableerror::TableError;
pub use turnerror::TurnError;

#[cfg(test)]
#[path = "tests/error.rs"]
mod error_words;

#[cfg(test)]
#[path = "tests/random_texts.rs"]
mod random_texts;
