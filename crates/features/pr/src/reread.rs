//! A PR past its state's limit is read again from the world: its sessions, its folder and GitHub. `World` holds what
//! the first two say (the rebase crate gathers it, since this crate cannot read sessions); `PullRequest::reread`
//! decides, and writes what it found in words. Nothing parks.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::Failure;

use crate::engine::Ctx;
use crate::event::PrEvent;
use crate::pr::Pr;
use crate::request::PullRequest;

/// The note of what the read of a PR found (key: the PR): `<since of the stay>\t<words>`. One read for each stay.
pub const REREAD: &str = "reread";

/// What a PR's sessions and its folder say.
#[derive(Clone, Debug, Default)]
pub struct World {
    /// A live session of the state's owner kind works the PR.
    pub owner_alive: bool,
    /// A session of the owner's kind began on the PR since the stay began.
    pub owner_began: bool,
    /// Another live session in the PR's folder, as "<kind> session <id>".
    pub in_folder: Option<String>,
    /// The head a rebase stopped in the folder began from.
    pub stopped_from: Option<String>,
    /// The head the folder is at.
    pub folder_head: Option<String>,
    /// How many unsaved files the folder holds.
    pub unsaved: usize,
}

/// What the read found: it in words, and the state it says the PR is in when that is not the kept one.
#[derive(Clone, Debug)]
pub struct Found {
    pub words: String,
    pub to: Option<Pr>,
}

/// The note `Reread` keeps for one stay.
pub struct Reread;

impl Reread {
    /// What the read of the stay that began at `since` found, none while the stay was not read.
    pub fn said(conn: &Connection, key: &str, since: i64) -> Option<String> {
        let kept = keep::note_get(conn, REREAD, key).ok()??;
        let (at, words) = kept.split_once('\t')?;
        (at == since.to_string()).then(|| words.to_string())
    }

    /// Keep what the read of the stay that began at `since` found.
    pub fn keep(conn: &mut Connection, key: &str, since: i64, words: &str) -> Result<(), Failure> {
        keep::note_put(conn, REREAD, key, &format!("{since}\t{words}"))
    }
}

/// The first seven characters of a head.
fn short(head: &str) -> &str {
    head.get(..7).unwrap_or(head)
}

impl World {
    /// Read the PR again from this world. In order: a living owner decides by its own report, so there is no move; else
    /// the fresh pick from GitHub, when it is another state the app may send; else a state of a session that never
    /// began goes to Your call, when the table lets the app send that. The words name each thing found.
    pub fn reread(&self, pr: &PullRequest, ctx: &Ctx) -> Result<Found, Failure> {
        let table = ctx.table()?;
        let picture = ctx.picture(pr.key())?;
        let def = table.state(pr.id()).copied();
        let kind = def.and_then(|def| def.owner.session());
        let pick = picture.pick();
        let mut facts = Vec::new();
        if let Some(kind) = kind.filter(|_| !self.owner_alive) {
            let began = if self.owner_began {
                ""
            } else {
                " (none started)"
            };
            facts.push(format!("no {} session lives{began}", kind.word()));
        }
        if let Some(who) = &self.in_folder {
            facts.push(format!("{who} is in its folder"));
        }
        if let Some(from) = &self.stopped_from {
            let head = short(&picture.head);
            facts.push(if from == &picture.head {
                format!("a rebase is stopped there at GitHub's head {head}")
            } else {
                format!(
                    "a rebase is stopped there from {}, GitHub's head is {head}",
                    short(from)
                )
            });
        }
        if self.unsaved > 0 {
            let s = if self.unsaved == 1 { "" } else { "s" };
            facts.push(format!("{} unsaved file{s}", self.unsaved));
        }
        if let Some(at) = self.folder_head.as_ref().filter(|at| **at != picture.head) {
            facts.push(format!(
                "its folder is at {}, GitHub's head is {}",
                short(at),
                short(&picture.head)
            ));
        }
        let word = |state: Pr| table.state(state.id()).map_or(state.id(), |def| def.word);
        if pick != pr.state() {
            facts.push(format!("GitHub says {}", word(pick)));
        } else if kind.is_some() && !self.owner_alive {
            facts.push(format!("GitHub still says {}", word(pick)));
        }
        let words = if facts.is_empty() {
            "the world agrees".to_string()
        } else {
            facts.join(", ")
        };
        let app_may = |to: Pr| PrEvent::between(table, pr.id(), to.id(), Who::App).is_some();
        let to = if self.owner_alive {
            None
        } else if pick != pr.state() && app_may(pick) {
            Some(pick)
        } else if kind.is_some() && !self.owner_began && app_may(Pr::YourCall) {
            Some(Pr::YourCall)
        } else {
            None
        };
        Ok(Found { words, to })
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
