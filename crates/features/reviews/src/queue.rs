use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::hours_began;
use serde::{Deserialize, Serialize};

use crate::reviewrules::Rules;
use crate::rules::pass::ByHand;
use crate::time::Day;

const KIND: &str = "queue";
const ASKS: &str = "asks";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Waiting {
    pub pushes: bool,
    pub unanswered: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reads {
    #[default]
    WhatIsDue,
    Whole,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub at: i64,
    pub lines: u32,
    pub asked: Option<u64>,
    pub reads: Reads,
    pub placed: Option<u32>,
    pub retry: bool,
    pub short: bool,
    pub head: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub resume_head: String,
    pub said: String,
    pub event_at: i64,
    pub mine: bool,
    #[serde(flatten)]
    pub waiting: Waiting,
}

impl Entry {
    pub fn get(conn: &Db, key: &str) -> Result<Option<Entry>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(KIND, key)?
            .and_then(|text| serde_json::from_str(&text).ok()))
    }

    pub fn put(&self, conn: &mut Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(KIND, key, &serde_json::to_string(self).unwrap_or_default())
    }

    pub fn del(conn: &mut Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(KIND, key)
    }

    pub fn all(conn: &Db) -> Result<Vec<(String, Entry)>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes(KIND)?
            .into_iter()
            .filter_map(|(key, text)| Some((key, serde_json::from_str(&text).ok()?)))
            .collect())
    }
    pub fn seen(picture: &Picture, at: i64) -> Entry {
        Entry {
            at,
            lines: picture.size,
            head: picture.head_str().to_string(),
            said: Self::latest_said(picture),
            event_at: at,
            mine: picture.mine,
            waiting: Waiting {
                pushes: picture.mine
                    && picture.private_head.is_some()
                    && picture.private_head != picture.head,
                unanswered: picture.unanswered > 0,
            },
            ..Entry::default()
        }
    }

    pub fn look(&mut self, picture: &Picture, now: i64) {
        let said = Self::latest_said(picture);
        if self.head != picture.head_str() || (!picture.mine && self.said != said) {
            self.event_at = now;
        }
        self.head = picture.head_str().to_string();
        self.mine = picture.mine;
        self.said = said;
        self.waiting.unanswered = picture.unanswered > 0;
    }

    pub fn by_hand(&self) -> ByHand {
        match (self.reads, self.asked) {
            (Reads::Whole, _) => ByHand::Whole,
            (Reads::WhatIsDue, Some(_)) => ByHand::First,
            (Reads::WhatIsDue, None) => ByHand::No,
        }
    }

    pub fn ask_again(&mut self, conn: &mut Db, by_hand: ByHand) -> Result<(), Failure> {
        self.reads = match by_hand {
            ByHand::No | ByHand::First => Reads::WhatIsDue,
            ByHand::Whole => Reads::Whole,
        };
        self.asked = match by_hand {
            ByHand::No => None,
            ByHand::First | ByHand::Whole => Some(Self::next_ask(conn)?),
        };
        Ok(())
    }

    pub fn may_start(&self, background: bool) -> bool {
        background || self.asked.is_some()
    }

    pub(crate) fn goes_ahead_since(&self, rules: &Rules, now: i64) -> Option<i64> {
        if self.asked.is_some() || self.placed.is_some() || self.short || self.retry {
            return None;
        }
        if rules.max_wait == 0 || Day::hours_begin(rules.hours, now).is_some() {
            return None;
        }
        let since = self
            .at
            .max(self.quiet_until(rules.quiet).unwrap_or(self.at))
            .max(hours_began(rules.hours, now).unwrap_or(self.at));
        (now - since >= rules.max_wait).then_some(since)
    }

    pub fn quiet_until(&self, quiet: i64) -> Option<i64> {
        let waits =
            self.asked.is_none() && !self.retry && (self.waiting.pushes || self.waiting.unanswered);
        (waits && quiet > 0).then(|| (self.event_at + quiet).min(self.at + 3 * quiet))
    }

    fn latest_said(picture: &Picture) -> String {
        picture
            .said
            .iter()
            .map(|said| said.at.as_str())
            .max()
            .unwrap_or("")
            .to_string()
    }

    pub fn next_ask(conn: &mut Db) -> Result<u64, Failure> {
        let next = keep::Keep::on(conn)
            .note_get(ASKS, "count")?
            .and_then(|text| text.parse::<u64>().ok())
            .unwrap_or(0)
            + 1;
        keep::Keep::on(conn).note_put(ASKS, "count", &next.to_string())?;
        Ok(next)
    }

    pub(crate) fn in_order(
        mut entries: Vec<(String, Entry)>,
        rules: &Rules,
        now: i64,
    ) -> Vec<String> {
        let rank = |entry: &Entry| {
            if entry.asked.is_some() {
                0
            } else if entry.placed.is_some() {
                1
            } else if entry.goes_ahead_since(rules, now).is_some() {
                2
            } else if entry.short {
                5
            } else if entry.retry {
                4
            } else {
                3
            }
        };
        entries.sort_by_key(|(key, entry)| {
            let within = match rank(entry) {
                0 => (entry.asked.unwrap_or(0), 0),
                1 => (u64::from(entry.placed.unwrap_or(0)), 0),
                2 => (u64::try_from(entry.at).unwrap_or(0), u64::from(entry.lines)),
                _ => (u64::from(entry.lines), u64::try_from(entry.at).unwrap_or(0)),
            };
            (rank(entry), within, Self::tie(key, entry.mine))
        });
        entries.into_iter().map(|(key, _)| key).collect()
    }

    fn tie(key: &str, mine: bool) -> (String, i64) {
        let Ok(pr) = key.parse::<PrKey>() else {
            return (key.to_string(), 0);
        };
        let number = i64::try_from(pr.number().get()).unwrap_or(0);
        (pr.repo().to_string(), if mine { -number } else { number })
    }
}

#[cfg(test)]
#[path = "tests/queue.rs"]
mod tests;
