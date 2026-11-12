//! The ticket board plugin's reading as prw words: `prw ticketboard probe <folder>` says which service repo a folder
//! is and which story its branch is on; the story's subtask rows, acceptance, planning and branch chains are read from
//! git and GitHub (`board`). The plugin's own TypeScript reader moves here part by part.
pub mod acceptance;
pub mod board;
pub mod checks;
pub mod ci;
pub mod facts;
#[cfg(test)]
pub mod fake;
pub mod linked;
pub mod locate;
pub mod model;
pub mod real;
pub mod says;
pub mod stack;
pub mod subtask;
pub mod tickets;
pub mod words;
pub mod work;

use std::path::Path;

use prw_core::action::{Parsed, Ticketboard};
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Reply};

use locate::Probe;
use real::Real;

/// `prw ticketboard probe <folder>`: one JSON line, what the board's session start asks of a folder.
fn probe(state_dir: &StateDir, folder: &str) -> Reply {
    let tickets = prw_jira::tickets_dir(state_dir)?;
    let real = Real::open().map_err(usage)?;
    Ok(format!(
        "{}\n",
        Probe::of(&real, Path::new(folder), &tickets).to_json()
    ))
}

/// Do one word of the reader. The call is parsed in prw-core (`Ticketboard`).
pub fn run(state_dir: &StateDir, said: Parsed<Ticketboard>) -> Reply {
    match said? {
        Ticketboard::Probe(folder) => probe(state_dir, folder),
    }
}
