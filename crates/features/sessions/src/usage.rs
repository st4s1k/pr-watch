use crate::Error;
use prw_core::check::Round;
use prw_core::claudecli::ClaudeCli;
use prw_core::notify::HostNotifier;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_usage::hold::Hold;
use prw_usage::Pass;

use crate::record::Record;

pub struct SessionUsage;

impl SessionUsage {
    pub fn passes(conn: &Connection) -> Result<Vec<Pass>, Failure> {
        let all = Record::all(conn).map_err(prw_core::wire::usage)?;
        Ok(all
            .into_iter()
            .filter(|session| session.kind != Kind::Mine)
            .map(|session| Pass {
                kind: session.kind.word().into(),
                claude: session.claude,
                began: session.since,
                live: session.state != "ended",
                ended: (session.state == "ended" && session.event == "end")
                    .then_some(session.event_at),
            })
            .collect())
    }

    pub(crate) fn keep_series(round: &mut Round) {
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
        kind: Kind,
        now: i64,
    ) -> Result<Option<String>, Error> {
        let passes = Self::passes(conn)?;
        let held = Hold::new(state_dir, &ClaudeCli, &HostNotifier).check(
            conn,
            kind.word(),
            now,
            &passes,
        )?;
        Ok(held.map(|held| held.refusal(now)))
    }
}
