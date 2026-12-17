use prw_core::cli::Cli;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

const HOLD: &str = "plan-until";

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

    pub fn get(conn: &Db, cli: Cli) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(HOLD, cli.word())
    }

    pub fn set(conn: &Db, cli: Cli, reset: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(HOLD, cli.word(), &reset.to_string())
    }

    pub fn clear_expired(conn: &Db, cli: Cli, now: i64) -> Result<bool, Failure> {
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
