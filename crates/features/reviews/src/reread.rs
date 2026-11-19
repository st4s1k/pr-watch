//! What the review owns past its limit is read again from the world, once a stay, at the check: a finding asked or
//! debated (its PR, a pass, a review session) and a paused pass (its session). It moves when the world says another
//! state, nothing parks, and a pass whose session ended is left to the review's settle. An item the table has no move
//! for the app to Your call is named and left to the watch.
use prw_core::check::Round;
use prw_core::config::Settings;
use prw_core::door;
use prw_core::log;
use prw_core::session::Kind;
use prw_core::state::State;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::{pass_active, Ctx, PASS, PR};
use prw_pr::item::{Item, ItemEvent};
use prw_pr::items::{split_key, PrItem, ITEM};
use prw_pr::reread::{Found, Reread as Said};
use prw_sessions::record::Record;

use crate::holds::Hold;
use crate::netcut::REASON as NETWORK;
use crate::pass::ReviewPass;

/// The read again, as a step of the check.
pub(crate) struct Reread;

impl Reread {
    pub(crate) fn run(round: &mut Round) {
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
                if let Err(why) = Self::each(ctx, &settings, tbl, &key) {
                    log::action(&format!("{key}: read again at its limit: {}", why.line));
                }
            }
        }
    }

    fn each(ctx: &mut Ctx, settings: &Settings, tbl: &str, key: &str) -> Result<(), Failure> {
        let due = Said::due(ctx.conn, ctx.reg, tbl, key, ctx.auto_fix, settings, ctx.now)?;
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
            line.push_str(&format!(", moved to {}", ctx.word(to)));
        }
        Said::keep(ctx.conn, tbl, key, kept.since, &found.words)?;
        log::action(&line);
        Ok(())
    }

    /// A finding asked or debated: done when its PR ended; else what holds it, in words. The table has no move of the
    /// app to Your call, so it stays (the watch takes it).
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
        if pass_active(ctx.conn, pr)? {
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

    /// A paused pass: says so when its session ended (the review's settle drops it); else what holds it, in words.
    fn pass(ctx: &mut Ctx, key: &str) -> Result<Found<&'static str>, Failure> {
        let pass = ReviewPass::of(key);
        let live = Record::live(ctx.conn).unwrap_or_default();
        let alive = pass
            .session(ctx)?
            .is_some_and(|id| live.iter().any(|one| one.id == id));
        if !alive {
            // the review's settle drops it, with its claims and its head note: one owner of that rule
            return Ok(Self::said(
                "its session ended, the review's settle ends the pass",
            ));
        }
        let holds = Hold::kept(ctx.conn, key)?;
        let held = match Hold::latest(&holds).map(|hold| hold.reason.as_str()) {
            Some("pause") => "paused by you".to_string(),
            Some(NETWORK) => "waits for the network".to_string(),
            Some(other) => format!("held by {other}"),
            None => "paused".to_string(),
        };
        let next = if pass.goes_on_next(ctx)? {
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
