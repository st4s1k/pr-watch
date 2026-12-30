use prw_core::config::Settings;
use prw_core::log;
use prw_core::session::Kind;
use prw_core::state::State;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PASS, PR};
use prw_pr::item::{Item, ItemEvent};
use prw_pr::items::{split_key, PrItem, ITEM};
use prw_pr::reread::{Found, Reread as Said};
use prw_sessions::record::Record;
use prw_store::check::Round;
use prw_store::door;
use prw_store::pass::Pass;
use prw_types::failure::Failure;

use crate::holds::{Hold, Reason};
use crate::pass::ReviewPass;

pub struct Reread;

impl Reread {
    pub fn run(round: &mut Round) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        let settings = Settings::of(state_dir);
        for tbl in [ITEM, PASS] {
            let keys: Vec<String> = door::KeyState::list(ctx.conn, ctx.reg, Some(tbl))
                .unwrap_or_default()
                .into_iter()
                .map(|kept| kept.key)
                .collect();
            for key in keys {
                let pr = split_key(&key).map_or(key.as_str(), |(pr, _)| pr);
                if ctx.reg.is_running(pr) {
                    continue;
                }
                if let Err(why) = Self::each(ctx, &settings, tbl, &key) {
                    log::action(&format!("{key}: read again at its limit: {}", why.line));
                }
            }
        }
    }

    fn each(ctx: &mut Ctx, settings: &Settings, tbl: &str, key: &str) -> Result<(), Failure> {
        let due = Said::due(
            ctx.conn,
            ctx.reg,
            tbl,
            key,
            ctx.auto_work.fix,
            settings,
            ctx.now,
        )?;
        let Some((kept, _)) = due else {
            return Ok(());
        };
        let found = if tbl == ITEM {
            Self::item(ctx, key)?
        } else {
            Self::pass(ctx, key)?
        };
        let mut line = format!("{key}: read again at its limit: {}", found.words);
        if let Some(to) = found.to {
            let moved = format!(", moved to {}", ctx.word(to));
            line.push_str(&moved);
        }
        Said::keep(ctx.conn, tbl, key, kept.since, &found.words)?;
        log::action(&line);
        Ok(())
    }

    fn item(ctx: &mut Ctx, key: &str) -> Result<Found<&'static str>, Failure> {
        let Some((pr, item)) = split_key(key) else {
            return Ok(Self::said("its PR is not named in its key"));
        };
        let ended = door::Kept::read(ctx.conn, PR, pr)?
            .and_then(|kept| ctx.reg.table(PR)?.state(&kept.state).map(|def| def.end))
            .unwrap_or(false);
        if ended {
            let why = "read again at its limit: its PR ended";
            PrItem::of(pr, item)
                .machine(ctx.conn)?
                .advance(ItemEvent::PrEnded, Who::App)
                .why(why)
                .send(ctx.conn, ctx.reg, ctx.now)?;
            return Ok(Found {
                words: "its PR ended".into(),
                to: Some(Item::Done.def().id),
            });
        }
        if Pass::is_active(ctx.conn, pr)? {
            return Ok(Self::said("a review pass is coming"));
        }
        let live = Record::live(ctx.conn).unwrap_or_default();
        Ok(
            match live
                .iter()
                .find(|one| one.kind == Kind::Review && one.pr == pr)
            {
                Some(one) => Self::said(&format!("review session {} lives", one.id)),
                None => Self::said("no review pass is coming and no review session lives"),
            },
        )
    }

    fn pass(ctx: &mut Ctx, key: &str) -> Result<Found<&'static str>, Failure> {
        let pass = ReviewPass::of(key);
        let live = Record::live(ctx.conn).unwrap_or_default();
        let alive = pass
            .session(ctx)?
            .is_some_and(|id| live.iter().any(|one| one.id.as_str() == id));
        let goes_on = pass.goes_on(ctx)?.is_some();
        if !alive {
            return Ok(Self::said(if !pass.paused_by_you(ctx)? {
                "its session ended, the review's settle sends it on"
            } else if goes_on {
                "its session ended, it goes on in a new one at the next free worker"
            } else {
                "its session ended, it waits for your Resume"
            }));
        }
        let holds = Hold::kept(ctx.conn, key)?;
        let held = match Hold::latest(&holds).map(|hold| hold.reason) {
            Some(Reason::Pause) => "paused by you".to_string(),
            Some(Reason::Network) => "waits for the network".to_string(),
            Some(other) => format!("held by {}", other.as_str()),
            None => "paused".to_string(),
        };
        let next = if goes_on {
            ", goes on at the next free worker"
        } else {
            ""
        };
        Ok(Self::said(&format!(
            "its session lives, it is {held}{next}"
        )))
    }

    fn said<T>(words: &str) -> Found<T> {
        Found {
            words: words.into(),
            to: None,
        }
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
