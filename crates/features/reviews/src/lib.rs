//! A review pass: its state table (queued, running, paused, ended), when passes start and in what order. The queue's
//! presses (`Press`) are the page's Review now, Stop, Pause and the rest; `Act` is what the app does after each check.
#![deny(clippy::wildcard_enum_match_arm)]
mod act;
mod approve;
mod checkspass;
mod claim;
mod closes;
mod conflictpass;
mod criteria;
mod endpass;
mod error;
mod findings;
mod firstlook;
mod holds;
mod hung;
pub use prw_settings::level;
#[cfg(test)]
#[path = "tests/fixedwords.rs"]
mod fixedwords;
mod lock;
mod lockbody;
mod lockqa;
mod mine;
mod netcut;
mod note;
mod oldguard;
mod pass;
mod passsteps;
mod plan;
mod press;
mod queue;
mod refschange;
mod reported;
mod reread;
mod rules;
mod runs;
mod screen;
mod session;
mod settle;
mod short;
mod standing;
mod start;
mod textpass;
mod ticketprint;
mod time;
mod view;
mod wrongs;

pub use act::Act;
pub use approve::Approve;
pub use checkspass::ChecksPass;
pub use conflictpass::ConflictPass;
pub use endpass::{Ask, EndPass};
pub use error::Error;
pub use findings::Found;
pub use firstlook::FirstLook;
pub use lockqa::Plan;
pub use mine::PrivateReview;
pub use pass::{register, ReviewPass};
pub use press::{Press, Said};
pub use reported::Reported;
pub use rules::Rules;
pub use runs::Runs;
pub use session::{Beat, SessionWords};
pub use settle::Settle;
pub use standing::Standing;
pub use time::Day;
pub use view::View;
