use std::collections::HashMap;

use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::log::{self, OrLog};
use prw_pr::autofix::{self, FixOwner};
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::listed::Listed;
use prw_sessions::once::{self, Once};
use prw_sessions::owner::{Looked, Owner};
use prw_store::check::Round;
use prw_store::claimed;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::claim::Claim;
use crate::message::Open;
use crate::nudge::{Nudge, NUDGED};
use crate::rules::holder::{HolderRule, TellItemSnap};

pub(crate) const WAIT: i64 = 10 * 60;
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
        HolderRule::answer_words(takes, COMMANDS)
    }

    fn item_snaps(&self, ids: &[String]) -> Vec<TellItemSnap> {
        ids.iter()
            .map(|id| {
                let told_at = Self::told(self.conn, self.key, id);
                TellItemSnap {
                    id: id.clone(),
                    told_at,
                    answered: Self::answered(self.conn, self.key, id),
                    nudged: told_at
                        .is_some_and(|at| Nudge::when(self.conn, self.key, id, at).is_some()),
                }
            })
            .collect()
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

    pub fn silent(&self, holder: Option<&Listed>, open: &[String], now: i64) -> bool {
        let unreached = holder.and_then(|one| Once::unreached(self.conn, self.key, one));
        HolderRule::decide_silent(
            self.takes(),
            &self.item_snaps(open),
            unreached.as_ref(),
            now,
        )
    }

    pub fn hold(ctx: &mut Ctx, key: &str, held: bool, stay: i64) -> Result<(), Failure> {
        let decision =
            HolderRule::decide_hold(key, held, Self::since(ctx.conn, key), stay, ctx.now);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        Ok(())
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
        let mut current = Vec::with_capacity(open.len());
        for key in &open {
            let holder = match ctx.shared_picture(key) {
                Ok(picture) => Owner::of(key, picture.ticket.as_ref(), &picture.branch, git)
                    .by_in(&looked, ctx.conn, state_dir)?,
                Err(why) => {
                    log::action(&format!(
                        "{key}: who holds it stays as it was: {}",
                        why.line
                    ));
                    existing.get(key).cloned()
                }
            };
            current.push((key.clone(), holder));
        }
        let decision = HolderRule::marked_changes(&existing, &open, &current);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        Ok(())
    }

    pub fn take(ctx: &mut Ctx, key: &str, stay: i64) -> Result<(), Failure> {
        let kept = FixOwner::taken(ctx.conn, key)?;
        if kept.is_some_and(|at| at >= stay) {
            return Ok(());
        }
        FixOwner::set_taken(ctx.conn, key, ctx.now)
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
        let new = HolderRule::untolded(
            &Held {
                conn: ctx.conn,
                key,
                ticket: picture.ticket.as_ref(),
            }
            .item_snaps(&open.marks()),
        );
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
        let snaps = held.item_snaps(open);
        let suffix =
            ". Answer now, one command each: `ticket-workflow ack`, or `ticket-workflow settled <repo> <pr> <id> <outcome>` (fixed, no-code, no-change, not-mine).";
        let Some((decision, ids, text)) =
            HolderRule::decide_remind(key, one.waiting, held.takes(), &snaps, ctx.now, suffix)
        else {
            return;
        };
        let once = Once {
            state_dir,
            key,
            ids: &ids,
            one,
            link,
        };
        if once.rests(ctx.conn, ctx.now) {
            return;
        }
        let shell = Shell {
            reg: ctx.reg,
            now: ctx.now,
        };
        if let Err(why) = shell.apply_changes(ctx.conn, &decision.changes) {
            log::action(&format!("{key}: {}", ShellError::into_failure(why).line));
            return;
        }
        if let Err(why) = once.reach(ctx, &text) {
            log::action(&format!("{key}: {} was not reminded: {why}", one.name));
            for id in ids {
                keep::Keep::on(ctx.conn)
                    .note_del(NUDGED, &format!("{key}/{id}"))
                    .or_log("nudged note");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/holder.rs"]
mod tests;
