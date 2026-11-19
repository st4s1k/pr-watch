//! GitHub's refusal of a PR's merge: its words, the head it was refused at and how many tries that head had. One note
//! per PR (key: the PR); `prw-merge` writes it, the picture and the card read it. A refused merge is tried again once
//! per head: from the second refusal at one head it is yours.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde::{Deserialize, Serialize};

pub const REFUSED: &str = "refused";

/// Refusals at one head that make the merge yours.
const TRIES: u32 = 2;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Refusal {
    /// GitHub's answer; empty when it gave no words.
    pub why: String,
    pub head: String,
    /// Refusals at `head`.
    pub tries: u32,
}

impl Refusal {
    /// The refusal kept for `key`. An old plain-text note has no head: it counts as an earlier head.
    pub fn of(conn: &Connection, key: &str) -> Result<Option<Self>, Failure> {
        Ok(keep::Keep::on(conn).note_get(REFUSED, key)?.map(|text| {
            if text.starts_with('{') {
                serde_json::from_str(&text).unwrap_or_default()
            } else {
                Self {
                    why: text,
                    ..Self::default()
                }
            }
        }))
    }

    /// Count one more refusal at `head` (the first at a new head), and keep it.
    pub fn count(conn: &mut Connection, key: &str, head: &str, why: &str) -> Result<Self, Failure> {
        let before = Self::of(conn, key)?.filter(|kept| kept.head == head);
        let now = Self {
            why: why.to_string(),
            head: head.to_string(),
            tries: before.map_or(0, |kept| kept.tries) + 1,
        };
        let text = serde_json::to_string(&now).unwrap_or_default();
        keep::Keep::on(conn).note_put(REFUSED, key, &text)?;
        Ok(now)
    }

    pub fn forget(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(REFUSED, key)
    }

    /// Refused enough times at `head` that the merge is yours.
    pub fn yours(&self, head: &str) -> bool {
        self.head == head && self.tries >= TRIES
    }
}
