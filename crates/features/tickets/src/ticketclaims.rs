use std::collections::{HashMap, HashSet};

use prw_store::claimed;
use prw_store::store::Db;
use prw_types::TicketKey;

pub struct TicketClaims {
    kept: HashSet<String>,
    stories: HashMap<String, TicketKey>,
}

impl TicketClaims {
    pub fn read(conn: &Db) -> Self {
        #[cfg(test)]
        crate::looks::Looks::claim_read();
        let claims = claimed::Claims(conn);
        Self {
            kept: claims
                .all()
                .unwrap_or_default()
                .into_iter()
                .map(|(key, _)| key.as_str().to_string())
                .collect(),
            stories: claims.stories(),
        }
    }

    pub fn held(&self, key: &str) -> bool {
        self.kept.contains(key)
            || self
                .stories
                .get(key)
                .is_some_and(|story| self.kept.contains(story.as_str()))
    }
}
