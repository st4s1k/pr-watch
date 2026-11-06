//! One check: read GitHub in batches, one repo at a time in parallel, and send every PR's whole picture to its
//! owner in one call. A repo that hangs stops at its limit and fails alone.
mod acts;
mod behind;
mod faillog;
mod merged;
mod offline;
mod oldrows;
mod progress;
mod query;
mod read;
mod repo;
mod rogue;
mod run;
mod settled;
mod ticket;

pub use offline::pause_cut_passes;
pub use progress::{Progress, RepoRead};
pub use repo::Call;
pub use run::{once, Report};
