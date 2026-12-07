use prw_store::keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use serde::{Deserialize, Serialize};

const RERUNS: &str = "rerun-of";

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Rerun {
    pub at: String,
    pub by: String,
    pub head: String,
    pub ok: bool,
    pub why: String,
}

impl Rerun {
    pub fn put(&self, conn: &mut Connection, pr: &str, check: &str) -> Result<(), Failure> {
        let text = serde_json::to_string(self).unwrap_or_default();
        keep::Keep::on(conn).note_put(RERUNS, &format!("{pr} {check}"), &text)
    }

    pub fn of(conn: &Connection, pr: &str) -> Result<Vec<(String, Rerun)>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes_under(RERUNS, &format!("{pr} "))?
            .into_iter()
            .filter_map(|(key, text)| {
                let check = key.strip_prefix(&format!("{pr} "))?.to_string();
                Some((check, serde_json::from_str(&text).ok()?))
            })
            .collect())
    }
}
