use std::collections::HashMap;

use prw_activity::logs::Ask;
use prw_activity::sheet::Sheet;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_errors::Record;
use prw_sessions::learned::LearnedRules;
use prw_store::registry::Registry;
use prw_store::store::{Db, SqlResult, Store};
use prw_store::DbChange;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::error::Read;
use crate::learnedwrite::{LearnedEdit, LearnedWrite};
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct Reports;

impl Reports {
    fn failed(why: impl std::fmt::Display) -> (u16, Value) {
        (
            500,
            json!({"ok": false, "error": "failed", "message": why.to_string()}),
        )
    }

    fn panel(state_dir: &StateDir, message: Option<&str>) -> (u16, Value) {
        let read = Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .and_then(|conn| prw_errors::Record::list(&conn, true).map_err(Read::from));
        match read {
            Err(why) => Self::failed(why),
            Ok(records) => {
                let (open, worst) = prw_errors::Record::summary(&records);
                (
                    200,
                    json!({
                        "ok": true,
                        "message": message,
                        "summary": {"open": open, "worst": worst},
                        "errors": records.iter().map(Record::json).collect::<Vec<_>>(),
                        "path": state_dir.db(),
                    }),
                )
            }
        }
    }

    pub fn errors(state_dir: &StateDir) -> (u16, Value) {
        Self::panel(state_dir, None)
    }

    pub fn acknowledge(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let ids: Option<Vec<String>> = request["ids"]
            .as_array()
            .filter(|ids| ids.iter().all(Value::is_string))
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| id.as_str().map(String::from))
                    .collect()
            });
        if request["all"] != true && ids.is_none() {
            return (
                400,
                json!({"ok": false, "message": "send {\"ids\": [...]} or {\"all\": true}"}),
            );
        }
        let ids = if request["all"] == true { None } else { ids };
        let done = runtime.write_blocking(Acknowledged { ids });
        match done {
            Err(why) => Self::failed(why),
            Ok(Err(why)) => Self::failed(why),
            Ok(Ok(0)) => Self::panel(&runtime.state_dir, Some("Nothing to acknowledge")),
            Ok(Ok(1)) => Self::panel(&runtime.state_dir, Some("Acknowledged 1 error")),
            Ok(Ok(done)) => Self::panel(
                &runtime.state_dir,
                Some(&format!("Acknowledged {done} errors")),
            ),
        }
    }

    pub fn health(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let fresh = ask.get("fresh").is_some_and(|v| v == "1");
        if fresh {
            Providers::look_again();
        }
        let found = prw_health::Health::answer(
            state_dir,
            registry,
            parts.host_or(),
            parts.sessions(),
            |dir| {
                prw_updates::Updates::of(
                    dir,
                    parts.git(),
                    parts.feed(),
                    parts.programs(),
                    parts.notifier(),
                )
                .failure()
            },
            fresh,
        );
        (200, found)
    }

    pub fn activity(state_dir: &StateDir, ask: &HashMap<String, String>) -> (u16, Value) {
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        let now = clock::now();
        let used = Providers::new(state_dir).used_clis();
        let repos = Settings::of(state_dir).watched();
        let learned = LearnedRules::activity_rows(state_dir, &repos);
        let mut sheet = Sheet {
            kind: get("kind"),
            repo: get("repo"),
            page: get("page"),
        }
        .answer_with(state_dir, now, &learned);
        sheet["models"] = Self::models_of_week(state_dir, now, &used);
        sheet["hasClaude"] = json!(used.contains(&Cli::Claude));
        (200, sheet)
    }

    pub fn learned_undo(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let rev_id = request["rev_id"].as_str().unwrap_or("").trim().to_string();
        if rev_id.is_empty() {
            return (400, json!({"ok": false, "message": "rev_id is required"}));
        }
        match runtime.write_blocking(LearnedWrite {
            state_dir: runtime.state_dir.clone(),
            edit: LearnedEdit::Undo { rev_id },
        }) {
            Ok(Ok(_)) => (
                200,
                json!({"ok": true, "message": "Undid learned rule change."}),
            ),
            Ok(Err(why)) => (400, json!({"ok": false, "message": why.line})),
            Err(why) => Self::failed(why),
        }
    }

    pub fn learned_promote(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let rev_id = request["rev_id"].as_str().unwrap_or("").trim().to_string();
        if rev_id.is_empty() {
            return (400, json!({"ok": false, "message": "rev_id is required"}));
        }
        let accept = request["accept"] == true;
        match runtime.write_blocking(LearnedWrite {
            state_dir: runtime.state_dir.clone(),
            edit: LearnedEdit::Promote { rev_id, accept },
        }) {
            Ok(Ok(Some(_))) => (
                200,
                json!({"ok": true, "message": "Moved rule to Every repo."}),
            ),
            Ok(Ok(None)) => (200, json!({"ok": true, "message": "Dismissed."})),
            Ok(Err(why)) => (400, json!({"ok": false, "message": why.line})),
            Err(why) => Self::failed(why),
        }
    }

    fn models_of_week(state_dir: &StateDir, now: i64, allowed: &[Cli]) -> Value {
        let passes = Store::open_read(&state_dir.db())
            .ok()
            .and_then(|conn| prw_sessions::usage::SessionUsage::passes(&conn).ok())
            .unwrap_or_default();
        json!(prw_usage::week::Group::lines(
            &passes,
            &prw_usage::units::all_logs(),
            now,
            allowed
        ))
    }

    pub fn logs_sheet(state_dir: &StateDir, query: &HashMap<String, String>) -> (u16, Value) {
        let Some(ask) = Ask::of(query) else {
            return (
                400,
                json!({"error": "which log? name=events or errors, and after or before as a number"}),
            );
        };
        let read = Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .and_then(|conn| {
                ask.answer(state_dir, &conn, clock::now())
                    .map_err(Read::from)
            });
        read.map_or_else(Self::failed, |found| (200, found))
    }
}

struct Acknowledged {
    ids: Option<Vec<String>>,
}

impl DbChange for Acknowledged {
    type Answer = SqlResult<usize>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        Record::acknowledge(db, self.ids.as_deref(), clock::now())
    }
}
