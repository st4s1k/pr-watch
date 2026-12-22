use prw_core::cli::reset::Reset;
use prw_core::cli::Cli;
use prw_errors::Report;
use prw_store::fable::Fable;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::planstop::PlanStop;

const HOLD: &str = "plan-until";
const SOURCE: &str = "plan-limit";

pub struct PlanHold;

impl PlanHold {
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
