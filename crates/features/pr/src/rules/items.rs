use std::collections::HashSet;

use prw_core::state::{Event, State};
use prw_core::table::Who;
use prw_store::decision::{Change, Decision, Move};
use prw_types::failure::{refused, Failure};

use crate::engine::PR;
use crate::item::{Item, ItemEvent};
use crate::items::ItemRow;

pub struct OwnerSnap<'a> {
    pub pr: &'a str,
    pub item: &'a str,
    pub state_word: &'a str,
    pub kept_job: &'a str,
    pub yours: bool,
    pub job: &'a str,
    pub item_owners: &'a [String],
}

pub struct CloseItemSnap {
    pub key: String,
    pub state: Item,
    pub version: i64,
}

pub struct ItemsRule;

impl ItemsRule {
    pub fn refuse_another_owner(snap: &OwnerSnap<'_>) -> Result<(), Failure> {
        if !snap.yours && (snap.job.is_empty() || snap.kept_job != snap.job) {
            return Err(refused(format!(
                "{} does not own {}: {} is run by {}",
                if snap.job.is_empty() {
                    "no job"
                } else {
                    snap.job
                },
                snap.pr,
                snap.state_word,
                if snap.kept_job.is_empty() {
                    "nobody"
                } else {
                    snap.kept_job
                }
            )));
        }
        let named_here = snap.item_owners.iter().any(|owner| owner == snap.pr);
        if let Some(other) = snap.item_owners.first().filter(|_| !named_here) {
            return Err(refused(format!(
                "{} belongs to {other}, not {}",
                snap.item, snap.pr
            )));
        }
        Ok(())
    }

    pub fn decide_close_all(items: &[CloseItemSnap], pr: &str) -> Decision<()> {
        let changes = items
            .iter()
            .filter(|one| !one.state.has_ended())
            .map(|one| {
                Change::Move(Move {
                    tbl: Item::TABLE,
                    key: one.key.clone(),
                    event: ItemEvent::PrEnded.word(),
                    by: Who::App,
                    why: format!("{PR} {pr} ended"),
                    job_kind: None,
                    read: one.version,
                })
            })
            .collect();
        Decision {
            changes,
            actions: Vec::new(),
        }
    }

    pub fn filter_rows(
        mut rows: Vec<ItemRow>,
        existing: &HashSet<String>,
        keep_existing: bool,
    ) -> Vec<ItemRow> {
        rows.retain(|row| existing.contains(&row.item) == keep_existing);
        rows
    }
}

#[cfg(test)]
#[path = "tests/items.rs"]
mod tests;
