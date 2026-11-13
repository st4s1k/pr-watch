//! Errors: one record per distinct failure in pr-watch.db, announced once by a rule (first time, still failing, works
//! again), acknowledged, and "back" when the same cause comes again after it was fixed. Every part reports here.
pub mod json;
pub mod login;
mod oldstate;
mod records;
mod rules;
pub mod text;

pub use oldstate::register;
pub use records::{
    acknowledge, announce_recovered, caller, forget_old, history, list, recovered, release_from,
    report, session, summary, Occurrence, Record, Report,
};
