//! The ticket board plugin's reading as prw words: `prw ticketboard probe <folder>` says which service repo a folder
//! is and which story its branch is on; the story's subtask rows, acceptance, planning and branch chains are read from
//! git and GitHub (`board`). `prw ticketboard jira <folder> <ask>` reads the Jira card, and `jira-probe <folder> <ask>`
//! asks Jira what changed and saves the story's exports when due (`jira`, `jirasync`). The plugin's own TypeScript
//! reader moves here part by part.
pub mod acceptance;
pub mod board;
pub mod checks;
pub mod ci;
mod error;
pub mod facts;
#[cfg(test)]
pub mod fake;
pub mod jira;
pub mod jirahttp;
pub mod jirasync;
pub mod keyprs;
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
