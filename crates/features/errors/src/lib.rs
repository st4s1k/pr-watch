//! Errors: one record per distinct failure in pr-watch.db, announced once by a rule (first time, still failing, works
//! again), acknowledged, and "back" when the same cause comes again after it was fixed. Every part reports here.
mod error;
mod login;
mod occurrence;
mod oldstate;
mod record;
mod report;
mod rules;
mod text;

pub use error::Error;
pub use login::Login;
pub use occurrence::Occurrence;
pub use oldstate::register;
pub use record::Record;
pub use report::Report;
pub use text::Message;
