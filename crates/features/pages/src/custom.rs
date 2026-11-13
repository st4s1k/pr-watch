//! The custom intervals you saved: "Check PRs every" and "Merged PRs stay for" list the last three next to their
//! presets. Kept in the page's memory (`intervals.custom`, `{"check": [420]}`), as the folds are, never in config.json.

use prw_core::statedir::StateDir;
use prw_core::{clock, memory, store};
use prw_settings::fields;
use serde_json::{json, Value};

use crate::interval;
use crate::table::{self, Kind};
use crate::Error;

const KEY: &str = "intervals.custom";
/// How many custom values a list remembers.
const KEPT: usize = 3;
/// The kinds of interval that remember what was typed.
const KINDS: [&str; 2] = ["check", "merged"];

/// Per kind, the saved custom seconds, newest first.
#[derive(Default)]
pub struct CustomIntervals {
    kept: Vec<(String, Vec<i64>)>,
}

impl CustomIntervals {
    /// What the memory holds; a missing or unreadable row means none.
    pub fn read(state_dir: &StateDir) -> Self {
        let text = store::open(&state_dir.db())
            .ok()
            .and_then(|db| memory::get(&db, KEY).ok().flatten());
        let kept = text
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|all| all.as_object().cloned())
            .map(|all| {
                all.iter()
                    .map(|(kind, list)| {
                        let list = list.as_array().into_iter().flatten();
                        (kind.clone(), list.filter_map(Value::as_i64).collect())
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self { kept }
    }

    /// The custom seconds of `kind`, newest first; none for a kind that remembers nothing.
    pub fn of(&self, kind: &str) -> &[i64] {
        self.kept
            .iter()
            .find(|(name, _)| name == kind)
            .map_or(&[], |(_, list)| list)
    }

    /// Put in the custom values `saved` (config.json as saved) holds for this section's intervals: a value above 0 that
    /// no preset has goes first. True when the memory changed.
    pub fn keep_saved(&mut self, section: &str, saved: &Value) -> bool {
        let mut changed = false;
        for setting in table::of_section(section) {
            for part in setting.parts {
                let Kind::Time(kind) = part.kind else {
                    continue;
                };
                let at = part.key.split('.').fold(saved, |at, name| &at[name]);
                let Some(seconds) = fields::whole(at).filter(|s| *s > 0) else {
                    continue;
                };
                if !KINDS.contains(&kind) || interval::is_preset(kind, seconds) {
                    continue;
                }
                changed |= self.put(kind, seconds);
            }
        }
        changed
    }

    fn put(&mut self, kind: &str, seconds: i64) -> bool {
        let at = self.kept.iter().position(|(name, _)| name == kind);
        let at = at.unwrap_or_else(|| {
            self.kept.push((kind.to_string(), vec![]));
            self.kept.len() - 1
        });
        let list = &mut self.kept[at].1;
        let before = list.clone();
        list.retain(|kept| *kept != seconds);
        list.insert(0, seconds);
        list.truncate(KEPT);
        *list != before
    }

    pub fn save(&self, state_dir: &StateDir) -> Result<(), Error> {
        let all: serde_json::Map<String, Value> = self
            .kept
            .iter()
            .map(|(kind, list)| (kind.clone(), json!(list)))
            .collect();
        let mut db = store::open(&state_dir.db()).map_err(Error::CoreSaid)?;
        Ok(memory::set(
            &mut db,
            KEY,
            &Value::Object(all).to_string(),
            clock::now(),
        )?)
    }
}
