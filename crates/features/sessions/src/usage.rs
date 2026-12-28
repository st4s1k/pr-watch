use crate::Error;
use prw_answers::usage::UsageAnswer;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::notifier::Notifier;
use prw_core::session::Kind;
use prw_store::check::Round;
use prw_store::store::{self, Db, Store};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_usage::agy::{RealAgyUsage, SourceId};
use prw_usage::answer::Answer;
use prw_usage::hold::Hold;
use prw_usage::Pass;

use crate::record::Record;

pub struct SessionUsage;

impl SessionUsage {
    pub fn answer_typed(
        state_dir: &StateDir,
        claude: &dyn Provider,
        now: i64,
    ) -> Result<UsageAnswer, Error> {
        let mut conn =
            store::open(&state_dir.db()).or_else(|_| Store::open_read(&state_dir.db()))?;
        let passes = Self::passes(&conn)?;
        Ok(Answer::new(
            &mut conn,
            state_dir,
            claude,
            &RealAgyUsage,
            now,
            &passes,
            &prw_errors::ErrorLog,
        )
        .typed()?)
    }

    pub fn passes(conn: &Db) -> Result<Vec<Pass>, Failure> {
        let all = Record::all_rows(conn).map_err(prw_types::failure::usage)?;
        Ok(all
            .into_iter()
            .filter_map(|row| match row {
                Ok(session) => Some(Pass {
                    kind: session.kind.word().into(),
                    claude: session
                        .conversation
                        .as_ref()
                        .map_or_else(String::new, ToString::to_string),
                    cli: session.cli,
                    folder: session.folder,
                    began: session.since,
                    live: session.state != "ended",
                    ended: (session.state == "ended" && session.event == "end")
                        .then_some(session.event_at),
                }),
                Err(unread) => unread.pass,
            })
            .filter(|pass| pass.kind != Kind::Mine.word())
            .collect())
    }

    pub fn keep_series(round: &mut Round) {
        let kept = Self::passes(round.conn).and_then(|passes| {
            prw_usage::series::Series::keep_all(
                round.conn,
                round.state_dir,
                &RealAgyUsage,
                round.now,
                &passes,
            )
        });
        if let Err(why) = kept {
            prw_core::log::action(&format!("usage chart: {}", why.line));
        }
    }

    pub fn held(
        conn: &mut Db,
        state_dir: &StateDir,
        cli: Cli,
        kind: Kind,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Result<Option<String>, Error> {
        let model = Settings::of(state_dir).model_of(cli, kind.model_row()).name;
        let pick = prw_core::cli::pick::Pick {
            model,
            ..prw_core::cli::pick::Pick::plain(cli)
        };
        Self::held_pick(conn, state_dir, &pick, kind, now, claude, notifier)
    }

    pub fn held_pick(
        conn: &mut Db,
        state_dir: &StateDir,
        pick: &prw_core::cli::pick::Pick,
        kind: Kind,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Result<Option<String>, Error> {
        Ok(
            Self::held_pick_gate(conn, state_dir, pick, kind, now, claude, notifier)?
                .map(|held| held.refusal(now)),
        )
    }

    pub fn held_pick_gate(
        conn: &mut Db,
        state_dir: &StateDir,
        pick: &prw_core::cli::pick::Pick,
        kind: Kind,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Result<Option<prw_usage::held::Held>, Error> {
        if kind == Kind::Mine {
            return Ok(None);
        }
        let passes = Self::passes(conn)?;
        let source = SourceId::of_model(pick.cli, &pick.model);
        Ok(
            Hold::new(state_dir, claude, notifier, &prw_errors::ErrorLog)
                .with_agy(&RealAgyUsage)
                .check_for(conn, source, kind.word(), now, &passes)?,
        )
    }
}

#[cfg(test)]
#[path = "tests/usage.rs"]
mod tests;
