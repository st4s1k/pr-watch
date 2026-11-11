//! The ticket board plugin's reading as prw words: `prw ticketboard probe <folder>` says which service repo a folder
//! is and which story its branch is on. The plugin's own TypeScript reader moves here part by part.
pub mod checks;
pub mod facts;
#[cfg(test)]
pub mod fake;
pub mod locate;
pub mod real;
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
