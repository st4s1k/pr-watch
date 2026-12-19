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
use crate::rules::reread::{AppRoutes, OwnerRead, RereadRule, RereadSnap};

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

impl World {
    fn snap(&self, pr: &PullRequest, ctx: &Ctx) -> Result<RereadSnap, Failure> {
        let table = ctx.table()?;
        let picture = ctx.picture(pr.key())?;
        let def = table.state(pr.id()).copied();
        let owner_kind = def.and_then(|def| def.owner.session());
        let pick = picture.pick();
        let app_may = |to: Pr| PrEvent::between(table, pr.id(), to.id(), Who::App).is_some();
        let app_may_pick = app_may(pick);
        let app_may_your_call = app_may(Pr::YourCall);
        Ok(RereadSnap {
            pr_state: pr.state(),
            owner: OwnerRead {
                kind: owner_kind,
                alive: self.owner_alive,
                began: self.owner_began,
            },
            in_folder: self.in_folder.clone(),
            stopped_from: self.stopped_from.clone(),
            folder_head: self.folder_head.clone(),
            unsaved: self.unsaved,
            picture,
            routes: AppRoutes {
                pick: app_may_pick,
                your_call: app_may_your_call,
            },
        })
    }

    pub fn reread(&self, pr: &PullRequest, ctx: &Ctx) -> Result<Found<Pr>, Failure> {
        let table = ctx.table()?;
        let snap = self.snap(pr, ctx)?;
        Ok(RereadRule::reread(&snap, table))
    }

    pub fn before_your_call(&self, pr: &PullRequest, ctx: &Ctx) -> Result<Found<Pr>, Failure> {
        let table = ctx.table()?;
        let snap = self.snap(pr, ctx)?;
        Ok(RereadRule::before_your_call(&snap, table))
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
