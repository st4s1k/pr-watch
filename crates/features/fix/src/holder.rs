//! Your session that holds a PR (`Owner::holder`) is told what waits on it, each item once by its own id, with the
//! words to answer. An item is told again in each new Fixing stay: a telling of an earlier stay or hold does not count.
//! A session at a prompt is not told: it cannot answer before you do, and hears of it at the first check after. An item
//! told and not answered (`prw ack` or `prw settled`) in 10 minutes lets the fix session take the PR, never while your
//! session waits at a prompt. Under a claim on the ticket or the PR the session is told the same, and the fix session never
//! takes the PR: the message says nothing of it. There the session is reminded once, 10 minutes after the telling.
//! `mark` keeps who holds each open PR, in any stage, once a check.

use prw_core::check::Round;
use prw_core::claimed;
use prw_core::keep;
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::autofix;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::listed::Listed;
use prw_sessions::messenger::Messenger;
use prw_sessions::once::{self, Once};
use prw_sessions::owner::Owner;

use crate::claim::Claim;
use crate::message::Open;
use crate::nudge::{Nudge, NUDGED};

/// Seconds an item told has to be answered before the fix session takes the PR.
const WAIT: i64 = 10 * 60;
/// When an item was told to the holder (key: `<pr>/<id>`).
pub const TOLD: &str = once::TOLD;
/// When the PR was first seen held by a session of yours or a claim (key: the PR).
pub const SINCE: &str = autofix::HELD_SINCE;
/// The words to answer with, after "Answer" or "Answer within 10 minutes".
const COMMANDS: &str = ", one command each: `prw ack`, or `prw settled <repo> <pr> <id> <outcome>` (fixed, no-code, no-change, not-mine).";

/// A PR (`key`) of `ticket` that a session of yours holds.
pub struct Held<'a> {
    pub conn: &'a Connection,
    pub key: &'a str,
    pub ticket: &'a str,
}

impl Held<'_> {
    /// How to answer what was told: with the takeover and its 10 minutes only when the fix session `takes` the PR.
    fn answer(takes: bool) -> String {
        if takes {
            format!(" Answer within 10 minutes{COMMANDS} No answer, and PR Watch's own session takes the PR.")
        } else {
            format!(" Answer{COMMANDS}")
        }
    }

    fn at(conn: &Connection, kind: &str, key: &str) -> Option<i64> {
        keep::Keep::on(conn).note_get(kind, key).ok()??.parse().ok()
    }

    /// When the item was told to the holder in this hold (`id` is a finding's id or a comment's mark: `Open::marks`).
    /// None: never, or in an earlier stay or hold.
    pub fn told(conn: &Connection, key: &str, id: &str) -> Option<i64> {
        let at = Once::at(conn, key, id)?;
        (at >= Self::since(conn, key)?).then_some(at)
    }

    /// When the PR was first seen held by a session of yours or a claim.
    pub fn since(conn: &Connection, key: &str) -> Option<i64> {
        Self::at(conn, SINCE, key)
    }

    /// Whether the holder answered the item after this hold's telling: `prw ack` reads it. An answer of an earlier
    /// stay does not count: the item was told again.
    pub fn answered(conn: &Connection, key: &str, id: &str) -> bool {
        let read = Self::at(conn, "read", &format!("{key}/{id}"));
        read.zip(Self::told(conn, key, id))
            .is_some_and(|(read, told)| read >= told)
    }

    /// Whether the fix session may take the PR from your session: never while a claim holds the ticket or the PR.
    fn takes(&self) -> bool {
        claimed::Claims(self.conn).held(self.ticket).is_none()
            && Claim::held(self.conn, self.key).is_ok_and(|claim| claim.is_none())
    }

    /// Whether an item told to the holder waited its 10 minutes with no answer at `now`; never under a claim on the
    /// ticket or the PR, where no fix session waits to take the PR.
    pub fn silent(&self, open: &[String], now: i64) -> bool {
        let Self { conn, key, .. } = *self;
        self.takes()
            && open.iter().any(|id| {
                Self::told(conn, key, id).is_some_and(|at| now - at >= WAIT)
                    && !Self::answered(conn, key, id)
            })
    }

    /// The PR is held (`held`) by a session of yours or a claim in the Fixing stay that began at `stay`: the time it was first seen
    /// is kept for the card, and starts over in a later stay.
    pub fn hold(ctx: &mut Ctx, key: &str, held: bool, stay: i64) -> Result<(), Failure> {
        match (held, Self::since(ctx.conn, key)) {
            (true, since) if since.is_none_or(|at| at < stay) => {
                keep::Keep::on(ctx.conn).note_put(SINCE, key, &ctx.now.to_string())
            }
            (false, Some(_)) => keep::Keep::on(ctx.conn).note_del(SINCE, key),
            _ => Ok(()),
        }
    }

    /// Once a check, before the switches: whoever holds each open PR, a session of yours or a claim, is kept under
    /// `HELD_BY` for the card and the limits, and the claims that are over go. A failure is logged as `fix: <line>`.
    pub(crate) fn mark(round: &mut Round) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        if let Err(why) = Self::marked(ctx, state_dir) {
            log::action(&format!("fix: {}", why.line));
        }
    }

    fn marked(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let open = PullRequest::open_keys(ctx)?;
        Claim::clear_gone(ctx.conn, &open)?;
        for key in &open {
            let picture = ctx.picture(key)?;
            let holder = Owner::of(key, &picture.ticket, &picture.branch).by(ctx.conn, state_dir);
            match holder {
                Some(name) => keep::Keep::on(ctx.conn).note_put(autofix::HELD_BY, key, &name)?,
                None => keep::Keep::on(ctx.conn).note_del(autofix::HELD_BY, key)?,
            }
        }
        for (key, _) in keep::Keep::on(ctx.conn).notes(autofix::HELD_BY)? {
            if !open.contains(&key) {
                keep::Keep::on(ctx.conn).note_del(autofix::HELD_BY, &key)?;
            }
        }
        Ok(())
    }

    /// The fix session takes the PR from its holder at `ctx.now`: the hold ends for the clock (once per stay).
    pub fn take(ctx: &mut Ctx, key: &str, stay: i64) -> Result<(), Failure> {
        let kept = keep::Keep::on(ctx.conn)
            .note_get(autofix::TAKEN, key)?
            .and_then(|at| at.parse::<i64>().ok());
        if kept.is_some_and(|at| at >= stay) {
            return Ok(());
        }
        keep::Keep::on(ctx.conn).note_put(autofix::TAKEN, key, &ctx.now.to_string())
    }

    /// Tell `one` the open items it was not told yet, once each; not while it waits at a prompt.
    pub fn tell(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        picture: &Picture,
        open: &Open,
        one: &Listed,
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
                    ticket: &picture.ticket,
                }
                .takes(),
            );
        Once {
            state_dir,
            key,
            ids: &new,
            one,
        }
        .send(ctx, &text);
    }

    /// Under a claim on `ticket` or the PR, remind `one` once of the `open` items told to it and not answered in 10 minutes: the
    /// fix session takes nothing there, so this is the second word. Not while it waits at a prompt.
    pub fn remind(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        ticket: &str,
        open: &[String],
        one: &Listed,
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
        if let Err(why) = Messenger::of(state_dir).send(one, &Nudge::words(&ids, earliest)) {
            log::action(&format!("{key}: {} was not reminded: {why}", one.name));
            for (id, _) in due {
                let _ = keep::Keep::on(ctx.conn).note_del(NUDGED, &format!("{key}/{id}"));
            }
        }
    }
}
