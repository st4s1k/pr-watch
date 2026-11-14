//! The state tables of a PR and of a PR's items (a finding, a comment, a handed change, a failing check), and the
//! check as the others see it: who runs it, what it reads on GitHub (the PRs and main's CI) and what it reports.
#![deny(clippy::wildcard_enum_match_arm)]
pub mod autofix;
pub mod call;
pub mod change;
pub mod check;
pub mod closed;
pub mod conversation;
pub mod debate;
pub mod done;
pub mod engine;
pub mod error;
pub mod event;
pub mod flow;
pub mod item;
pub mod items;
pub mod job;
pub mod jobs;
pub mod lockline;
pub mod mainred;
pub mod moves;
pub mod named;
pub mod news;
pub mod outcome;
pub mod picture;
pub mod pictures;
pub mod pr;
pub mod read;
pub mod replaced;
pub mod request;
pub mod rerun;
pub mod seen;
pub mod unsent;
pub mod waits;

pub use error::Error;
pub use pr::register;
