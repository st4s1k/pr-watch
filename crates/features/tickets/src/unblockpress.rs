use std::collections::HashSet;

use prw_core::jira::Fail;
use prw_core::log;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use serde_json::Value;

use crate::mover::{parse_key, Mover};
use crate::read;
use crate::standing::Slot;
use crate::Error;

const TODO_STATUS: &str = "To Do";

pub(crate) struct UnblockPress<'a> {
    pub board: Option<&'a dyn TicketBoard>,
}

impl UnblockPress<'_> {
    pub(crate) fn run(&self, key: &str) -> Result<String, Error> {
        let board = self
            .board
            .ok_or_else(|| Error::Refused("Jira is not signed in".to_string()))?;
        let refused = |why: Fail| Error::Refused(why.to_string());
        let ticket_key = parse_key(key).map_err(refused)?;
        board.clear_flagged(&ticket_key).map_err(refused)?;
        let ticket = board
            .read_ticket(&ticket_key, TicketScope::MoveState)
            .map_err(refused)?;
        if !ticket.status.name.trim().eq_ignore_ascii_case("blocked") {
            return Ok(format!("{key}: Flagged cleared in Jira"));
        }
        let slot = Slot {
            key,
            point: "unblock",
        };
        Mover { board }
            .to_status(slot, TODO_STATUS, "its blockers are cleared", None)
            .map_err(refused)
    }

    pub(crate) fn unflag_released(
        &self,
        rows: &[&Value],
        released: &HashSet<String>,
    ) -> Vec<String> {
        rows.iter()
            .filter(|row| {
                row["key"]
                    .as_str()
                    .is_some_and(|key| released.contains(key))
            })
            .filter_map(|row| self.clear_flag(row))
            .collect()
    }

    pub(crate) fn unflag_free(&self, row: &Value) -> Option<String> {
        if read::blockers(row).next().is_some() {
            return None;
        }
        self.clear_flag(row)
    }

    fn clear_flag(&self, row: &Value) -> Option<String> {
        let board = self.board?;
        let key = row["key"].as_str()?;
        if row["flagged"] != true {
            return None;
        }
        let line = match parse_key(key).and_then(|ticket_key| board.clear_flagged(&ticket_key)) {
            Ok(()) => format!("{key}: Flagged cleared in Jira"),
            Err(why) => format!("{key}: Flagged not cleared in Jira: {why}"),
        };
        log::action(&line);
        Some(line)
    }
}

#[cfg(test)]
#[path = "tests/unblockpress.rs"]
mod tests;
