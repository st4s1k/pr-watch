use std::collections::HashSet;

use prw_answers::history::HistoryAnswer;
use prw_answers::refusal::Refusal;
use prw_cards::mineband::MineBand;
use prw_core::config::Settings;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::cards::CardRoutes;
use crate::error::Read;
use crate::historywrites::{HistoryFilled, HistorySaved};
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct HistoryRoutes;

impl HistoryRoutes {
    pub fn history_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        open: bool,
    ) -> Result<HistoryAnswer, Refusal> {
        let now = clock::now();
        let open_keys: HashSet<String> = runtime
            .and_then(|rt| rt.fresh_slices()?.mine_keys.clone())
            .or_else(|| {
                CardRoutes::read_state(state_dir, registry, parts, runtime)
                    .ok()
                    .map(|(_, answer)| MineBand::keys(&answer.my_prs))
            })
            .unwrap_or_default()
            .into_iter()
            .collect();
        let read = if open {
            if let Some(rt) = runtime {
                Self::read_history_live(state_dir, parts, rt, &open_keys, now)
            } else {
                Self::read_history(state_dir, parts, open, &open_keys, now)
            }
        } else {
            Self::read_history(state_dir, parts, open, &open_keys, now)
        };
        read.map_err(|why| Refusal::failed(why.to_string()))
    }

    fn read_history_live(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        rt: &AppRuntime,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> Result<HistoryAnswer, Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        let round = prw_loop::Steps::new(state_dir).shown()["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .unwrap_or(0);
        let hosts = Settings::of(state_dir).hosts();
        let kept = prw_cards::historyfind::HistoryFind::kept(&conn);
        let (found, view, changed) = match parts.host_or() {
            Ok(account) => {
                let (found, changed) = if rt.history_tries.github.first_in(round) {
                    prw_cards::historyfind::HistoryFind::fetch_delta(
                        kept, account, &hosts, round, now,
                    )
                } else {
                    (kept, false)
                };
                let view = prw_cards::historyfind::HistoryFind::view(&found, account, &hosts, now);
                (found, view, changed)
            }
            Err(_) => (kept.clone(), kept, false),
        };
        let saved = HistorySaved {
            found,
            view: view.clone(),
            changed,
        };
        rt.write_blocking_quiet(saved)
            .unwrap_or_else(|why| Err(prw_types::failure::usage(why)))?;
        if parts.board().signed_in() {
            let missing = prw_cards::historylink::HistoryLink::missing_tickets(&conn)?;
            if !missing.is_empty() && rt.history_tries.jira.first_in(round) {
                let fills =
                    prw_cards::historylink::HistoryLink::fetch_tickets(parts.board(), &missing);
                if !fills.is_empty() {
                    rt.write_blocking_quiet(HistoryFilled { fills })
                        .unwrap_or_else(|why| Err(prw_types::failure::usage(why)))?;
                }
            }
        }
        let links = prw_cards::prlinks::PrLinks(&conn).all()?;
        let read = prw_store::claimed::Claims(&conn).read();
        Ok(prw_cards::historygroups::HistoryGroups::typed(
            &view,
            &links,
            read.as_deref(),
            open_keys,
            now,
        ))
    }

    fn read_history(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        open: bool,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> Result<HistoryAnswer, Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        Self::read_history_on(state_dir, &conn, parts, open, open_keys, now)
    }

    fn read_history_on(
        state_dir: &StateDir,
        conn: &Db,
        parts: &dyn BackendParts,
        open: bool,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> Result<HistoryAnswer, Read> {
        let round = prw_loop::Steps::new(state_dir).shown()["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .unwrap_or(0);
        let hosts = Settings::of(state_dir).hosts();
        let found = match parts.host_or() {
            Ok(account) => prw_cards::historyfind::HistoryFind {
                conn,
                account,
                hosts: &hosts,
                round,
                now,
            }
            .run(open)?,
            Err(_) => prw_cards::historyfind::HistoryFind::kept(conn),
        };
        if open {
            let board = parts.board().signed_in().then(|| parts.board());
            prw_cards::historylink::HistoryLink { conn, board }.run(&found)?;
        }
        let links = prw_cards::prlinks::PrLinks(conn).all()?;
        let read = prw_store::claimed::Claims(conn).read();
        Ok(prw_cards::historygroups::HistoryGroups::typed(
            &found,
            &links,
            read.as_deref(),
            open_keys,
            now,
        ))
    }
}

#[cfg(test)]
#[path = "tests/historyroutes.rs"]
mod tests;
