//! The check loop inside `prw serve`: one check at a time, when the interval, the hours and the power say; what each
//! check changed (the events log and the notifications); the check's steps; the daily step. The check itself is
//! the app's: the loop is handed it.
mod changes;
mod chip;
mod events;
mod net;
mod pause;
mod reads;
mod reviewing;
mod round;
mod schedule;
mod steps;
mod watcher;

pub use chip::Facts;
pub use schedule::Timing;
pub use steps::Steps;
pub use watcher::Watcher;
