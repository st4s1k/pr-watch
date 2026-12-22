use std::fmt;

use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::Failure;
use prw_types::ticketkey::BadTicketKey;
use prw_types::TicketKey;

use crate::failure;
use crate::madealready::JUST_NOW;

const RELATES: &str = "Relates";

pub(crate) struct Related(Vec<TicketKey>);

impl Related {
    pub(crate) fn named(list: &str) -> Result<Self, BadTicketKey> {
        let mut keys: Vec<TicketKey> = Vec::new();
        for name in list.split(',').map(str::trim).filter(|k| !k.is_empty()) {
            let key = name.parse()?;
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        Ok(Self(keys))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn missing(
        self,
        board: &dyn TicketBoard,
        ticket: &TicketKey,
    ) -> Result<Self, Failure> {
        if self.is_empty() {
            return Ok(self);
        }
        let links = match board.read_ticket(ticket, TicketScope::Facts) {
            Ok(read) => read.links,
            Err(fail) => {
                let why = failure(fail);
                let said = format!("its links could not be read: {}", Self::bare(&why));
                return Err(Self::unfinished(ticket, why, &said));
            }
        };
        let there = |key: &TicketKey| {
            links
                .iter()
                .any(|link| link.link_type == RELATES && &link.key == key)
        };
        Ok(Self(self.0.into_iter().filter(|key| !there(key)).collect()))
    }

    pub(crate) fn link(&self, board: &dyn TicketBoard, ticket: &TicketKey) -> Result<(), Failure> {
        let mut said = Vec::new();
        let mut first = None;
        for key in &self.0 {
            if let Err(fail) = board.link_tickets(RELATES, ticket, key) {
                let why = failure(fail);
                said.push(format!("its link to {key} failed: {}", Self::bare(&why)));
                first.get_or_insert(why);
            }
        }
        first.map_or(Ok(()), |why| {
            Err(Self::unfinished(ticket, why, &said.join(", ")))
        })
    }

    fn bare(why: &Failure) -> &str {
        why.line.trim_end_matches('.')
    }

    fn unfinished(ticket: &TicketKey, mut why: Failure, said: &str) -> Failure {
        why.line = format!(
            "{ticket} is made, {said}. Run the same command again within {JUST_NOW} minutes \
             of making it: later it makes a second ticket."
        );
        why
    }
}

impl fmt::Display for Related {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keys: Vec<&str> = self.0.iter().map(TicketKey::as_str).collect();
        out.write_str(&keys.join(", "))
    }
}

#[cfg(test)]
#[path = "tests/related.rs"]
mod tests;
