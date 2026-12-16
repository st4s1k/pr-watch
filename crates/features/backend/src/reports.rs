use std::collections::HashMap;

use prw_activity::logs::Ask;
use prw_activity::sheet::Sheet;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_errors::{Record, Report};
use prw_sessions::learned::LearnedRules;
use prw_store::registry::Registry;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::error::Read;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const START_HINT: &str = "Press Reload on its line. If it stays, quit PR Watch and open it again.";
const LATE_HINT: &str = "Reload the page. If it comes back, the card that broke needs a fix.";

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
        let all = request["all"] == true;
        let done = runtime.write_blocking(move |db| {
            let wanted = if all { None } else { ids.as_deref() };
            prw_errors::Record::acknowledge(db, wanted, clock::now())
        });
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

    pub fn page_error(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        let cut = |text: &str, most: usize| {
            text.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(most)
                .collect::<String>()
        };
        let message = cut(request["message"].as_str().unwrap_or("no message"), 300);
        let page = if request["page"] == "panel" {
            "The menu-bar panel"
        } else {
            "The page"
        };
        let late = request["late"] == true;
        let mut report = Report::new(
            "dashboard",
            "error",
            &format!(
                "{page} {}: {message}",
                if late {
                    "hit an error"
                } else {
                    "could not start"
                }
            ),
        );
        report.detail = request["stack"]
            .as_str()
            .map(|stack| stack.chars().take(4000).collect())
            .filter(|s: &String| !s.is_empty());
        report.fix_hint = Some(if late { LATE_HINT } else { START_HINT }.into());
        report.reporter = "the page".into();
        report.send(state_dir);
        (200, json!({"ok": true}))
    }

    pub fn health(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let fresh = ask.get("fresh").is_some_and(|v| v == "1");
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
        let state_dir = runtime.state_dir.clone();
        match runtime
            .write_blocking(move |db| LearnedRules::undo(db, &state_dir, &rev_id, clock::now()))
        {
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
        let state_dir = runtime.state_dir.clone();
        match runtime.write_blocking(move |db| {
            LearnedRules::resolve_promote(db, &state_dir, &rev_id, accept, clock::now())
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
