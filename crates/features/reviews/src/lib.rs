//! A review pass: its state table (queued, running, paused, ended), when passes start and in what order. The queue's
//! presses (`press`) are the page's Review now, Stop, Pause and the rest; `act` is what the app does after each check.
#![deny(clippy::wildcard_enum_match_arm)]
pub mod act;
pub mod approve;
mod busy;
pub mod checkspass;
mod claim;
mod closes;
pub mod conflictpass;
mod criteria;
mod endpass;
mod error;
mod findings;
pub mod firstlook;
mod goon;
mod holds;
mod hung;
pub use prw_settings::level;
#[cfg(test)]
mod fixedwords;
mod limit;
mod lock;
mod lockbody;
mod lockqa;
mod lockrows;
pub mod mark;
pub mod mine;
mod netcut;
mod oldguard;
mod pass;
mod passsteps;
mod plan;
pub mod press;
mod queue;
mod recheck;
mod refschange;
pub mod reported;
mod rules;
pub mod runs;
mod screen;
pub mod session;
pub mod settle;
mod short;
mod shortlook;
mod shortpost;
pub mod standing;
mod start;
mod startfault;
mod textpass;
mod ticketprint;
mod time;
mod view;
mod wrongs;

pub use endpass::{finish, run as end_pass, Ask};
pub use error::Error;
/// How many passes started today: Automatic review's count against its daily limit.
pub use limit::today as started_today;
pub use lockqa::command as plan;
pub use pass::{register, ReviewPass};
pub use rules::private_review_on;
pub use view::{background, held_prompt};
