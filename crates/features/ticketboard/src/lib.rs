//! The ticket board plugin's reading as prw words: `prw ticketboard probe <folder>` says which service repo a folder
//! is and which story its branch is on; the story's subtask rows, acceptance, planning and branch chains are read from
//! git and GitHub (`board`). The plugin's own TypeScript reader moves here part by part.
pub mod acceptance;
pub mod board;
pub mod checks;
pub mod ci;
mod error;
pub mod facts;
#[cfg(test)]
pub mod fake;
pub mod linked;
pub mod locate;
pub mod model;
pub mod real;
pub mod says;
pub mod stack;
pub mod status;
pub mod subtask;
pub mod tickets;
pub mod words;
pub mod work;

pub use error::Error;
pub use locate::run;
