use prw_core::config::Settings;
use prw_core::table::{StateDef, Who};
use prw_store::door::{self, Kept};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::engine::Ctx;
use crate::event::PrEvent;
use crate::late::Late;
use crate::pr::Pr;
use crate::request::PullRequest;

pub const REREAD: &str = "reread";

const LOOKING: &str = "\tlooking";

#[derive(Clone, Debug, Default)]
pub struct World {
    pub owner_alive: bool,
    pub owner_began: bool,
    pub in_folder: Option<String>,
    pub stopped_from: Option<String>,
    pub folder_head: Option<String>,
    pub unsaved: usize,
}

#[derive(Clone, Debug)]
pub struct Found<T> {
    pub words: String,
    pub to: Option<T>,
}

pub struct Reread;

impl Reread {
    fn note_key(tbl: &str, key: &str) -> String {
        format!("{tbl} {key}")
    }

    fn read(conn: &Db, tbl: &str, key: &str, since: i64) -> Option<(String, bool)> {
        let kept = keep::Keep::on(conn)
            .note_get(REREAD, &Self::note_key(tbl, key))
            .ok()??;
        let (at, words) = kept.split_once('\t')?;
        let looking = words.ends_with(LOOKING);
        let words = words.strip_suffix(LOOKING).unwrap_or(words);
        (at == since.to_string()).then(|| (words.to_string(), looking))
    }

    pub fn said(conn: &Db, tbl: &str, key: &str, since: i64) -> Option<String> {
        Self::read(conn, tbl, key, since).map(|(words, _)| words)
    }

    pub fn keep(
        conn: &mut Db,
        tbl: &str,
        key: &str,
        since: i64,
        words: &str,
    ) -> Result<(), Failure> {
        Self::put(conn, tbl, key, &format!("{since}\t{words}"))
    }

    pub fn keep_looking(
        conn: &mut Db,
        tbl: &str,
        key: &str,
        since: i64,
        words: &str,
    ) -> Result<(), Failure> {
        Self::put(conn, tbl, key, &format!("{since}\t{words}{LOOKING}"))
    }

    fn put(conn: &mut Db, tbl: &str, key: &str, value: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(REREAD, &Self::note_key(tbl, key), value)
    }

    pub fn due(
        conn: &Db,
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

fn short(head: &str) -> &str {
    head.get(..7).unwrap_or(head)
}

impl World {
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
        let head = short(picture.head_str());
        if let Some(from) = &self.stopped_from {
            facts.push(if from == picture.head_str() {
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
        if let Some(at) = self
            .folder_head
            .as_ref()
            .filter(|at| at.as_str() != picture.head_str())
        {
            facts.push(format!(
                "its folder is at {}, GitHub's head is {head}",
                short(at),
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
        } else if pr.state().lost_its_change(&picture) {
            Some(Pr::YourCall)
        } else if picture.sure() && pick != pr.state() && app_may(pick) {
            Some(pick)
        } else if kind.is_some() && !self.owner_began && app_may(Pr::YourCall) {
            Some(Pr::YourCall)
        } else {
            None
        };
        Ok(Found { words, to })
    }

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
