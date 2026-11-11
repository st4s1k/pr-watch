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

use prw_core::wire::{usage, Reply};

use locate::Probe;
use real::Real;

/// `prw ticketboard probe <folder>`: one JSON line, what the board's session start asks of a folder.
fn probe(state_dir: &Path, folder: &str) -> Reply {
    let tickets = prw_jira::tickets_dir(state_dir)?;
    let real = Real::open().map_err(usage)?;
    Ok(format!(
        "{}\n",
        Probe::of(&real, Path::new(folder), &tickets).to_json()
    ))
}

pub fn run(state_dir: &Path, rest: &[&str]) -> Reply {
    match rest {
        ["probe", folder] => probe(state_dir, folder),
        _ => Err(usage(
            "that is not how prw ticketboard is written: prw ticketboard probe <folder>",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_other_form_says_how_it_is_written() {
        for rest in [&[][..], &["probe"], &["probe", "a", "b"], &["board"]] {
            let line = run(Path::new("."), rest)
                .expect_err("not a form of prw ticketboard")
                .line;
            assert_eq!(
                line,
                "that is not how prw ticketboard is written: prw ticketboard probe <folder>"
            );
        }
    }
}
