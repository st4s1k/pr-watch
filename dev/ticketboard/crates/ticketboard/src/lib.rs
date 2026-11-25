//! The ticket board's reader, a program of its own: `ticketboard probe <folder>` says which service repo a folder is and
//! which story its branch is on; the story's subtask rows, acceptance, planning and branch chains are read from git and
//! GitHub (`board`). `ticketboard jira <folder> <ask>` reads the Jira card, and `jira-probe <folder> <ask>` asks Jira
//! what changed and saves the story's exports when due (`jira`, `jirasync`, `export`). `board <folder> <ask>` gives the
//! whole board as one JSON line (`answer`): the story, this Mac's other Claude sessions, the repo's stories (`sessions`),
//! Jira and the Slack links. `moves <folder> <ask>` says what a Jira card's linked tickets and their PRs changed since
//! the `known` it gave last (`moves`). `pace` says how long to wait before the next reads, `name` what a prompt
//! names the session (`names`), and `peer` which session a message, a notice or a send belongs to (`peers`).
//! It needs no other program of this repo: git and gh are run as commands, and Jira is asked over HTTPS. The plugin's
//! own TypeScript reader moves here part by part.
pub mod acceptance;
pub mod answer;
pub mod board;
pub mod call;
pub mod checks;
pub mod ci;
pub mod clock;
pub mod config;
pub mod counts;
mod error;
pub mod export;
pub mod facts;
#[cfg(test)]
pub mod fake;
#[cfg(test)]
#[path = "tests/fakejira.rs"]
mod fakejira;
pub mod gh;
pub mod git;
pub mod jira;
pub mod jiraapi;
pub mod jirasync;
pub mod linked;
pub mod locate;
pub mod model;
#[cfg(test)]
#[path = "tests/module.rs"]
mod module;
pub mod moves;
pub mod names;
pub mod news;
pub mod pace;
pub mod peers;
mod process;
pub mod real;
pub mod says;
pub mod sessions;
pub mod stack;
pub mod status;
pub mod subtask;
#[cfg(test)]
#[path = "tests/temp.rs"]
mod temp;
pub mod tickets;
pub mod words;
pub mod work;
pub mod xml;

pub use error::Error;
pub use locate::run;
