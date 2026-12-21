use prw_cards::historyfind::HistoryFind;
use prw_cards::historylink::{HistoryLink, LinkFill};
use prw_store::store::Db;
use prw_store::DbChange;
use prw_types::failure::Failure;
use serde_json::Value;

pub(crate) struct HistorySaved {
    pub found: Value,
    pub view: Value,
    pub changed: bool,
}

impl DbChange for HistorySaved {
    type Answer = Result<bool, Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        if self.changed {
            HistoryFind::save(db, &self.found)?;
        }
        let linked = HistoryLink::sync_local(db, &self.view)?;
        Ok(self.changed || linked)
    }
}

pub(crate) struct HistoryFilled {
    pub fills: Vec<LinkFill>,
}

impl DbChange for HistoryFilled {
    type Answer = Result<(), Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        HistoryLink::apply_fills(db, &self.fills)
    }
}
