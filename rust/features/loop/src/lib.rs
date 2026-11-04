//! The check loop inside `prw serve`: one check at a time, when the interval, the hours and the power say; what each
//! check changed (the events log and the notifications); the check's steps; the daily step. The check itself is
//! prw-check's.
mod changes;
mod chip;
mod events;
mod net;
mod reads;
mod round;
mod schedule;
mod steps;
mod watcher;

pub use chip::health;
pub use net::is_network;
pub use prw_core::power::is_off;
pub use schedule::Timing;
pub use steps::running as check_running;
pub use steps::shown as check_steps;
pub use watcher::Watcher;

/// Apply `shutdown` or `power-on` when no prw serve is running, so the next start honours it.
pub use prw_core::power::set as set_power;
