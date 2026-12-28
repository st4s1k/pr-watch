use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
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
use prw_store::providerrefusal::ProviderRefusal;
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
const REFUSAL_SOURCE: &str = "provider-subscription";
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
        if let Some(refusal) = PlanStop::refusal_in_log(session) {
            return Self::handover_refusal(conn, launcher, session, &refusal, now);
        }
        let stop = if let Some(stop) = PlanStop::of(session).filter(|stop| stop.runs(now)) {
            stop
        } else {
            if !session.cli.provider().checks_screen_refusal() {
                return None;
            }
            let lines = launcher.screen_lines(session)?;
            if let Some(refusal) = PlanStop::refusal_on_screen(session, &lines) {
                return Self::handover_refusal(conn, launcher, session, &refusal, now);
            }
            PlanStop::on_screen(session, &lines, now).filter(|stop| stop.runs(now))?
        };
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
        let label = Self::label_of(session);
        let notice = LimitNotice {
            key: &label,
            stop: &stop,
            continued: &continued,
        };
        let line = notice.line()?;
        Self::note_limit_line(conn, session, line)
    }

    fn label_of(session: &Record) -> String {
        if session.kind.on_ticket() {
            session.key.to_string()
        } else {
            PrKey::shown_of(&session.pr)
        }
    }

    fn note_limit_line(conn: &Db, session: &Record, line: String) -> Option<String> {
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

    fn handover_refusal(
        conn: &mut Db,
        launcher: &Launcher<'_>,
        session: &Record,
        refusal: &str,
        now: i64,
    ) -> Option<String> {
        Self::record_refusal(conn, launcher.state_dir(), session.cli, refusal, now)
            .or_log("provider refusal note");
        let ended_why = format!(
            "{} cannot use its subscription: {refusal}",
            session.cli.name()
        );
        let continued = Handover::continue_on_other(launcher, conn, session, now);
        let label = Self::label_of(session);
        let line = match &continued {
            Continued::As(next_id) => {
                if !session.kind.on_ticket() && !session.pr.is_empty() {
                    PlanWait::clear(conn, &session.pr).or_log("plan-wait clear");
                }
                Record::end_as(conn, &session.id, &ended_why).or_log("end refused session");
                format!(
                    "{label}: {} cannot use its subscription ({refusal}), continued as {next_id}",
                    session.cli.name()
                )
            }
            Continued::CouldNot { other, why } => {
                crate::event::Event::clear_asking(conn, &session.id);
                Record::end_as(conn, &session.id, &ended_why).or_log("end refused session");
                launcher.end().finish(conn, &session.hosted());
                format!(
                    "{label}: {} cannot use its subscription ({refusal}), could not go on with {}: {why}",
                    session.cli.name(),
                    other.name()
                )
            }
            Continued::NotPossible => {
                crate::event::Event::clear_asking(conn, &session.id);
                Record::end_as(conn, &session.id, &ended_why).or_log("end refused session");
                launcher.end().finish(conn, &session.hosted());
                format!(
                    "{label}: {} cannot use its subscription ({refusal})",
                    session.cli.name()
                )
            }
        };
        Self::note_limit_line(conn, session, line)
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

    fn note_until(conn: &Db, key: &str, now: i64) -> Result<Option<i64>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(HOLD, key)?
            .and_then(|text| text.parse::<i64>().ok())
            .filter(|until| *until > now))
    }

    pub fn until_pool(conn: &Db, cli: Cli, pool: &str, now: i64) -> Result<Option<i64>, Failure> {
        let mut best = Self::note_until(conn, pool, now)?;
        if pool != cli.word() {
            if let Some(whole) = Self::note_until(conn, cli.word(), now)? {
                best = Some(best.map_or(whole, |prev| prev.max(whole)));
            }
        }
        if cli.provider().info().has_local_usage_hold() {
            if let Some(legacy) = Self::note_until(conn, "all", now)? {
                best = Some(best.map_or(legacy, |prev| prev.max(legacy)));
            }
        }
        Ok(best)
    }

    pub fn until_for(conn: &Db, cli: Cli, model: &str, now: i64) -> Result<Option<i64>, Failure> {
        let pool = cli.provider().usage_pool(model);
        Self::until_pool(conn, cli, pool, now)
    }

    pub fn until(conn: &Db, cli: Cli, now: i64) -> Result<Option<i64>, Failure> {
        Self::until_pool(conn, cli, cli.word(), now)
    }

    pub fn set(conn: &Db, cli: Cli, reset: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(HOLD, cli.word(), &reset.to_string())
    }

    pub fn set_pool(conn: &Db, pool: &str, reset: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(HOLD, pool, &reset.to_string())
    }

    pub fn refused(conn: &Db, cli: Cli) -> Result<Option<String>, Failure> {
        ProviderRefusal::active(conn, cli.word(), Providers::cached_account(cli).as_deref())
    }

    pub fn record_refusal(
        conn: &Db,
        state_dir: &StateDir,
        cli: Cli,
        why: &str,
        now: i64,
    ) -> Result<(), Failure> {
        ProviderRefusal::record(
            conn,
            cli.word(),
            why,
            Providers::cached_account(cli).as_deref(),
            now,
        )?;
        let mut error = Report::new(
            &cli.provider().info().log_source(REFUSAL_SOURCE),
            "error",
            &format!("{} cannot run: subscription ended", cli.name()),
        );
        error.detail = Some(why.to_string());
        error.fix_hint = Some(format!(
            "Renew your {} subscription or switch AI provider in Settings.",
            cli.name()
        ));
        error.send(state_dir);
        Ok(())
    }

    pub fn clear_refusal(conn: &Db, state_dir: &StateDir, cli: Cli) -> Result<(), Failure> {
        if ProviderRefusal::clear(conn, cli.word())? {
            prw_errors::Record::recovered(
                state_dir,
                &cli.provider().info().log_source(REFUSAL_SOURCE),
            );
        }
        Ok(())
    }

    pub fn hold(
        conn: &mut Db,
        state_dir: &StateDir,
        stop: &PlanStop,
        now: i64,
    ) -> Result<(), Failure> {
        let (cli, pool, reset) = (stop.cli, stop.pool, stop.reset.at());
        if stop.is_fable_only() {
            return Fable::mark(conn, reset);
        }
        let held_until = Self::until_pool(conn, cli, pool, now)?.unwrap_or(now);
        if reset <= held_until {
            return Ok(());
        }
        Self::set_pool(conn, pool, reset)?;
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
        let mut keys: Vec<&str> = vec![cli.word()];
        for &pool in cli.provider().usage_pools() {
            if !keys.contains(&pool) {
                keys.push(pool);
            }
        }
        if cli.provider().info().has_local_usage_hold() {
            keys.push("all");
        }
        let mut cleared_any = false;
        let mut any_active = false;
        for key in keys {
            if keep.note_get(HOLD, key)?.is_none() {
                continue;
            }
            if Self::note_until(conn, key, now)?.is_some() {
                any_active = true;
            } else {
                keep.note_del(HOLD, key)?;
                cleared_any = true;
            }
        }
        Ok(cleared_any && !any_active)
    }
}

#[cfg(test)]
#[path = "tests/planhold.rs"]
mod tests;
