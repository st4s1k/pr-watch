pub mod accounts;
pub mod actions;
pub mod apply;
pub mod autopick;
pub mod changes;
mod check;
pub mod defaults;
pub mod effective;
mod error;
pub mod fields;
pub mod file;
pub mod gitcredential;
pub mod github;
pub mod githubchecks;
pub mod githubtoken;
pub mod intervals;
pub mod jiralogin;
pub mod labels;
pub mod level;
mod merge;
pub mod pattern;
pub mod permissions;
pub mod prauto;
pub mod preset;
pub mod presetform;
pub mod presets;
pub mod prswitches;
pub mod refcommits;
pub mod refconfluence;
mod refdocs;
pub mod refs;
pub mod refsread;
mod refsync;
pub mod repos;
pub mod repostool;
pub mod repostooltyped;
pub mod rows;
pub mod rules;
pub mod rulesview;
pub mod sectionview;
pub mod slacklogin;
pub mod switches;
pub mod table;
pub mod undo;
pub mod undoview;
mod usagekeys;
pub mod workinghours;

pub use check::{asked, validate};
pub use error::Error;

#[cfg(test)]
#[path = "tests/refworld.rs"]
mod refworld;

#[cfg(test)]
#[path = "tests/standins.rs"]
mod standins;

#[cfg(test)]
#[path = "tests/slack.rs"]
mod slack_tests;
