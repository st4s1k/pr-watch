use prw_answers::actions::{MapTarget, StagesTarget};
use prw_answers::refusal::Refusal;
use prw_answers::stages::StagesAnswer;
use prw_cards::Which;
use prw_store::registry::Registry;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::error::Read;

pub struct MapRoutes;

impl MapRoutes {
    fn refuse_map(read: Result<Option<Value>, Read>) -> Result<Value, Refusal> {
        match read {
            Ok(Some(found)) => Ok(found),
            Ok(None) => Err(Refusal::not_found("Nothing is kept for this PR.")),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }

    pub fn reviewed_typed(
        state_dir: &StateDir,
        registry: &Registry,
        pr: &PrKey,
    ) -> Result<Value, Refusal> {
        Self::refuse_map(Self::review_read_key(state_dir, registry, &pr.to_string()))
    }

    fn review_read_key(
        state_dir: &StateDir,
        registry: &Registry,
        key: &str,
    ) -> Result<Option<Value>, Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        prw_cards::Card::all_in(&conn, registry, state_dir)
            .and_then(|cards| {
                let card = cards.iter().find(|card| card.key == key);
                card.map(|card| prw_cards::ReviewMap::new(card).json(&conn, &cards))
                    .transpose()
            })
            .map_err(Read::from)
    }

    pub fn map_typed(
        state_dir: &StateDir,
        registry: &Registry,
        target: &MapTarget,
    ) -> Result<Value, Refusal> {
        Self::refuse_map(Self::map_read_target(state_dir, registry, target))
    }

    pub fn stages_typed(
        state_dir: &StateDir,
        registry: &Registry,
        target: &StagesTarget,
    ) -> Result<StagesAnswer, Refusal> {
        let map = match target {
            StagesTarget::Review(pr) => Self::review_read_key(state_dir, registry, &pr.to_string()),
            StagesTarget::Pr(pr) => {
                Self::map_read_target(state_dir, registry, &MapTarget::Pr(pr.clone()))
            }
            StagesTarget::Ticket(ticket) => {
                Self::map_read_target(state_dir, registry, &MapTarget::Ticket(ticket.clone()))
            }
        };
        let found =
            Self::refuse_map(map.map(|map| {
                map.and_then(|map| prw_cards::Stages::of(&map, registry, clock::now()))
            }))?;
        serde_json::from_value(found).map_err(|why| Refusal::failed(why.to_string()))
    }

    fn map_read_target(
        state_dir: &StateDir,
        registry: &Registry,
        target: &MapTarget,
    ) -> Result<Option<Value>, Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        let (key, which) = match target {
            MapTarget::Ticket(ticket) => {
                if let Some(story) = (prw_tickets::StoryMap { story: ticket }).of(&conn) {
                    return Ok(Some(story));
                }
                (ticket.clone(), Which::Ticket)
            }
            MapTarget::Pr(pr) => (pr.to_string(), Which::Pr),
        };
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
