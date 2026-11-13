//! `prw install --switch`: prw takes over from the old app, once. The old LaunchAgent is booted out and its plist
//! removed, the old tmux server ends once none of its sessions works, the release's skills go over the old copies
//! (your edits stay), the hook and the permission rules in Claude's settings name prw, and what you set per PR comes
//! into pr-watch.db (`carry`); only history starts empty. The old state, logs and records stay where they are: going
//! back to the old release finds them. Each step acts on what the old app left and nothing else, so a second run
//! changes nothing, and prw serve's first start runs it for you. The release that ran it and its time are kept in the
//! `memory` table (`switch-version`, `switch-time`) for the clean-up that follows the first update (`old_files`).
mod agent;
mod carry;
mod claude;
mod error;
mod old_files;
mod switch;
mod tmux;

pub use error::Error;
pub use old_files::{on_listen, run as old_files};
pub use switch::Switch;
