use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use prw_core::cli::providers::Providers;
use prw_firstrun::login::{CliLogin, Target};
use prw_settings::accounts::Accounts;
use prw_settings::apply::Apply;
use prw_settings::file::ConfigFile;
use prw_settings::githubtoken::GithubToken;
use prw_settings::jiralogin::JiraLogin;
use prw_settings::sectionview::SectionView;
use prw_store::store::Store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct AccountRoutes;

impl AccountRoutes {
    pub fn settings(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        sign_in_map: Option<&Mutex<BTreeMap<String, CliLogin>>>,
    ) -> (u16, Value) {
        let sign_ins: BTreeMap<String, Value> = sign_in_map.map_or_else(BTreeMap::new, |slot| {
            let mut map = slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut finished = Vec::new();
            let mut out = BTreeMap::new();
            for (key, login) in map.iter() {
                let state = login.state();
                if state["cancelled"] == json!(true) {
                    continue;
                }
                if state["done"] == json!(true) && state["ok"] == json!(true) {
                    finished.push(key.clone());
                    continue;
                }
                out.insert(key.clone(), state);
            }
            if !finished.is_empty() {
                Providers::clear_cache();
            }
            for key in finished {
                map.remove(&key);
            }
            out
        });
        (
            200,
            Accounts::of(
                state_dir,
                parts.git(),
                parts.host_or(),
                parts.programs(),
                parts.board(),
            )
            .answer(&sign_ins),
        )
    }

    pub fn fields(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let find = ask.get("find").cloned().unwrap_or_default();
        let jira = parts.board().signed_in();
        let names = if jira {
            Store::open_read(&state_dir.db())
                .map(|conn| prw_tickets::Statuses::kept_names(&conn))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        (
            200,
            SectionView::of(state_dir).answer_found(jira, &names, &find),
        )
    }

    pub fn set(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        let key = request["key"].as_str().unwrap_or_default();
        let done = Apply::of(state_dir).set(key, &request["value"], "window: settings");
        if done["ok"] == json!(true) {
            (
                200,
                json!({"ok": true, "message": "Saved.", "stamp": ConfigFile::of(state_dir).stamp()}),
            )
        } else {
            let message = done["errors"][key]
                .as_str()
                .or_else(|| {
                    done["errors"]
                        .as_object()
                        .and_then(|errors| errors.values().next())
                        .and_then(Value::as_str)
                })
                .unwrap_or("not saved");
            (
                400,
                json!({"ok": false, "message": message, "errors": done["errors"]}),
            )
        }
    }

    fn start_target(runtime: &AppRuntime, target: Target) -> (u16, Value) {
        let key = target.key();
        let mut slot = runtime
            .sign_in
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(running) = slot.get(&key) {
            let state = running.state();
            if state["done"] != json!(true) {
                return (200, json!({"ok": true, "signIn": state}));
            }
        }
        match CliLogin::start(runtime.parts.programs(), target) {
            Ok(login) => {
                let state = login.state();
                slot.insert(key, login);
                (200, json!({"ok": true, "signIn": state}))
            }
            Err(why) => (502, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn sign_in_target(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let raw = request["target"].as_str().unwrap_or_default();
        let Some(target) = Target::parse(raw) else {
            return (
                400,
                json!({"ok": false, "message": "unknown sign-in target"}),
            );
        };
        Self::start_target(runtime, target)
    }

    pub fn sign_in_code(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let raw = request["target"].as_str().unwrap_or_default();
        let Some(target) = Target::parse(raw) else {
            return (
                400,
                json!({"ok": false, "message": "unknown sign-in target"}),
            );
        };
        let key = target.key();
        let slot = runtime
            .sign_in
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(login) = slot.get(&key) else {
            return (
                400,
                json!({"ok": false, "message": format!("no sign-in is running for {key}")}),
            );
        };
        let sent = if request["enter"] == json!(true) {
            login.send_enter()
        } else {
            login.send_code(request["code"].as_str().unwrap_or_default())
        };
        match sent {
            Ok(()) => (200, json!({"ok": true, "signIn": login.state()})),
            Err(why) => (400, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn sign_in_cancel(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let raw = request["target"].as_str().unwrap_or_default();
        let Some(target) = Target::parse(raw) else {
            return (
                400,
                json!({"ok": false, "message": "unknown sign-in target"}),
            );
        };
        let key = target.key();
        let mut slot = runtime
            .sign_in
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(login) = slot.remove(&key) {
            login.cancel();
        }
        (200, json!({"ok": true, "message": "Cancelled."}))
    }

    pub fn github_token(parts: &dyn BackendParts, request: &Value) -> (u16, Value) {
        let host = request["host"].as_str().unwrap_or_default();
        let token = request["token"].as_str().unwrap_or_default();
        let (ok, message) = GithubToken::save(parts.host_or(), host, token);
        (
            if ok { 200 } else { 400 },
            json!({"ok": ok, "message": message}),
        )
    }

    pub fn access(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        (
            200,
            Accounts::of(
                state_dir,
                parts.git(),
                parts.host_or(),
                parts.programs(),
                parts.board(),
            )
            .access(),
        )
    }

    pub fn jira_test(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        request: &Value,
    ) -> (u16, Value) {
        let site = request["site"].as_str().unwrap_or_default();
        let email = request["email"].as_str().unwrap_or_default();
        let token = request["token"].as_str().unwrap_or_default();
        let (ok, message) = JiraLogin::test(state_dir, parts.board(), site, email, token);
        (
            if ok { 200 } else { 400 },
            json!({"ok": ok, "message": message}),
        )
    }

    pub fn jira_login(parts: &dyn BackendParts, request: &Value) -> (u16, Value) {
        let email = request["email"].as_str().unwrap_or_default();
        let token = request["token"].as_str().unwrap_or_default();
        let (ok, message) = JiraLogin::save(parts.board(), email, token);
        (
            if ok { 200 } else { 400 },
            json!({"ok": ok, "message": message}),
        )
    }
}
