use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde::{Deserialize, Serialize};

const LAST_PASS: &str = "review-pass";

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastPass {
    pub previous: String,
    pub recheck: bool,
    pub new: Vec<String>,
    pub fixed: Vec<String>,
}

impl LastPass {
    pub fn keep(&self, conn: &Db, key: &str) -> Result<(), Failure> {
        let text = serde_json::to_string(self).unwrap_or_default();
        keep::Keep::on(conn).note_put(LAST_PASS, key, &text)
    }

    pub fn of(conn: &Db, key: &str) -> Result<Option<Self>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(LAST_PASS, key)?
            .and_then(|text| serde_json::from_str(&text).ok()))
    }
}
