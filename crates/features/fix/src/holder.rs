use std::collections::HashMap;

use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::log;
use prw_pr::autofix;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::listed::Listed;
use prw_sessions::messenger::Messenger;
use prw_sessions::once::{self, Once};
use prw_sessions::owner::{Looked, Owner};
use prw_store::check::Round;
use prw_store::claimed;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::claim::Claim;
use crate::message::Open;
use crate::nudge::{Nudge, NUDGED};

const WAIT: i64 = 10 * 60;
pub const TOLD: &str = once::TOLD;
pub const SINCE: &str = autofix::HELD_SINCE;
const COMMANDS: &str = ", one command each: `ticket-workflow ack`, or `ticket-workflow settled <repo> <pr> <id> <outcome>` (fixed, no-code, no-change, not-mine).";

pub struct Held<'a> {
    pub conn: &'a Db,
    pub key: &'a str,
    pub ticket: Option<&'a prw_types::TicketKey>,
}

impl Held<'_> {
    fn answer(takes: bool) -> String {
        if takes {
            format!(" Answer within 10 minutes{COMMANDS} No answer, and PR Watch's own session takes the PR.")
        } else {
            format!(" Answer{COMMANDS}")
        }
    }

    fn at(conn: &Db, kind: &str, key: &str) -> Option<i64> {
        keep::Keep::on(conn).note_get(kind, key).ok()??.parse().ok()
    }

    pub fn told(conn: &Db, key: &str, id: &str) -> Option<i64> {
        let at = Once::at(conn, key, id)?;
        (at >= Self::since(conn, key)?).then_some(at)
    }

    pub fn since(conn: &Db, key: &str) -> Option<i64> {
        Self::at(conn, SINCE, key)
    }

    pub fn answered(conn: &Db, key: &str, id: &str) -> bool {
        let read = Self::at(conn, "read", &format!("{key}/{id}"));
        read.zip(Self::told(conn, key, id))
            .is_some_and(|(read, told)| read >= told)
    }

    fn takes(&self) -> bool {
        self.ticket
            .and_then(|ticket| claimed::Claims(self.conn).held(ticket))
            .is_none()
            && Claim::held(self.conn, self.key).is_ok_and(|claim| claim.is_none())
    }

    pub fn silent(&self, open: &[String], now: i64) -> bool {
        let Self { conn, key, .. } = *self;
        self.takes()
            && open.iter().any(|id| {
                Self::told(conn, key, id).is_some_and(|at| now - at >= WAIT)
                    && !Self::answered(conn, key, id)
            })
    }

    pub fn hold(ctx: &mut Ctx, key: &str, held: bool, stay: i64) -> Result<(), Failure> {
        match (held, Self::since(ctx.conn, key)) {
            (true, since) if since.is_none_or(|at| at < stay) => {
                keep::Keep::on(ctx.conn).note_put(SINCE, key, &ctx.now.to_string())
            }
            (false, Some(_)) => keep::Keep::on(ctx.conn).note_del(SINCE, key),
            _ => Ok(()),
        }
    }

    pub fn mark(round: &mut Round, git: Option<&dyn Git>) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        if let Err(why) = Self::marked(ctx, state_dir, git) {
            log::action(&format!("fix: {}", why.line));
        }
    }

    fn marked(ctx: &mut Ctx, state_dir: &StateDir, git: Option<&dyn Git>) -> Result<(), Failure> {
        let open = PullRequest::open_keys(ctx)?;
        Claim::clear_gone(ctx.conn, &open)?;
        let existing: HashMap<String, String> = keep::Keep::on(ctx.conn)
            .notes(autofix::HELD_BY)?
            .into_iter()
            .collect();
        let looked = Looked::default();
        for key in &open {
            let picture = ctx.picture(key)?;
            let holder = Owner::of(key, picture.ticket.as_ref(), &picture.branch, git)
                .by_in(&looked, ctx.conn, state_dir);
            match holder {
                Some(name) if existing.get(key) != Some(&name) => {
                    keep::Keep::on(ctx.conn).note_put(autofix::HELD_BY, key, &name)?;
                }
                None if existing.contains_key(key) => {
                    keep::Keep::on(ctx.conn).note_del(autofix::HELD_BY, key)?;
                }
                _ => {}
            }
        }
        for key in existing.keys() {
            if !open.contains(key) {
                keep::Keep::on(ctx.conn).note_del(autofix::HELD_BY, key)?;
            }
        }
        Ok(())
    }

    pub fn take(ctx: &mut Ctx, key: &str, stay: i64) -> Result<(), Failure> {
        let kept = keep::Keep::on(ctx.conn)
            .note_get(autofix::TAKEN, key)?
            .and_then(|at| at.parse::<i64>().ok());
        if kept.is_some_and(|at| at >= stay) {
            return Ok(());
        }
        keep::Keep::on(ctx.conn).note_put(autofix::TAKEN, key, &ctx.now.to_string())
    }

    pub fn tell(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        picture: &Picture,
        open: &Open,
        one: &Listed,
        link: &dyn Provider,
    ) {
        if one.waiting {
            return;
        }
        let new: Vec<String> = open
            .marks()
            .into_iter()
            .filter(|id| Self::told(ctx.conn, key, id).is_none())
            .collect();
        if new.is_empty() {
            return;
        }
        let text = open
            .clone()
            .only(&new, picture)
            .work(ctx, key, picture, None)
            + &Self::answer(
                Held {
                    conn: ctx.conn,
                    key,
                    ticket: picture.ticket.as_ref(),
                }
                .takes(),
            );
        Once {
            state_dir,
            key,
            ids: &new,
            one,
            link,
        }
        .send(ctx, &text);
    }

    pub fn remind(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        ticket: Option<&prw_types::TicketKey>,
        open: &[String],
        one: &Listed,
        link: &dyn Provider,
    ) {
        let held = Held {
            conn: ctx.conn,
            key,
            ticket,
        };
        if one.waiting || held.takes() {
            return;
        }
        let due: Vec<(&str, i64)> = open
            .iter()
            .filter_map(|id| Some((id.as_str(), Self::told(ctx.conn, key, id)?)))
            .filter(|&(id, at)| {
                ctx.now - at >= WAIT
                    && !Self::answered(ctx.conn, key, id)
                    && Nudge::when(ctx.conn, key, id, at).is_none()
            })
            .collect();
        let Some(earliest) = due.iter().map(|&(_, at)| at).min() else {
            return;
        };
        let ids: Vec<&str> = due.iter().map(|&(id, _)| id).collect();
        for &(id, at) in &due {
            let kept = format!("{at}:{}", ctx.now);
            if let Err(why) =
                keep::Keep::on(ctx.conn).note_put(NUDGED, &format!("{key}/{id}"), &kept)
            {
                log::action(&format!("{key}: {}", why.line));
                return;
            }
        }
        if let Err(why) = Messenger::of(state_dir, link).send(one, &Nudge::words(&ids, earliest)) {
            log::action(&format!("{key}: {} was not reminded: {why}", one.name));
            for (id, _) in due {
                let _ = keep::Keep::on(ctx.conn).note_del(NUDGED, &format!("{key}/{id}"));
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/holder.rs"]
mod tests;
