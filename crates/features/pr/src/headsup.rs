use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

const HEADS_UP: &str = "review-headsup";

pub struct HeadsUp(pub Vec<String>);

impl HeadsUp {
    pub fn keep(&self, conn: &Db, key: &str) -> Result<(), Failure> {
        let notes = keep::Keep::on(conn);
        if self.0.is_empty() {
            return notes.note_del(HEADS_UP, key);
        }
        let text = serde_json::to_string(&self.0).unwrap_or_default();
        notes.note_put(HEADS_UP, key, &text)
    }

    pub fn of(conn: &Db, key: &str) -> Result<Vec<String>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(HEADS_UP, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }
}
