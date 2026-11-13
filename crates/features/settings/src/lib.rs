//! Settings: config.json read and saved with its checks and defaults, Undo, presets, switches, the permission rules and
//! the reference repos. prw reads and saves the same file with the same keys the page saves, nothing imported.
//! Every function takes the state folder and answers JSON or a line; the routes and the words are wired by their crates.
pub mod actions;
pub mod apply;
mod check;
mod checkparts;
pub mod defaults;
pub mod effective;
mod error;
pub mod fields;
pub mod file;
pub mod github;
pub mod headerview;
mod keep;
pub mod level;
pub mod pattern;
pub mod permissions;
pub mod presetapply;
mod presetchange;
mod presetcheck;
pub mod presets;
pub mod prswitches;
pub mod read;
mod refdocs;
mod refreport;
pub mod refs;
pub mod refsread;
mod refsync;
pub mod rows;
pub mod rulecheck;
pub mod save;
pub mod set;
pub mod switches;
pub mod undo;
pub mod value;

pub use check::{asked, validate};
pub use error::Error;
