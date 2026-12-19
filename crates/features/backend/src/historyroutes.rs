use std::collections::{HashMap, HashSet};

use prw_cards::mineband::MineBand;
use prw_core::config::Settings;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::cards::CardRoutes;
use crate::error::Read;
use crate::historywrites::{HistoryFilled, HistorySaved};
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct HistoryRoutes;

impl HistoryRoutes {
    pub fn history(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let open = ask
            .get("open")
            .is_some_and(|value| value == "1" || value == "true");
        let now = clock::now();
        let open_keys: HashSet<String> =
            CardRoutes::read_state(state_dir, registry, parts, runtime)
                .ok()
                .map(|(_, answer)| {
                    MineBand::window(&answer, now)["cards"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|card| card["key"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
        let read = if open {
            if let Some(rt) = runtime {
                Self::read_history_live(state_dir, parts, rt, &open_keys, now)
            } else {
                Self::read_history(state_dir, parts, open, &open_keys, now)
            }
        } else {
            Self::read_history(state_dir, parts, open, &open_keys, now)
        };
        CardRoutes::answered(read)
    }

    fn read_history_live(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        rt: &AppRuntime,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> Result<Value, Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        let round = prw_loop::Steps::new(state_dir).shown()["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .unwrap_or(0);
        let hosts = Settings::of(state_dir).hosts();
        let kept = prw_cards::historyfind::HistoryFind::kept(&conn);
        let (found, changed) = match parts.host_or() {
            Ok(account) => {
                prw_cards::historyfind::HistoryFind::fetch_delta(kept, account, &hosts, round, now)
            }
            Err(_) => (kept, false),
        };
        let saved = HistorySaved {
            found: found.clone(),
            changed,
        };
        rt.write_blocking(saved)
            .unwrap_or_else(|why| Err(prw_types::failure::usage(why)))?;
        if parts.board().signed_in() {
            let missing = prw_cards::historylink::HistoryLink::missing_tickets(&conn)?;
            if !missing.is_empty() {
                let fills =
                    prw_cards::historylink::HistoryLink::fetch_tickets(parts.board(), &missing);
                if !fills.is_empty() {
                    rt.write_blocking(HistoryFilled { fills })
                        .unwrap_or_else(|why| Err(prw_types::failure::usage(why)))?;
                }
            }
        }
        let links = prw_cards::prlinks::PrLinks(&conn).all()?;
        let read = prw_store::claimed::Claims(&conn).read();
        Ok(prw_cards::historygroups::HistoryGroups::of(
            &found,
            &links,
            read.as_ref(),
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
    ) -> Result<Value, Read> {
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
    ) -> Result<Value, Read> {
        let round = prw_loop::Steps::new(state_dir).shown()["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .unwrap_or(0);
        let hosts = Settings::of(state_dir).hosts();
        let found = match parts.host_or() {
            Ok(account) if open => prw_cards::historyfind::HistoryFind {
                conn,
                account,
                hosts: &hosts,
                round,
                now,
            }
            .run(true)?,
            _ => prw_cards::historyfind::HistoryFind::kept(conn),
        };
        if open {
            let board = parts.board().signed_in().then(|| parts.board());
            prw_cards::historylink::HistoryLink { conn, board }.run(&found)?;
        }
        let links = prw_cards::prlinks::PrLinks(conn).all()?;
        let read = prw_store::claimed::Claims(conn).read();
        Ok(prw_cards::historygroups::HistoryGroups::of(
            &found,
            &links,
            read.as_ref(),
            open_keys,
            now,
        ))
    }
}
