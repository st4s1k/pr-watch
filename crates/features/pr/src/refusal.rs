use prw_store::keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use serde::{Deserialize, Serialize};

pub const REFUSED: &str = "refused";

const TRIES: u32 = 2;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Refusal {
    pub why: String,
    pub head: String,
    pub tries: u32,
}

impl Refusal {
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

    pub fn yours(&self, head: &str) -> bool {
        self.head == head && self.tries >= TRIES
    }
}
