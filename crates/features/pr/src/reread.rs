//! A key past its state's limit is read again from the world, once a stay. For a PR: its sessions, its folder and GitHub.
//! `World` holds what the first two say (`prw_push::world::WorldOf` gathers it, since this crate cannot read sessions);
//! `PullRequest::reread` decides, and writes what it found in words. Nothing parks. `Reread` is the note of the read and
//! the one owner of "is this key's read due", for a PR, a ticket's step, an item and a pass alike.
use prw_core::config::Settings;
use prw_core::door::{self, Kept};
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::table::{Registry, StateDef, Who};
use prw_core::wire::Failure;

use crate::engine::Ctx;
use crate::event::PrEvent;
use crate::late::Late;
use crate::pr::Pr;
use crate::request::PullRequest;

/// The note of what the read of a key found (key: `<table> <key>`): `<since of the stay>\t<words>`. One read for each
/// stay, except one that led to a look by the watch: it ends in `LOOKING` and is read again once that look is over.
pub const REREAD: &str = "reread";

/// The end of the note of a read that led to a look by the watch.
const LOOKING: &str = "\tlooking";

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

/// What the read found: it in words, and the state it says the key is in when that is not the kept one.
#[derive(Clone, Debug)]
pub struct Found<T> {
    pub words: String,
    pub to: Option<T>,
}

/// The note `Reread` keeps for one stay.
pub struct Reread;

impl Reread {
    fn note_key(tbl: &str, key: &str) -> String {
        format!("{tbl} {key}")
    }

    /// What the read of the stay that began at `since` found, and whether it led to a look by the watch; none while the
    /// stay was not read.
    fn read(conn: &Connection, tbl: &str, key: &str, since: i64) -> Option<(String, bool)> {
        let kept = keep::Keep::on(conn)
            .note_get(REREAD, &Self::note_key(tbl, key))
            .ok()??;
        let (at, words) = kept.split_once('\t')?;
        let looking = words.ends_with(LOOKING);
        let words = words.strip_suffix(LOOKING).unwrap_or(words);
        (at == since.to_string()).then(|| (words.to_string(), looking))
    }

    /// What the read of the stay that began at `since` found, none while the stay was not read.
    pub fn said(conn: &Connection, tbl: &str, key: &str, since: i64) -> Option<String> {
        Self::read(conn, tbl, key, since).map(|(words, _)| words)
    }

    /// Keep what the read of the stay that began at `since` found.
    pub fn keep(
        conn: &mut Connection,
        tbl: &str,
        key: &str,
        since: i64,
        words: &str,
    ) -> Result<(), Failure> {
        Self::put(conn, tbl, key, &format!("{since}\t{words}"))
    }

    /// Keep what the read found, and that the watch looks at the key: the stay is read again when that look is over, so
    /// a look that moved nothing is followed by another, up to the judge's limit.
    pub fn keep_looking(
        conn: &mut Connection,
        tbl: &str,
        key: &str,
        since: i64,
        words: &str,
    ) -> Result<(), Failure> {
        Self::put(conn, tbl, key, &format!("{since}\t{words}{LOOKING}"))
    }

    fn put(conn: &mut Connection, tbl: &str, key: &str, value: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(REREAD, &Self::note_key(tbl, key), value)
    }

    /// The key's row and state when its read is due: it is kept and not parked, its stay was not read yet (or its read
    /// led to a look that is over), its limit
    /// reads again, and it has lasted past that limit (`Late::state`, the one rule of a late key).
    pub fn due(
        conn: &Connection,
        reg: &Registry,
        tbl: &str,
        key: &str,
        auto_fix: bool,
        settings: &Settings,
        now: i64,
    ) -> Result<Option<(Kept, StateDef)>, Failure> {
        let Some(kept) = door::Kept::read(conn, tbl, key)?.filter(|kept| !kept.parked) else {
            return Ok(None);
        };
        let Some(def) = reg
            .table(tbl)
            .and_then(|table| table.state(&kept.state))
            .copied()
        else {
            return Ok(None);
        };
        if Self::read(conn, tbl, key, kept.since).is_some_and(|(_, looking)| !looking) {
            return Ok(None);
        }
        let late = Late::of(conn, auto_fix).state(tbl, key, kept.since, def, settings, now)?;
        Ok(late
            .filter(|lived| lived.limit.is_some_and(|limit| limit.rereads()))
            .map(|_| (kept, def)))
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
    pub fn reread(&self, pr: &PullRequest, ctx: &Ctx) -> Result<Found<Pr>, Failure> {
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
        if !picture.sure() {
            facts.push("GitHub has not answered on conflicts yet".into());
        } else if pick != pr.state() {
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
        } else if picture.sure() && pick != pr.state() && app_may(pick) {
            Some(pick)
        } else if kind.is_some() && !self.owner_began && app_may(Pr::YourCall) {
            Some(Pr::YourCall)
        } else {
            None
        };
        Ok(Found { words, to })
    }

    /// The read before the app itself puts the PR in Your call: `reread`, but a PR with nothing else to say goes to Your
    /// call, and a living owner keeps the PR, so its own report decides. The words are what the read found.
    pub fn before_your_call(&self, pr: &PullRequest, ctx: &Ctx) -> Result<Found<Pr>, Failure> {
        let found = self.reread(pr, ctx)?;
        let to = match found.to {
            None if self.owner_alive => None,
            None => Some(Pr::YourCall),
            other => other,
        };
        Ok(Found { to, ..found })
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
