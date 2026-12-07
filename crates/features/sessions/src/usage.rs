use crate::Error;
use prw_core::check::Round;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::notifier::Notifier;
use prw_core::session::Kind;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_usage::hold::Hold;
use prw_usage::Pass;

use crate::record::Record;

pub struct SessionUsage;

impl SessionUsage {
    pub fn passes(conn: &Connection) -> Result<Vec<Pass>, Failure> {
        let all = Record::all(conn).map_err(prw_types::failure::usage)?;
        Ok(all
            .into_iter()
            .filter(|session| session.kind != Kind::Mine)
            .map(|session| Pass {
                kind: session.kind.word().into(),
                claude: session
                    .conversation
                    .as_ref()
                    .map_or_else(String::new, ToString::to_string),
                cli: session.cli,
                began: session.since,
                live: session.state != "ended",
                ended: (session.state == "ended" && session.event == "end")
                    .then_some(session.event_at),
            })
            .collect())
    }

    pub fn keep_series(round: &mut Round) {
        let kept = Self::passes(round.conn).and_then(|passes| {
            prw_usage::series::Series::keep(round.conn, round.state_dir, round.now, &passes)
        });
        if let Err(why) = kept {
            prw_core::log::action(&format!("usage chart: {}", why.line));
        }
    }

    pub fn held(
        conn: &mut Connection,
        state_dir: &StateDir,
        cli: Cli,
        kind: Kind,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Result<Option<String>, Error> {
        if !cli.provider().info().has_local_usage_hold() {
            return Ok(None);
        }
        let passes = Self::passes(conn)?;
        let held = Hold::new(state_dir, claude, notifier).check(conn, kind.word(), now, &passes)?;
        Ok(held.map(|held| held.refusal(now)))
    }
}
