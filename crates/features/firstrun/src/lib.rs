//! The first run: screen 1 (what blocks), the device-code sign-in, screen 2 (the repos you work in) and Start watching.
//! The pages that show them are prw-pages'; this crate holds what they ask.
pub mod before;
pub mod checkline;
pub mod error;
pub mod login;
pub mod repos;
pub mod reviewskills;
pub mod start;
pub mod team;
pub mod welcome;
pub use error::Error;
