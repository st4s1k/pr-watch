use prw_core::cli::runson::RunsOn;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::{json, Value};

const SESSION_MODEL: &str = "session-model";

pub struct ModelNote;

impl ModelNote {
    pub fn keep(conn: &Db, session: &str, model: &RunsOn) -> Result<(), Failure> {
        let text = json!({"model": model.name, "effort": model.effort}).to_string();
        keep::Keep::on(conn).note_put(SESSION_MODEL, session, &text)
    }

    pub fn of(conn: &Db, session: &str) -> Option<RunsOn> {
        let text = keep::Keep::on(conn)
            .note_get(SESSION_MODEL, session)
            .ok()
            .flatten()?;
        let kept: Value = serde_json::from_str(&text).ok()?;
        Some(RunsOn {
            name: kept["model"].as_str().unwrap_or_default().to_string(),
            effort: kept["effort"].as_str().unwrap_or_default().to_string(),
        })
    }
}
