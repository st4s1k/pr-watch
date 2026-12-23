use prw_core::cli::provider::Provider;
use prw_core::cli::reset::Reset;
use prw_core::cli::Cli;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_errors::Report;
use prw_pr::planwait::PlanWait;
use prw_store::check::Round;
use prw_store::fable::Fable;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::handover::{Continued, Handover};
use crate::launch::Launcher;
use crate::limitnotice::LimitNotice;
use crate::planstop::PlanStop;
use crate::record::Record;

const HOLD: &str = "plan-until";
const SOURCE: &str = "plan-limit";
const LIMIT_LINE: &str = "limit-line";

pub struct PlanHold;

impl PlanHold {
    pub fn handover_session(
        conn: &mut Db,
        launcher: &Launcher<'_>,
        session: &Record,
        now: i64,
    ) -> Option<String> {
        if !session.kind.waits_for_plan() {
            return None;
        }
        let stop = PlanStop::of(session).filter(|stop| stop.runs(now))?;
        Self::hold(conn, launcher.state_dir(), &stop, now).or_log("plan-until note");
        let continued = Handover::continue_on_other(launcher, conn, session, now);
        if !session.kind.on_ticket() && !session.pr.is_empty() {
            match &continued {
                Continued::As(_) => {
                    PlanWait::clear(conn, &session.pr).or_log("plan-wait clear");
                }
                Continued::NotPossible | Continued::CouldNot { .. } if !stop.is_fable_only() => {
                    PlanWait::keep(conn, &session.pr, now, stop.reset).or_log("plan-wait note");
                }
                Continued::NotPossible | Continued::CouldNot { .. } => {}
            }
        }
        let label = if session.kind.on_ticket() {
            session.key.to_string()
        } else {
            PrKey::shown_of(&session.pr)
        };
        let notice = LimitNotice {
            key: &label,
            stop: &stop,
            continued: &continued,
        };
        let line = notice.line()?;
        let notes = keep::Keep::on(conn);
        let last = notes.note_get(LIMIT_LINE, session.id.as_str());
        if matches!(last, Ok(Some(last)) if last == line) {
            return None;
        }
        notes
            .note_put(LIMIT_LINE, session.id.as_str(), &line)
            .or_log("limit line note");
        log::action(&line);
        Some(line)
    }

    pub fn handover_pr_sessions(
        round: &mut Round,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Vec<String> {
        let live = match Record::live(round.conn) {
            Ok(live) => live,
            Err(why) => {
                log::action(&format!(
                    "plan-wait: live sessions could not be read: {why}"
                ));
                return Vec::new();
            }
        };
        let launcher = Launcher::of(round.state_dir, sessions, programs, claude, notifier);
        live.iter()
            .filter(|one| one.kind.waits_for_plan() && !one.kind.on_ticket())
            .filter_map(|one| Self::handover_session(round.conn, &launcher, one, round.now))
            .collect()
    }
    pub fn until(conn: &Db, cli: Cli, now: i64) -> Result<Option<i64>, Failure> {
        let keep = keep::Keep::on(conn);
        let kept = keep.note_get(HOLD, cli.word())?.or_else(|| {
            cli.provider()
                .info()
                .has_local_usage_hold()
                .then(|| keep.note_get(HOLD, "all").ok().flatten())
                .flatten()
        });
        Ok(kept
            .and_then(|text| text.parse::<i64>().ok())
            .filter(|until| *until > now))
    }

    pub fn set(conn: &Db, cli: Cli, reset: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(HOLD, cli.word(), &reset.to_string())
    }

    pub fn hold(
        conn: &mut Db,
        state_dir: &StateDir,
        stop: &PlanStop,
        now: i64,
    ) -> Result<(), Failure> {
        let (cli, reset) = (stop.cli, stop.reset.at());
        if stop.is_fable_only() {
            return Fable::mark(conn, reset);
        }
        let held_until = Self::until(conn, cli, now)?.unwrap_or(now);
        if reset <= held_until {
            return Ok(());
        }
        Self::set(conn, cli, reset)?;
        let mut error = Report::new(
            &Self::source(cli),
            "warning",
            &format!("{}'s plan limit is reached", cli.name()),
        );
        error.detail = Some(stop.said.clone());
        error.fix_hint = Some(match stop.reset {
            Reset::Named(at) => format!(
                "Reviews and tickets go on by themselves after {}.",
                clock::utc_time(at)
            ),
            Reset::Guessed(at) => {
                format!("PR Watch tries again after {}.", clock::utc_time(at))
            }
        });
        error.send(state_dir);
        Ok(())
    }

    pub fn lift_expired(
        conn: &Db,
        state_dir: &StateDir,
        cli: Cli,
        now: i64,
    ) -> Result<(), Failure> {
        if Self::clear_expired(conn, cli, now)? {
            prw_errors::Record::recovered(state_dir, &Self::source(cli));
        }
        Ok(())
    }

    fn source(cli: Cli) -> String {
        cli.provider().info().log_source(SOURCE)
    }

    fn clear_expired(conn: &Db, cli: Cli, now: i64) -> Result<bool, Failure> {
        let keep = keep::Keep::on(conn);
        let legacy =
            cli.provider().info().has_local_usage_hold() && keep.note_get(HOLD, "all")?.is_some();
        let has_own = keep.note_get(HOLD, cli.word())?.is_some();
        if (has_own || legacy) && Self::until(conn, cli, now)?.is_none() {
            keep.note_del(HOLD, cli.word())?;
            if legacy {
                keep.note_del(HOLD, "all")?;
            }
            return Ok(true);
        }
        Ok(false)
    }
}

#[cfg(test)]
#[path = "tests/planhold.rs"]
mod tests;
