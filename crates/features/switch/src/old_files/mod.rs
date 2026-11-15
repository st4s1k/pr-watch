//! The first update after the switch deletes the old app's files, once (`names` lists them). The switch leaves them
//! where they are, so going back to the old release works; the first start of a newer prw deletes them. The `memory`
//! rows decide: `switch-version` says the switch was made (and so that what you set per PR was copied), the running
//! version must be newer than it, and `old-files-deleted` says the clean-up is done. `prw install --old-files` is the
//! same step by hand. The old Claude-settings copies in `backups/` are a separate rule: one goes once it is 7 days old,
//! checked at every start.
mod names;
mod oldfiles;
mod remove;
mod tally;
mod worktrees;

pub use oldfiles::OldFiles;
