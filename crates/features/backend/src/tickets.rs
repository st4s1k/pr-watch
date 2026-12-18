use std::collections::HashMap;
use std::sync::Arc;

use prw_action::action::{TicketButton, TicketWord};
use prw_core::log::OrLog;
use prw_store::power::Power;
use prw_store::registry::Registry;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::lane::RuntimeLane;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct TicketRoutes;

impl TicketRoutes {
    pub fn tab(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        let value = match Store::open_read(&state_dir.db()) {
            Ok(conn) => {
                let mut answer = prw_tickets::Tab::answer(state_dir, &conn, parts.board());
                answer["checking"] = json!(Power::of(state_dir).checking(clock::now()));
                answer
            }
            Err(why) => json!({"ok": false, "message": why.to_string()}),
        };
        (200, value)
    }

    fn reading<'a>(
        parts: &'a dyn BackendParts,
        state_dir: &'a StateDir,
    ) -> prw_tickets::TicketRun<'a> {
        prw_tickets::TicketRun {
            git: None,
            branches: None,
            reads: None,
            ..parts.ticket_run(state_dir, None)
        }
    }

    pub fn tab_read(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "tab_read"
        )
        .entered();
        let at_once = request["now"] == true;
        let now = clock::now();
        let kept = runtime
            .reader()
            .map(|conn| prw_tickets::Check::read_kept(&conn))
            .unwrap_or_default();
        if at_once || !prw_tickets::Check::is_young(&kept, now) {
            let run = Self::reading(&*runtime.parts, &runtime.state_dir);
            let check = prw_tickets::Check { run: &run, now };
            if let Some(fetched) = check.fetch_now(&kept, runtime.parts.board()) {
                let state_dir = runtime.state_dir.clone();
                runtime
                    .write_blocking(move |conn| {
                        prw_tickets::Check::apply_fetched_at(&state_dir, now, conn, fetched);
                    })
                    .or_log("apply fetched tickets");
            }
        }
        Self::tab(&runtime.state_dir, &*runtime.parts)
    }

    pub fn moves_read_only(state_dir: &StateDir) -> (u16, Value) {
        match Store::open_read(&state_dir.db()) {
            Ok(mut conn) => (
                200,
                prw_tickets::Statuses {
                    state_dir,
                    board: None,
                }
                .shown(&mut conn, false),
            ),
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn moves(runtime: &AppRuntime, fresh: bool) -> (u16, Value) {
        let board = runtime.parts.board();
        let statuses = prw_tickets::Statuses {
            state_dir: &runtime.state_dir,
            board: board.signed_in().then_some(board),
        };
        match statuses.shown_in(&RuntimeLane(runtime), fresh) {
            Ok(found) => (200, found),
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn groups(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let keys = ask.get("keys").cloned().unwrap_or_default();
        match Store::open_read(&state_dir.db()) {
            Ok(conn) => {
                let asked: Vec<&str> = keys
                    .split(',')
                    .map(str::trim)
                    .filter(|key| !key.is_empty())
                    .collect();
                (
                    200,
                    prw_tickets::Tab::groups_of(state_dir, &conn, parts.board(), &asked),
                )
            }
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn comments(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let key = ask.get("key").cloned().unwrap_or_default();
        match Store::open_read(&state_dir.db()) {
            Ok(conn) => {
                let board = parts.board();
                prw_tickets::Comments {
                    key: &key,
                    board: board.signed_in().then_some(board),
                }
                .listed(&conn)
            }
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn claim_ask(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        let key = request["key"].as_str().unwrap_or_default();
        match Store::open_read(&state_dir.db()) {
            Ok(conn) => match prw_tickets::ClaimAsk::of(&conn, key) {
                Ok(body) => (200, body),
                Err(why) => (400, json!({"ok": false, "message": why.to_string()})),
            },
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn press(runtime: &AppRuntime, word: TicketWord, request: &Value) -> (u16, Value) {
        let button = TicketButton::parse(word, request);
        let key = button.key().to_string();
        let _guard = if key.is_empty() {
            None
        } else {
            match runtime.inflight.try_enter(&key) {
                Some(guard) => Some(guard),
                None => {
                    return (
                        409,
                        json!({"ok": false, "message": format!("{key}: already running")}),
                    );
                }
            }
        };
        let version = request["version"].clone();
        let whole = runtime
            .reader()
            .is_ok_and(|conn| prw_tickets::Press::whole(&conn, &button));
        let outcome = if whole {
            let state_dir = runtime.state_dir.clone();
            let parts = Arc::clone(&runtime.parts);
            let registry: Arc<Registry> = Arc::clone(&runtime.registry);
            let body = request.clone();
            match runtime.write_blocking(move |conn| {
                let button = TicketButton::parse(word, &body);
                prw_tickets::Press {
                    run: &parts.ticket_run(&state_dir, None),
                    reg: &registry,
                    now: clock::now(),
                }
                .run_whole(conn, parts.board(), &button)
            }) {
                Ok(outcome) => outcome,
                Err(why) => return (500, json!({"ok": false, "message": why.to_string()})),
            }
        } else {
            let run = runtime.parts.ticket_run(&runtime.state_dir, None);
            prw_tickets::Press {
                run: &run,
                reg: &runtime.registry,
                now: clock::now(),
            }
            .run_in(
                &RuntimeLane(runtime),
                runtime.parts.board(),
                button,
                &version,
            )
        };
        let (_, answer) = Self::tab(&runtime.state_dir, &*runtime.parts);
        let mut said = json!({"ok": outcome.is_ok(), "answer": answer});
        let line = outcome
            .as_ref()
            .map_or_else(ToString::to_string, Clone::clone);
        if outcome.is_err() {
            prw_core::log::action(&format!("tickets: {key} {} refused: {line}", word.as_str()));
        }
        if !line.is_empty() {
            said["message"] = json!(line);
        }
        let code = match outcome {
            Ok(_) => 200,
            Err(prw_tickets::Error::Stale) => 409,
            Err(_) => 400,
        };
        (code, said)
    }
}

#[cfg(test)]
#[path = "tests/tickets.rs"]
mod tests;
