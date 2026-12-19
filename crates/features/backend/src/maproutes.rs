use std::collections::HashMap;

use prw_cards::Which;
use prw_store::registry::Registry;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cards::CardRoutes;
use crate::error::Read;

pub struct MapRoutes;

impl MapRoutes {
    fn answered_map(read: Result<Option<Value>, Read>) -> (u16, Value) {
        match read {
            Ok(Some(found)) => (200, found),
            Ok(None) => (
                404,
                json!({"ok": false, "message": "Nothing is kept for this PR."}),
            ),
            Err(why) => CardRoutes::failed(why),
        }
    }

    pub fn reviewed(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        Self::answered_map(Self::review_read(state_dir, registry, ask))
    }

    fn review_read(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
    ) -> Result<Option<Value>, Read> {
        let number = ask
            .get("number")
            .and_then(|n| n.parse().ok())
            .unwrap_or_default();
        let key = ask
            .get("repo")
            .and_then(|repo| repo.parse().ok())
            .map_or_else(|| PrKey::empty(number), |repo| PrKey::new(repo, number))
            .to_string();
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        prw_cards::Card::all_in(&conn, registry, state_dir)
            .and_then(|cards| {
                let card = cards.iter().find(|card| card.key == key);
                card.map(|card| prw_cards::ReviewMap::new(card).json(&conn, &cards))
                    .transpose()
            })
            .map_err(Read::from)
    }

    pub fn map(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
        which: Which,
    ) -> (u16, Value) {
        Self::answered_map(Self::map_read(state_dir, registry, ask, which))
    }

    pub fn stages(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let map = if ask.contains_key("review") {
            Self::review_read(state_dir, registry, ask)
        } else {
            Self::map_read(state_dir, registry, ask, Which::Pr)
        };
        let read =
            map.map(|map| map.and_then(|map| prw_cards::Stages::of(&map, registry, clock::now())));
        Self::answered_map(read)
    }

    fn map_read(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
        which: Which,
    ) -> Result<Option<Value>, Read> {
        let (key, which) = if let Some(ticket) = ask.get("ticket") {
            (ticket.clone(), Which::Ticket)
        } else {
            let number = ask
                .get("number")
                .and_then(|n| n.parse().ok())
                .unwrap_or_default();
            let key = ask
                .get("repo")
                .and_then(|repo| repo.parse().ok())
                .map_or_else(|| PrKey::empty(number), |repo| PrKey::new(repo, number))
                .to_string();
            (key, which)
        };
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        if let Some(story) = ask
            .get("ticket")
            .and_then(|ticket| (prw_tickets::StoryMap { story: ticket }).of(&conn))
        {
            return Ok(Some(story));
        }
        let stopped = matches!(which, Which::Ticket)
            && prw_tickets::Button {
                conn: &conn,
                key: &key,
            }
            .stopped(state_dir, &prw_tickets::TicketPrs::read(&conn));
        which
            .map(&conn, registry, &key, stopped)
            .map_err(Read::from)
    }
}
