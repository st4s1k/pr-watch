use std::path::Path;

use prw_core::cli::limithit::{LimitHit, LimitSource};
use prw_core::cli::log::SessionLog;
use prw_core::cli::Cli;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_sessions::handover::{Continued, Handover};
use prw_sessions::launch::Launcher;
use prw_sessions::planhold::PlanHold;
use prw_sessions::planstop::PlanStop;
use prw_sessions::record::Record;
use prw_store::pass::PassEvent;
use prw_store::store::Db;
use prw_store::{door, keep};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::holds::Hold;
use crate::hung::Hung;
use crate::lockbody::StopCause;
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::screen::Screen;
use crate::session::SessionWords;
use crate::short;

const STOPPED: &str = "plan-stopped";

pub struct PlanLimit;

impl PlanLimit {
    pub fn until(conn: &Db, cli: Cli, now: i64) -> Result<Option<i64>, Failure> {
        PlanHold::until(conn, cli, now)
    }

    pub fn stopped_until(conn: &Db, key: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(STOPPED, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
    }

    pub fn forget(conn: &mut Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STOPPED, key)
    }

    #[cfg(test)]
    pub(crate) fn says(text: &str) -> bool {
        LimitHit::says(text)
    }

    #[cfg(test)]
    pub(crate) fn starts(line: &str) -> bool {
        LimitHit::starts(line)
    }

    #[cfg(test)]
    pub fn on_screen(lines: &[String]) -> Option<String> {
        LimitHit::on_screen(lines)
    }

    pub fn on_screen_for(cli: Cli, lines: &[String]) -> Option<LimitHit> {
        cli.provider().limit_hit(&LimitSource::Screen(lines))
    }

    fn met(ctx: &Ctx, screen: &Screen, key: &str) -> Result<Option<(Record, LimitHit)>, Failure> {
        let Some(session) = ReviewPass::of(key)
            .session(ctx)?
            .and_then(|id| id.parse().ok())
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
            .filter(|session| session.state != "ended")
        else {
            return Ok(None);
        };
        if let Some(log) = session
            .conversation
            .as_ref()
            .and_then(|id| SessionLog::of(session.cli, Path::new(&session.folder), id))
        {
            return Ok(LimitHit::last_in(&log).map(|hit| (session, hit)));
        }
        let lines = screen.lines(session.id.as_str());
        Ok(Self::on_screen_for(session.cli, &lines).map(|hit| (session, hit)))
    }

    pub fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        screen: &Screen,
        hung: &Hung,
        launcher: &Launcher,
    ) -> Result<(), Failure> {
        for cli in Cli::ALL {
            PlanHold::lift_expired(ctx.conn, state_dir, cli, ctx.now)?;
        }
        for key in ReviewPass::free_in(ctx, "running")? {
            let Some((session, hit)) = Self::met(ctx, screen, &key)? else {
                continue;
            };
            let stop = PlanStop::by(session.cli, hit, ctx.now);
            PlanHold::hold(ctx.conn, state_dir, &stop, ctx.now)?;
            match Handover::continue_on_other(launcher, ctx.conn, &session, ctx.now) {
                Continued::As(next_id) => {
                    ReviewPass::of(&key).set_session(ctx, next_id.as_str())?;
                    SessionWords::rebind_start(
                        ctx.conn,
                        &key,
                        session.id.as_str(),
                        next_id.as_str(),
                    )?;
                    log::action(&format!(
                        "{key}: {} hit its limit, continued as {next_id}",
                        session.cli.name()
                    ));
                    continue;
                }
                Continued::CouldNot { other, why } => {
                    log::action(&format!(
                        "{key}: {} hit its limit ({}), could not go on with {}: {why}",
                        session.cli.name(),
                        stop.said,
                        other.name()
                    ));
                }
                Continued::NotPossible => {}
            }
            Self::stop(ctx, hung, &key, stop.reset.at())?;
        }
        Ok(())
    }

    fn stop(ctx: &mut Ctx, hung: &Hung, key: &str, reset: i64) -> Result<(), Failure> {
        let began = door::Kept::read(ctx.conn, pass::PASS, key)?.map_or(ctx.now, |kept| kept.since);
        let review = ReviewPass::of(key);
        let by_hand = review.by_hand(ctx)?;
        let news = review.news(ctx)?;
        let short_pass = short::Kind::of(ctx.conn, key);
        hung.end_running(ctx, key, PassEvent::Hung, Who::App, StopCause::UsageLimit)?;
        keep::Keep::on(ctx.conn).note_put(STOPPED, key, &reset.to_string())?;
        if let Some((kind, due)) = &short_pass {
            review.queue_short(ctx, &kind.note(due))?;
        } else {
            review.queue(ctx)?;
        }
        if let Some(since) = &news {
            review.news_put(ctx, since)?;
        }
        let entry = Entry {
            at: began,
            lines: ctx.picture(key).map_or(0, |picture| picture.size),
            asked: if by_hand {
                Some(Entry::next_ask(ctx.conn)?)
            } else {
                None
            },
            short: short_pass.is_some(),
            ..Entry::default()
        };
        entry.put(ctx.conn, key)?;
        Hold::clear(ctx.conn, key)
    }
}

#[cfg(test)]
#[path = "tests/plan.rs"]
mod tests;
