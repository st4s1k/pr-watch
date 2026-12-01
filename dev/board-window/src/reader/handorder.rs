use super::items::Priority;
use super::Kept;
use crate::cmds::files::put_beside;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize, Deserialize)]
pub struct Dropped {
    pub id: String,
    pub level: Priority,
    pub ahead_of: Vec<String>,
}

#[derive(Default)]
pub struct HandOrder(Vec<Dropped>);

impl HandOrder {
    pub fn file(state: &Path, lane: &str) -> PathBuf {
        state.join(format!("order-{lane}.json"))
    }

    pub fn read(kept: &mut Kept, state: &Path, lane: &str) -> HandOrder {
        let drops = kept
            .json(&HandOrder::file(state, lane))
            .and_then(|v| serde_json::from_value(v).ok());
        HandOrder(drops.unwrap_or_default())
    }

    fn write(&self, state: &Path, lane: &str) -> Result<(), Error> {
        let text = serde_json::json!(self.0).to_string();
        put_beside(&HandOrder::file(state, lane), &format!("{text}\n"))
    }

    pub fn add(state: &Path, lane: &str, drop: Dropped) -> Result<(), Error> {
        let mut hand = HandOrder::read(&mut Kept::default(), state, lane);
        hand.0.push(drop);
        hand.write(state, lane)
    }

    pub fn forget(state: &Path, lane: &str, id: &str) -> Result<(), Error> {
        let mut hand = HandOrder::read(&mut Kept::default(), state, lane);
        let named = |d: &Dropped| d.id == id || d.ahead_of.iter().any(|x| x == id);
        if !hand.0.iter().any(named) {
            return Ok(());
        }
        hand.0.retain_mut(|d| {
            let before = d.ahead_of.len();
            d.ahead_of.retain(|x| x != id);
            d.id != id && (before == 0 || !d.ahead_of.is_empty())
        });
        hand.write(state, lane)
    }

    pub fn arrange<T>(&self, mut rows: Vec<(Priority, String, T)>) -> Vec<T> {
        rows.sort_by_key(|(level, ..)| Reverse(*level));
        for drop in &self.0 {
            let own =
                |(level, id, _): &(Priority, String, T)| *level == drop.level && *id == drop.id;
            let Some(from) = rows.iter().position(own) else {
                continue;
            };
            let at = if drop.ahead_of.is_empty() {
                rows.iter()
                    .rposition(|(level, ..)| *level == drop.level)
                    .map(|last| last + 1)
            } else {
                rows.iter()
                    .position(|(level, id, _)| *level == drop.level && drop.ahead_of.contains(id))
            };
            if let Some(at) = at {
                let row = rows.remove(from);
                rows.insert(at - usize::from(from < at), row);
            }
        }
        rows.into_iter().map(|(.., row)| row).collect()
    }
}
