use prw_core::log;
use prw_pr::engine::Ctx;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::act::Act;
use crate::lockbody::{Stop, StopCause};
use crate::pass::ReviewPass;
use crate::press::REVIEW_STOPPED;
use crate::queue::Entry;
use crate::runs::Runs;
use crate::short::Kind;

const LIMIT_STOP: &str = "pass-limit";
const STOP_WAITS: &str = "pass-stop-waits";

enum Retry {
    Now,
    OncePrIsRead(Failure),
}

pub struct Stops;

impl Stops {
    pub fn judge(ctx: &Ctx, key: &str, cause: StopCause) -> Result<Stop, Failure> {
        Ok(Stop {
            cause,
            again: Self::tries_again(ctx, key, cause)?,
        })
    }

    fn tries_again(ctx: &Ctx, key: &str, cause: StopCause) -> Result<bool, Failure> {
        Ok(Self::retry(ctx, key, cause)?.is_some())
    }

    fn retry(ctx: &Ctx, key: &str, cause: StopCause) -> Result<Option<Retry>, Failure> {
        if !cause.retries() || Kind::of(ctx.conn, key).is_some() {
            return Ok(None);
        }
        let tried = keep::Keep::on(ctx.conn).note_get(LIMIT_STOP, key)?;
        if tried.as_deref() == Some(Self::head(ctx, key)?.as_str()) {
            return Ok(None);
        }
        Ok(match Act::reviewable_read(ctx, key, true) {
            Ok(true) => Some(Retry::Now),
            Ok(false) => None,
            Err(why) => Some(Retry::OncePrIsRead(why)),
        })
    }

    fn head(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        Ok(match ReviewPass::of(key).head_read(ctx)? {
            Some(head) => head,
            None => ctx
                .picture(key)
                .map_or_else(|_| String::new(), |picture| picture.head_str().to_string()),
        })
    }

    pub fn record(ctx: &mut Ctx, key: &str, cause: StopCause) -> Result<bool, Failure> {
        let pass = ReviewPass::of(key);
        if Kind::of(ctx.conn, key).is_some() {
            Self::clean(ctx, key, cause)?;
            return Ok(false);
        }
        let step = Runs::last_step(ctx.conn, key);
        let picture = ctx.picture(key).ok();
        let mine = picture.as_ref().is_some_and(|p| p.mine);
        let head = Self::head(ctx, key)?;
        let claude = pass
            .session(ctx)?
            .and_then(|id| id.parse().ok())
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
            .and_then(|session| session.conversation)
            .map(|conv| conv.to_string())
            .unwrap_or_default();
        Runs::stopped(ctx, key, mine, &cause.short(step));
        if let Some(retry) = Self::retry(ctx, key, cause)? {
            let asked = pass.asked(ctx)?;
            let news = pass.news(ctx)?;
            keep::Keep::on(ctx.conn).note_put(LIMIT_STOP, key, &head)?;
            keep::Keep::on(ctx.conn).note_del(STOP_WAITS, key)?;
            match retry {
                Retry::Now => pass.queue(ctx)?,
                Retry::OncePrIsRead(why) => {
                    log::action(&format!(
                        "{key}: its review is tried again once its PR can be read: {}",
                        why.line
                    ));
                    pass.queue_unread(ctx)?;
                }
            }
            if let Some(since) = &news {
                pass.news_put(ctx, since)?;
            }
            let lines = picture.map_or(0, |p| p.size);
            let mut entry = Entry {
                at: ctx.now,
                lines,
                head,
                mine,
                retry: true,
                ..Entry::default()
            };
            entry.ask_again(ctx.conn, asked)?;
            entry.put(ctx.conn, key)?;
            return Ok(true);
        }
        Self::clean(ctx, key, cause)?;
        if cause.waits_for_a_push() && !head.is_empty() {
            Self::hold(ctx.conn, key, &head)?;
            if !mine
                && keep::Keep::on(ctx.conn)
                    .note_get(REVIEW_STOPPED, key)?
                    .is_none()
            {
                let note = serde_json::json!({"head": head, "claude": claude});
                keep::Keep::on(ctx.conn).note_put(REVIEW_STOPPED, key, &note.to_string())?;
            }
        }
        Ok(false)
    }

    fn clean(ctx: &mut Ctx, key: &str, cause: StopCause) -> Result<(), Failure> {
        let pass = ReviewPass::of(key);
        match cause {
            StopCause::UsageLimit => Ok(()),
            StopCause::PrOver => pass.ended_unreviewed(ctx),
            StopCause::TimeLimit
            | StopCause::NoAnswer
            | StopCause::AppError
            | StopCause::NewCommits
            | StopCause::Interrupted
            | StopCause::StopPressed
            | StopCause::Unknown => pass.stopped_on(ctx),
        }
    }

    pub fn hold(conn: &Db, key: &str, head: &str) -> Result<(), Failure> {
        if head.is_empty() {
            return Ok(());
        }
        keep::Keep::on(conn).note_put(STOP_WAITS, key, head)
    }

    pub fn waits(conn: &Db, key: &str, head: &str) -> Result<bool, Failure> {
        Ok(!head.is_empty()
            && keep::Keep::on(conn).note_get(STOP_WAITS, key)?.as_deref() == Some(head))
    }

    pub(crate) fn allow_one_more_try(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(LIMIT_STOP, key)
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        Self::allow_one_more_try(conn, key)?;
        keep::Keep::on(conn).note_del(STOP_WAITS, key)
    }
}

#[cfg(test)]
#[path = "tests/stops.rs"]
mod tests;
