use prw_types::failure::{usage, Failure};
use serde::{Deserialize, Serialize};

use crate::keep::Keep;
use crate::store::Connection;

const KIND: &str = "push-outcome";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushOutcome {
    pub at: i64,
    pub word: String,
    pub why: String,
    pub head: String,
}

impl PushOutcome {
    pub fn put(&self, conn: &Connection, key: &str) -> Result<(), Failure> {
        let value = serde_json::to_string(self).map_err(usage)?;
        Keep::on(conn).note_put(KIND, key, &value)
    }

    pub fn of(conn: &Connection, key: &str) -> Option<PushOutcome> {
        let value = Keep::on(conn).note_get(KIND, key).ok()??;
        serde_json::from_str(&value).ok()
    }
}
