//! Sessions by job: the state table of a session (starting, working, waiting for an approval, idle, ended), its
//! record in pr-watch.db and its launch.
#![deny(clippy::wildcard_enum_match_arm)]
pub mod called;
pub mod did;
mod doing;
pub mod end;
mod error;
pub mod event;
pub mod history;
pub mod images;
pub mod judge;
pub mod keepgoing;
pub mod keys;
pub mod launch;
pub mod listed;
pub mod messenger;
mod messengererror;
pub mod mine;
pub mod now;
pub mod once;
pub mod options;
mod owed;
pub mod owner;
pub mod page;
pub mod pulled;
pub mod pulse;
pub mod record;
mod rogue;
pub mod signs;
pub mod skillcheck;
pub mod story;
mod stretch;
pub mod tail;
pub mod tell;
mod unanswered;
pub mod usage;
pub mod view;
pub mod watch;
pub mod watchlog;
pub mod worked;
pub mod yours;

mod session;
pub use error::Error;
pub use messengererror::MessengerError;
pub use session::{register, Session, SessionEvent};
