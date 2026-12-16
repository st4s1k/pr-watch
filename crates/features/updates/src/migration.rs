use std::fs;
use std::path::{Path, PathBuf};

use prw_store::keep::Keep;
use prw_store::store::{Db, Store};
use prw_types::computer::Computer;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::Value;

const DISMISSED_KEY: &str = "migration_plus_dismissed";

pub struct Migration;

impl Migration {
    pub fn jira_credentials_path() -> Option<PathBuf> {
        Computer::user_dir().map(|home| home.join(".config").join("jira").join("credentials"))
    }

    pub fn uses_plus_in_state(state_dir: &StateDir) -> bool {
        let db = state_dir
            .db()
            .is_file()
            .then(|| Store::open_read(&state_dir.db()).ok())
            .flatten();
        Self::uses_plus_features(state_dir, db.as_ref())
    }

    pub fn uses_plus_features(state_dir: &StateDir, db: Option<&Db>) -> bool {
        Self::uses_plus_features_at(state_dir, db, Self::jira_credentials_path().as_deref())
    }

    pub fn uses_plus_features_at(
        state_dir: &StateDir,
        db: Option<&Db>,
        jira_creds: Option<&Path>,
    ) -> bool {
        if jira_creds.is_some_and(Path::is_file) {
            return true;
        }
        if Self::config_uses_plus(state_dir) {
            return true;
        }
        db.is_some_and(Self::db_uses_plus)
    }

    fn non_empty_text(value: &Value) -> bool {
        value.as_str().is_some_and(|s| !s.trim().is_empty())
    }

    fn custom_text(value: &Value, default: &str) -> bool {
        value
            .as_str()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty() && s != default)
    }

    fn custom_jira_moves(value: &Value) -> bool {
        let Some(moves) = value.as_object() else {
            return false;
        };
        if moves.is_empty() {
            return false;
        }
        *value
            != serde_json::json!({
                "start": {"status": "In Progress", "how": "auto"},
                "pr": {"status": "Pending", "how": "auto"},
                "merge": {"status": "Closed", "how": "auto"},
                "story": {"status": "Ready to Test", "how": "ask"},
                "hand": {"status": "Pending", "how": "auto", "subtask": "close"}
            })
    }

    fn flag_on(value: &Value) -> bool {
        *value == Value::Bool(true) || value["on"] == Value::Bool(true)
    }

    fn config_uses_plus(state_dir: &StateDir) -> bool {
        let Ok(raw) = fs::read_to_string(state_dir.config()) else {
            return false;
        };
        let Ok(cfg) = serde_json::from_str::<Value>(&raw) else {
            return false;
        };
        if Self::non_empty_text(&cfg["jira_site"])
            || Self::non_empty_text(&cfg["jira_team"])
            || Self::custom_text(&cfg["tickets_dir"], "~/tickets")
            || Self::flag_on(&cfg["private_review"])
            || Self::flag_on(&cfg["auto_rebase"])
            || Self::flag_on(&cfg["auto_merge"])
        {
            return true;
        }
        let tickets = &cfg["tickets"];
        ["auto_plan", "auto_build", "auto_full"]
            .into_iter()
            .any(|key| tickets[key] == Value::Bool(true))
            || Self::non_empty_text(&tickets["testing_statuses"])
            || Self::custom_text(&tickets["open_up_to"], "Pending")
            || Self::custom_jira_moves(&tickets["jira_moves"])
    }

    fn db_uses_plus(db: &Db) -> bool {
        let queries = [
            "SELECT EXISTS(SELECT 1 FROM states WHERE tbl = 'ticket')",
            "SELECT EXISTS(SELECT 1 FROM pr_links)",
            "SELECT EXISTS(SELECT 1 FROM ticket_asks)",
            "SELECT EXISTS(SELECT 1 FROM staged)",
            "SELECT EXISTS(SELECT 1 FROM replies)",
        ];
        db.read(|rx| -> Result<bool, prw_store::store::SqlError> {
            for sql in queries {
                if rx
                    .query_row(sql, [], |row| row.get::<_, bool>(0))
                    .unwrap_or(false)
                {
                    return Ok(true);
                }
            }
            Ok(false)
        })
        .unwrap_or(false)
    }

    pub fn is_dismissed(db: &Db) -> bool {
        Keep::on(db)
            .serve_get(DISMISSED_KEY)
            .ok()
            .flatten()
            .as_deref()
            == Some("1")
    }

    pub fn dismiss(db: &Db) -> Result<(), Failure> {
        Keep::on(db).serve_put(DISMISSED_KEY, "1")
    }
}
