//! A private review with nothing left to answer closes its session at the next check, so it gives its place back. One
//! with open findings stays open for `reap` (`stay_open_minutes`) and is closed here the moment its last finding is
//! marked. A session whose terminal is open, or that works on a message since its pass ended, stays.

use prw_core::session::client::Client;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, Failure};
use prw_core::{keep, log};
use prw_pr::engine::Ctx;
use prw_pr::items::ItemRow;
use prw_sessions::{end::End, record::Record};

/// When the private pass of a PR ended, as seconds.
const ENDED: &str = "private-ended";

/// The sessions of a PR that close for its passes.
pub struct Close;

impl Close {
    /// The private pass of `key` ended now.
    pub fn pass_ended(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(ENDED, key, &ctx.now.to_string())
    }

    /// A new private pass starts: the last one's end no longer counts.
    pub fn pass_began(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(ENDED, key)
    }

    /// A review session that works on a message since its pass ended at `ended`.
    fn busy(session: &Record, ended: i64) -> bool {
        matches!(session.state.as_str(), "working" | "waits_for_approval")
            && session.event_at > ended
    }

    /// A session a start just placed: no pass ended since it began and it has not said a word yet, so it is not an older
    /// review to replace.
    fn fresh(session: &Record, ended: i64) -> bool {
        ended < session.began
            && (session.state == "starting"
                || (session.state == "working" && session.event_at == 0))
    }

    /// Someone has the session's terminal open.
    fn attached(state_dir: &StateDir, session: &Record) -> bool {
        Client::new(state_dir)
            .info(&session.host)
            .is_ok_and(|info| info["attached"] == true)
    }

    /// A session that stays open: its terminal is open, or it works on a message since its pass ended at `ended`.
    fn held(state_dir: &StateDir, session: &Record, ended: i64) -> bool {
        Self::busy(session, ended) || Self::attached(state_dir, session)
    }

    /// What keeps `session`, the other session of `key`, from closing for a review that is about to start, or `None` when
    /// it may close. A review session is held by a message since its pass ended or by an open terminal (see `held`). A
    /// session of another kind is held while it works, waits for an approval or for an answer, or has a terminal open;
    /// idle with nothing to wait for, its job has ended.
    pub fn blocked(state_dir: &StateDir, session: &Record, ended: i64) -> Option<&'static str> {
        if session.kind == Kind::Review {
            return if Self::busy(session, ended) || Self::fresh(session, ended) {
                Some("working")
            } else {
                Self::attached(state_dir, session).then_some("open_in_terminal")
            };
        }
        match session.state.as_str() {
            "idle" if !session.line.waits.is_empty() => Some("waits_for_answer"),
            "idle" => Self::attached(state_dir, session).then_some("open_in_terminal"),
            "waits_for_approval" => Some("waits_for_approval"),
            _ => Some("working"),
        }
    }

    /// Closes `session`, the older review session of `key` or the session of another kind whose job has ended, for the
    /// review that is about to start. Not when it is held (see `blocked`). True when it is closed.
    pub fn replace(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        id: &str,
    ) -> Result<bool, Failure> {
        let Some(session) = Record::get(ctx.conn, id)
            .map_err(refused)?
            .filter(|session| session.pr == key)
        else {
            return Ok(false);
        };
        let ended = keep::Keep::on(ctx.conn)
            .note_get(ENDED, key)?
            .and_then(|at| at.parse::<i64>().ok())
            .unwrap_or_default();
        if Self::blocked(state_dir, &session, ended).is_some() {
            return Ok(false);
        }
        End::of(state_dir)
            .close(ctx.conn, &session)
            .map_err(refused)?;
        let short = crate::short::Kind::of(ctx.conn, key).map(|(kind, _)| kind.noun);
        log::action(&format!(
            "{key}: {id} closed: {}",
            Self::why_closed(session.kind, short)
        ));
        Ok(true)
    }

    /// What the log says closed a session: a newer review, or the short pass (named) that is about to start.
    fn why_closed(kind: Kind, short: Option<&str>) -> String {
        match (kind, short) {
            (Kind::Review, Some(noun)) => format!("replaced by the {noun}"),
            (Kind::Review, None) => "replaced by a newer review".into(),
            _ => "its job ended, the review starts".into(),
        }
    }

    /// The live session that keeps the review of `key` from starting and why, as the card says it: {session, state, at},
    /// `at` the latest word heard from it. None when nothing holds it or the holder closes for the review.
    pub fn blocker(
        ctx: &Ctx,
        state_dir: &StateDir,
        key: &str,
    ) -> Result<Option<serde_json::Value>, Failure> {
        let ended = keep::Keep::on(ctx.conn)
            .note_get(ENDED, key)?
            .and_then(|at| at.parse::<i64>().ok())
            .unwrap_or_default();
        Ok(Record::live(ctx.conn)
        .map_err(refused)?
        .into_iter()
        .filter(|session| session.pr == key && session.kind != Kind::Chat)
        .find_map(|session| {
            Self::blocked(state_dir, &session, ended).map(|state| {
                serde_json::json!({
                    "session": session.id, "state": state,
                    "at": prw_core::clock::stamp(if session.event_at > 0 { session.event_at } else { session.began }),
                })
            })
        }))
    }

    /// Closes the session of `key` if its private pass ended with nothing left to answer.
    pub fn check(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<(), Failure> {
        let Some(ended) = keep::Keep::on(ctx.conn)
            .note_get(ENDED, key)?
            .and_then(|at| at.parse::<i64>().ok())
        else {
            return Ok(());
        };
        let Some(session) = Record::of_pr(ctx.conn, key)
            .map_err(refused)?
            .filter(|session| session.kind == Kind::Review)
        else {
            return Ok(());
        };
        // a pass that ended before this session began is an earlier one
        if ended < session.began {
            return Ok(());
        }
        if Self::held(state_dir, &session, ended)
            || !ctx.picture(key)?.mine
            || !ItemRow::open_findings(ctx, key)?.is_empty()
        {
            return Ok(());
        }
        End::of(state_dir)
            .close(ctx.conn, &session)
            .map_err(refused)?;
        log::action(&format!("{key}: {} closed: nothing to answer", session.id));
        Ok(())
    }

    /// `check` for every PR whose private pass ended and whose session still runs.
    pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        for session in Record::live(ctx.conn).map_err(refused)? {
            if session.kind == Kind::Review && !session.pr.is_empty() {
                Self::check(ctx, state_dir, &session.pr)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/closes.rs"]
mod tests;
