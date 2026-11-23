//! Settings: config.json read and saved with its checks and defaults, Undo, presets, switches, the permission rules and
//! the reference repos. prw reads and saves the same file with the same keys the page saves, nothing imported.
//! Each part is a type that holds the state folder (or a value) and answers JSON or a line; the routes and the words are wired by their crates.
pub mod accounts;
pub mod actions;
pub mod apply;
pub mod changes;
mod check;
pub mod defaults;
pub mod effective;
mod error;
pub mod fields;
pub mod file;
pub mod github;
pub mod intervals;
pub mod jiralogin;
pub mod labels;
pub mod level;
pub mod pattern;
pub mod permissions;
pub mod preset;
pub mod presetform;
pub mod presets;
pub mod prswitches;
mod refdocs;
pub mod refs;
pub mod refsread;
mod refsync;
pub mod repos;
pub mod repostool;
pub mod rows;
pub mod rules;
pub mod rulesview;
pub mod sectionview;
pub mod switches;
pub mod table;
pub mod undo;
pub mod undoview;
mod usagekeys;
pub mod workinghours;

pub use check::{asked, validate};
pub use error::Error;
