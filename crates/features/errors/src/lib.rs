//! Errors: one record per distinct failure in pr-watch.db, announced once by a rule (first time, still failing, works
//! again), acknowledged, and "back" when the same cause comes again after it was fixed. Every part reports here.
pub mod json;
pub mod login;
mod oldstate;
mod records;
mod rules;
mod samecause;
pub mod text;

use prw_core::check::Place;
use prw_core::table::Registry;

pub use records::{
    acknowledge, announce_recovered, caller, forget_old, history, list, recovered, release_from,
    report, session, summary, Occurrence, Record, Report,
};

/// The old state folders are looked for after each check.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::After, oldstate::look);
}
