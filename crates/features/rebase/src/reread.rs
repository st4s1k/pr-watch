use std::fmt::Write as _;

use prw_core::log;
use prw_core::table::{StateDef, Who};
use prw_pr::call::{NEVER_WHOLE, REREAD_WHY};
use prw_pr::cutread::CutRead;
use prw_pr::engine::{Ctx, PASS, PR};
use prw_pr::pictures::Pictures;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_pr::reread::Reread as Said;
use prw_push::world::WorldOf;
use prw_push::yourcall::YourCall;
use prw_sessions::judge::Judge;
use prw_store::check::Round;
use prw_store::door;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::rebases::Rebases;

const OLD_PARK: &str = " minutes: parked";

#[derive(PartialEq, Eq)]
struct PassStamp {
    state: String,
    version: i64,
    since: i64,
}

impl PassStamp {
    fn read(conn: &Db, key: &str) -> Result<Option<Self>, Failure> {
        Ok(door::Kept::read(conn, PASS, key)?.map(|kept| Self {
            state: kept.state,
            version: kept.version,
            since: kept.since,
        }))
    }
}

pub struct Reread<'a> {
    pub parts: Rebases<'a>,
}

impl Reread<'_> {
    pub fn run(&self, round: &mut Round) {
        let keys: Vec<String> = Pictures::found(round.found)
            .iter()
            .map(|picture| picture.key.clone())
            .collect();
        let cut_prs = round.cut_prs;
        let ctx = &mut Ctx::of(round);
        for key in keys {
            Self::look(ctx, &key, |ctx, key| self.each(ctx, key));
        }
        for pr in cut_prs {
            Self::look(ctx, &pr.to_string(), Self::never_whole);
        }
    }

    fn look(ctx: &mut Ctx, key: &str, at: impl FnOnce(&mut Ctx, &str) -> Result<(), Failure>) {
        if ctx.reg.is_running(key) {
            return;
        }
        if let Err(why) = at(ctx, key) {
            log::action(&format!(
                "{}: read again at its limit: {}",
                PrKey::shown_of(key),
                why.line
            ));
        }
    }

    fn due(ctx: &Ctx, key: &str) -> Result<Option<(door::Kept, StateDef)>, Failure> {
        if Judge::watching(ctx.conn, key) {
            return Ok(None);
        }
        Said::due(
            ctx.conn,
            ctx.reg,
            PR,
            key,
            ctx.auto_work.fix,
            &ctx.settings,
            ctx.now,
        )
    }

    fn enter(ctx: &mut Ctx, pr: &PullRequest, to: Pr, why: &str) -> Result<(), Failure> {
        let mut moved = pr.enter(ctx, to, Who::App, why)?;
        PullRequest::take_waiting(ctx, pr.key(), &mut moved)
    }

    fn never_whole(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let Some(pr) = PullRequest::read(ctx, key)?.filter(PullRequest::is_merging) else {
            return Ok(());
        };
        if Self::due(ctx, key)?.is_none() {
            return Ok(());
        }
        let Some(cut) = CutRead::why_of(ctx.conn, key)? else {
            return Ok(());
        };
        let why = format!("{NEVER_WHOLE}{cut}");
        Db::write_step_in(
            ctx,
            |ctx| ctx.conn,
            |ctx| Self::enter(ctx, &pr, Pr::YourCall, &why),
        )?;
        log::action(&format!(
            "{}: {why}, moved to {}",
            PrKey::shown_of(key),
            ctx.word(Pr::YourCall.id())
        ));
        Ok(())
    }

    fn each(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        if let Some(kept) = door::Kept::read(ctx.conn, PR, key)? {
            if kept.parked && kept.why.ends_with(OLD_PARK) {
                door::ParkedLine {
                    tbl: PR,
                    key,
                    line: &kept.why,
                }
                .unpark(ctx.conn)?;
            }
        }
        let Some((kept, def)) = Self::due(ctx, key)? else {
            return Ok(());
        };
        let pass_before = PassStamp::read(ctx.conn, key)?;
        let pr = PullRequest::load(ctx, key)?;
        let pr_key: PrKey = key.parse()?;
        let world = WorldOf {
            pr: &pr_key,
            git: self.parts.git,
            checkouts: self.parts.checkouts(),
        }
        .read(ctx, def.owner.session(), kept.since)?;
        let found = world.reread(&pr, ctx)?;
        let line = Db::write_step_in(
            ctx,
            |ctx| ctx.conn,
            |ctx| -> Result<String, Failure> {
                let pass_now = PassStamp::read(ctx.conn, key)?;
                if pass_now != pass_before {
                    return Ok(format!(
                        "{}: read again at its limit: left as it is",
                        PrKey::shown_of(key)
                    ));
                }
                let mut line = format!(
                    "{}: read again at its limit: {}",
                    PrKey::shown_of(key),
                    found.words
                );
                if let Some(to) = found.to {
                    let why = format!("{REREAD_WHY}{}", found.words);
                    Self::enter(ctx, &pr, to, &why)?;
                    if to == Pr::YourCall {
                        YourCall::note_the_fact(ctx, key, world.unsaved > 0)?;
                    }
                    let _ = write!(line, ", moved to {}", ctx.word(to.id()));
                }
                Said::keep(ctx.conn, PR, key, kept.since, &found.words)?;
                Ok(line)
            },
        )?;
        log::action(&line);
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
