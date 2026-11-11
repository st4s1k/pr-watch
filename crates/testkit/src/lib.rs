//! The outside tests' kit. A sandbox (a temp state folder, a config.json, a temp HOME, a PATH whose first folder holds
//! the fake gh) and the fakes, small Rust programs so they run on all three systems: `fake-gh` answers from a world
//! file and logs each call, `fake-claude` plays a script of prw words and hooks, `FakeJira` is an HTTP server inside
//! the test, and `git_remote` makes a bare repo. `sweep` removes the folders and sessions that a dead test process left
//! in the temp folder. It depends on no prw crate: a test drives `prw` from outside.
#![allow(clippy::disallowed_methods)] // the test kit runs the fakes and the real programs
mod jira;
mod sandbox;
mod sweep;

/// The variables that switch Claude Code's telemetry off. A sandbox removes them from the real environment, so a test
/// sees only what PR Watch itself sets.
pub const QUIET_NAMES: [&str; 6] = [
    "DISABLE_TELEMETRY",
    "DISABLE_ERROR_REPORTING",
    "DISABLE_FEEDBACK_COMMAND",
    "DISABLE_BUG_COMMAND",
    "CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY",
    "DO_NOT_TRACK",
];

pub use jira::{FakeJira, Seen};
pub use sandbox::{build_fakes, git_remote, Run, Sandbox};
pub use sweep::{processes, sweep, Process};
