#![deny(clippy::wildcard_enum_match_arm)]
pub mod autofix;
pub mod blockers;
pub mod call;
pub mod check;
pub mod commentbefore;
pub mod compare;
pub mod condition;
pub mod conversation;
pub mod debate;
pub mod engine;
pub mod error;
pub mod event;
pub mod fact;
pub mod forreview;
pub mod headsup;
pub mod item;
pub mod items;
pub mod job;
pub mod jobs;
pub mod lane;
pub mod lastpass;
pub mod late;
pub mod lockline;
pub mod look;
pub mod mainred;
pub mod mergeafter;
pub mod mergeafterread;
pub mod met;
pub mod missing;
pub mod moves;
pub mod named;
pub mod opening;
pub mod outcome;
pub mod picture;
pub mod pictures;
pub mod pr;
pub mod prchange;
pub mod rangediff;
pub mod read;
pub mod readat;
pub mod readers;
pub mod refusal;
pub mod replaced;
pub mod request;
pub mod reread;
pub mod rerun;
pub mod rules;
pub mod treeread;
pub mod waiting;
pub mod waits;

pub use error::Error;
pub use pr::register;

#[cfg(test)]
#[path = "tests/proof.rs"]
mod proof;
