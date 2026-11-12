//! One check's read: GitHub in batches, one repo at a time in parallel. A repo that hangs stops at its limit and fails
//! alone. The app runs the check: it folds the old rows, reads, writes the cards and tells what each switch did.
pub mod acts;
mod behind;
mod faillog;
mod merged;
pub mod oldrows;
mod query;
mod read;
mod repo;
mod run;
mod settled;
mod ticket;

pub use run::Read;
