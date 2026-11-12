//! The check loop inside `prw serve`: one check at a time, when the interval, the hours and the power say; what each
//! check changed (the events log and the notifications); the check's steps; the daily step. The check itself is
//! the app's: the loop is handed it.
mod changes;
mod chip;
mod events;
mod net;
mod pause;
mod reads;
mod round;
mod schedule;
mod steps;
mod stuck;
mod watcher;

pub use chip::health;
pub use schedule::Timing;
pub use steps::shown as check_steps;
pub use watcher::Watcher;
