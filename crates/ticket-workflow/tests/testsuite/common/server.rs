use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use prw_action::action::{Button, TicketButton, TicketWord};
use prw_answers::actions::{Pressed, ReviewRefusal, SwitchPress, WaitSet};
use prw_answers::chat::ChatPress;
use prw_answers::errors::Reveal;
use prw_answers::instructions::{
    InstructionAdd, InstructionEdit, InstructionOutcome, InstructionRefusal,
};
use prw_answers::look::Look;
use prw_answers::merged::MergedPress;
use prw_answers::newticket::{DraftPress, NeededHow};
use prw_answers::queue::{QueueOutcome, QueuePress};
use prw_answers::refusal::Refusal;
use prw_answers::repostool::ReposPress;
use prw_answers::sessions::ExportTarget;
use prw_answers::settings::ConfigSave;
use prw_answers::uninstall::UninstallAsk;
use prw_backend::accountspress::AccountRoutes;
use prw_backend::action::Buttons;
use prw_backend::cards::CardRoutes;
use prw_backend::chatroutes::ChatRoutes;
use prw_backend::exportpress::ExportPress;
use prw_backend::fixpress::FixPress;
use prw_backend::installpress::InstallPress;
use prw_backend::instructroutes::InstructRoutes;
use prw_backend::keyspress::KeyRoutes;
use prw_backend::lookpress::LookPress;
use prw_backend::mergepress::MergePress;
use prw_backend::repospress::RepoRoutes;
use prw_backend::reviewpress::ReviewPress;
use prw_backend::sessions::SessionRoutes;
use prw_backend::settingspress::SettingsPress;
use prw_backend::tickets::TicketRoutes;
use prw_backend::toolspress::ToolRoutes;
use prw_backend::updatepress::UpdatePress;
use prw_backend::{AppRuntime, BackendParts, Checker};
use prw_cli::adapters::Adapters;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::Logs;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::Sessions;
use prw_core::spans::Spans;
use prw_core::ticketboard::TicketBoard;
use prw_core::tokens::Tokens;
use prw_store::applock::AppLock;
use prw_store::store::Store;
use prw_store::Role;
use prw_switch::{OldFiles, Switch};
use prw_types::clocks::Clock;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::statedir::StateDir;
use prw_types::StateVersion;
use serde_json::{json, Value};
use testkit::Sandbox;

struct TestParts(Arc<Adapters>, prw_backend::Sorting);

impl BackendParts for TestParts {
    fn git(&self) -> Option<&dyn Git> {
        self.0.git()
    }

    fn git_or(&self) -> Result<&dyn Git, &str> {
        self.0.git_or()
    }

    fn host(&self) -> Option<&dyn GitHost> {
        self.0.host()
    }

    fn host_or(&self) -> Result<&dyn GitHost, &str> {
        self.0.host_or()
    }

    fn feed(&self) -> Option<&dyn ReleaseFeed> {
        self.0.feed()
    }

    fn sessions(&self) -> &dyn Sessions {
        self.0.sessions()
    }

    fn programs(&self) -> &dyn Programs {
        self.0.programs()
    }

    fn claude(&self) -> &dyn Provider {
        self.0.claude()
    }

    fn sorting(&self) -> &prw_backend::Sorting {
        &self.1
    }

    fn notifier(&self) -> &dyn Notifier {
        self.0.notifier()
    }

    fn board(&self) -> &dyn TicketBoard {
        self.0.board()
    }

    fn tokens(&self) -> &dyn Tokens {
        self.0.tokens()
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        self.0.watcher_clock()
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        self.0.watcher_notifier()
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        self.0.watcher_host()
    }
}

static SERVER_GUARD: Mutex<()> = Mutex::new(());

pub struct Server {
    pub runtime: Arc<AppRuntime>,
    tokio: tokio::runtime::Runtime,
    prev_cwd: Option<PathBuf>,
    prev_env: Vec<(OsString, Option<OsString>)>,
    _guard: MutexGuard<'static, ()>,
}

impl Server {
    pub fn start(s: &Sandbox, env: &[(&str, &str)]) -> Server {
        let guard = SERVER_GUARD
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let command = s.command(Path::new(crate::common::PRW));
        let mut keys = BTreeSet::new();
        for (key, _) in command.get_envs() {
            keys.insert(key.to_os_string());
        }
        keys.insert(OsString::from("PRW_RELEASE_DIR"));
        for (key, _) in env {
            keys.insert(OsString::from(key));
        }
        let prev_env: Vec<(OsString, Option<OsString>)> = keys
            .into_iter()
            .map(|key| {
                let was = std::env::var_os(&key);
                (key, was)
            })
            .collect();
        let prev_cwd = std::env::current_dir().ok();
        let _ = std::env::set_current_dir(s.root());
        for (key, value) in command.get_envs() {
            match value {
                Some(value) => std::env::set_var(key, value),
                None => std::env::remove_var(key),
            }
        }
        std::env::set_var("PRW_RELEASE_DIR", s.root().join("no-release"));
        for (key, value) in env {
            std::env::set_var(key, value);
        }
        prw_types::uncounted::reset();
        prw_core::cli::providers::Providers::clear_cache();
        prw_health::Health::clear_cache();

        let state_dir = env
            .iter()
            .rev()
            .find(|(key, _)| *key == "PRW_STATE_DIR")
            .map_or_else(
                || StateDir::new(s.state()),
                |(_, path)| StateDir::new(PathBuf::from(path)),
            );

        Store::set_process_role(Role::App);
        Adapters::init_notices();
        Spans::over_budget_to(prw_errors::Report::over_budget);
        prw_core::log::save_failed_to(prw_errors::Report::save_failed);
        Logs::new(&state_dir).init();
        prw_errors::Report::release_from(Adapters::running_version);

        let adapters = Adapters::new(&state_dir);
        let sorting = prw_backend::Sorting::new(adapters.watcher_claude());
        let parts: Arc<dyn BackendParts> = Arc::new(TestParts(Arc::new(adapters), sorting));
        let registry = Checker::full_registry(&parts);
        Switch::new(&state_dir, &registry, parts.programs(), parts.git()).on_start();
        let lock = AppLock::acquire(&state_dir, false)
            .expect("app lock")
            .expect("app lock held by another test server");

        let tokio = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        let runtime = tokio
            .block_on(AppRuntime::start(
                state_dir.clone(),
                Arc::clone(&parts),
                lock,
                None,
                None,
            ))
            .expect("app runtime");

        let old_dir = state_dir;
        let old_parts = parts;
        tokio.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || {
                OldFiles::new(&old_dir, old_parts.programs(), old_parts.git()).on_listen();
            })
            .await;
        });

        Server {
            runtime,
            tokio,
            prev_cwd,
            prev_env,
            _guard: guard,
        }
    }

    pub fn stop(self) {
        drop(self);
    }

    pub fn is_running(&self) -> bool {
        self.runtime.lock_held()
    }

    pub fn get(&self, path: &str) -> Reply {
        let (code, value) = prw_backend::readpath::ReadPath::get_live(&self.runtime, path);
        Reply {
            code,
            head: String::new(),
            body: value.to_string(),
        }
    }

    pub fn page(&self, path: &str) -> Reply {
        self.get(path)
    }

    pub fn api(&self, method: &str, path: &str, body: &Value) -> Reply {
        let _ = body;
        assert_eq!(
            method, "GET",
            "string POST route {path} removed; use typed Server helper"
        );
        self.get(path)
    }

    pub fn pr(repo: &str, number: u64) -> PrKey {
        repo.parse().map_or_else(
            |_| PrKey::empty(PrNumber::new(number)),
            |name| PrKey::new(name, PrNumber::new(number)),
        )
    }

    fn attach_status(&self, body: &mut Value) {
        if let Ok(state) = CardRoutes::status_typed(&self.runtime) {
            body["status"] = state;
        }
    }

    fn with_status(&self, mut reply: Reply) -> Reply {
        if let Ok(mut body) = serde_json::from_str::<Value>(&reply.body) {
            self.attach_status(&mut body);
            reply.body = body.to_string();
        }
        reply
    }

    fn reply_msg(result: Result<String, Refusal>) -> Reply {
        match result {
            Ok(message) => Reply {
                code: 200,
                head: String::new(),
                body: json!({"ok": true, "message": message}).to_string(),
            },
            Err(refusal) => {
                let (code, value) = refusal.status_and_json();
                Reply {
                    code,
                    head: String::new(),
                    body: value.to_string(),
                }
            }
        }
    }

    fn reply_pressed(result: Result<Pressed, Refusal>) -> Reply {
        match result {
            Ok(pressed) => {
                let mut body = json!({"ok": true, "message": pressed.message});
                if let Some(busy) = pressed.busy {
                    body["busy"] = serde_json::to_value(busy).unwrap_or(Value::Null);
                }
                Reply {
                    code: 200,
                    head: String::new(),
                    body: body.to_string(),
                }
            }
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    fn reply_outcome(&self, result: Result<QueueOutcome, Refusal>) -> Reply {
        let mut reply = match result {
            Ok(QueueOutcome::Done(message)) => Reply {
                code: 200,
                head: String::new(),
                body: json!({"ok": true, "message": message}).to_string(),
            },
            Ok(QueueOutcome::Raise(ask)) => Reply {
                code: 200,
                head: String::new(),
                body: json!({"ok": false, "message": ask.title, "ask": ask}).to_string(),
            },
            Ok(QueueOutcome::Ask { title, sub, yes }) => Reply {
                code: 200,
                head: String::new(),
                body: json!({"ok": false, "message": title, "ask": {"title": title, "sub": sub, "yes": yes}}).to_string(),
            },
            Err(refusal) => Self::reply_msg(Err(refusal)),
        };
        reply = self.with_status(reply);
        reply
    }

    pub fn press_button_async(&self, button: Button<'static>) -> Reply {
        let rt = Arc::clone(&self.runtime);
        let needs_status = matches!(
            button,
            Button::Loop(_) | Button::Review(_) | Button::Settings(_)
        );
        let reply = Self::reply_pressed(Buttons::press_button_async_blocking(&rt, button, false));
        if needs_status {
            self.with_status(reply)
        } else {
            reply
        }
    }

    pub fn press_button(&self, button: Button<'_>) -> Reply {
        let needs_status = matches!(button, Button::Review(_) | Button::Settings(_));
        let reply = Self::reply_pressed(Buttons::press_button(&self.runtime, button, false));
        if needs_status {
            self.with_status(reply)
        } else {
            reply
        }
    }

    pub fn press_panel_button(&self, button: Button<'_>) -> Reply {
        let needs_status = matches!(button, Button::Settings(_));
        let reply = Self::reply_pressed(Buttons::press_button(&self.runtime, button, true));
        if needs_status {
            self.with_status(reply)
        } else {
            reply
        }
    }

    pub fn press_switch(&self, switch: &SwitchPress) -> Reply {
        let reply = Self::reply_msg(Buttons::press_switch(&self.runtime, switch));
        self.with_status(reply)
    }

    pub fn press_reveal(&self, reveal: Reveal) -> Reply {
        Self::reply_msg(Buttons::press_reveal(&self.runtime, reveal))
    }

    pub fn rebase_ask(&self, keys: &[&str]) -> Reply {
        let owned: Vec<String> = keys.iter().map(|one| (*one).to_string()).collect();
        match Buttons::rebase_ask_typed(&self.runtime, &owned) {
            Ok(facts) => {
                let mut val = serde_json::to_value(facts).unwrap_or(Value::Null);
                val["ok"] = json!(true);
                Reply {
                    code: 200,
                    head: String::new(),
                    body: val.to_string(),
                }
            }
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    pub fn review_now(&self, pr: PrKey, auto: bool) -> Reply {
        let reply = match ReviewPress::review_now_typed(&self.runtime, pr, auto) {
            Ok(pressed) => Self::reply_pressed(Ok(pressed)),
            Err(ReviewRefusal { message, line }) => {
                let mut body = json!({"ok": false, "message": message});
                if let Some(line) = line {
                    body["line"] = json!(line);
                }
                Reply {
                    code: 400,
                    head: String::new(),
                    body: body.to_string(),
                }
            }
        };
        self.with_status(reply)
    }

    pub fn review_resume(&self, pr: PrKey, force: bool) -> Reply {
        self.reply_outcome(ReviewPress::resume_typed(&self.runtime, pr, force))
    }

    pub fn queue_press(&self, press: &QueuePress) -> Reply {
        self.reply_outcome(ReviewPress::queue_press_typed(&self.runtime, press))
    }

    pub fn approve(&self, pr: &PrKey, head: &str) -> Reply {
        Self::reply_msg(MergePress::approve_typed(&self.runtime, pr, head))
    }

    pub fn wait_set(&self, wait: &WaitSet) -> Reply {
        Self::reply_msg(MergePress::wait_set_typed(&self.runtime, wait))
    }

    pub fn wait_clear(&self, pr: &PrKey, ticket: &str) -> Reply {
        Self::reply_msg(MergePress::wait_clear_typed(&self.runtime, pr, ticket))
    }

    pub fn wait_after_clear(&self, pr: &PrKey) -> Reply {
        Self::reply_msg(MergePress::wait_after_clear_typed(&self.runtime, pr))
    }

    pub fn wait_met(&self, pr: &PrKey, n: usize) -> Reply {
        Self::reply_msg(MergePress::wait_met_typed(&self.runtime, pr, n))
    }

    pub fn merged_press(&self, press: &MergedPress) -> Reply {
        match press {
            MergedPress::Branches(list) => {
                match MergePress::merged_branches_typed(&self.runtime, list) {
                    Ok(done) => Reply {
                        code: 200,
                        head: String::new(),
                        body: json!({"ok": true, "message": done.message, "results": done.results})
                            .to_string(),
                    },
                    Err(err) => {
                        let (code, mut body) = err.refusal.status_and_json();
                        body["results"] = json!(err.results);
                        Reply {
                            code,
                            head: String::new(),
                            body: body.to_string(),
                        }
                    }
                }
            }
            MergedPress::Remove(_)
            | MergedPress::Branch(_)
            | MergedPress::Clear(_)
            | MergedPress::Hand(..) => {
                Self::reply_msg(MergePress::merged_press_typed(&self.runtime, press))
            }
        }
    }

    pub fn team_post(&self, pr: &PrKey, id: &str) -> Reply {
        Self::reply_msg(FixPress::post_typed(&self.runtime, pr, id))
    }

    pub fn team_mark(&self, pr: &PrKey, id: &str, mark: &str) -> Reply {
        Self::reply_msg(FixPress::mark_typed(&self.runtime, pr, id, mark))
    }

    fn json_reply((code, body): &(u16, Value)) -> Reply {
        Reply {
            code: *code,
            head: String::new(),
            body: body.to_string(),
        }
    }

    pub fn ticket_tab_read(&self, now: bool) -> Reply {
        Self::json_reply(&Refusal::json_result(TicketRoutes::tab_read_typed(
            &self.runtime,
            now,
        )))
    }

    pub fn ticket_moves_read(&self) -> Reply {
        Self::json_reply(&Refusal::json_result(TicketRoutes::moves_typed(
            &self.runtime,
            true,
        )))
    }

    pub fn ticket_claim_ask(&self, key: &str) -> Reply {
        Self::json_reply(&Refusal::json_result(TicketRoutes::claim_ask_typed(
            &self.runtime.state_dir,
            key,
        )))
    }

    pub fn ticket_press(&self, word: TicketWord, request: &Value) -> Reply {
        let button = TicketButton::parse(word, request);
        let version = match &request["version"] {
            Value::Null => None,
            other => match StateVersion::deserialize_opt(other) {
                Ok(v) => v,
                Err(_) => {
                    return Self::reply_msg(Err(Refusal::conflict("This ticket changed: reload")));
                }
            },
        };
        match TicketRoutes::press_typed(&self.runtime, button, version) {
            Ok(outcome) => Reply {
                code: 200,
                head: String::new(),
                body: json!({
                    "ok": true,
                    "message": outcome.message,
                    "tickets": outcome.answer,
                })
                .to_string(),
            },
            Err(err) => {
                let (code, mut value) = err.refusal.status_and_json();
                value["tickets"] = serde_json::to_value(err.answer).unwrap_or(Value::Null);
                Reply {
                    code,
                    head: String::new(),
                    body: value.to_string(),
                }
            }
        }
    }

    fn reply_instructions(result: Result<InstructionOutcome, InstructionRefusal>) -> Reply {
        match result {
            Ok(outcome) => {
                let mut value = serde_json::to_value(outcome.instructions).unwrap_or(Value::Null);
                if let Some(map) = value.as_object_mut() {
                    map.insert("ok".into(), json!(true));
                    if !outcome.message.is_empty() {
                        map.insert("message".into(), json!(outcome.message));
                    }
                }
                Reply {
                    code: 200,
                    head: String::new(),
                    body: value.to_string(),
                }
            }
            Err(err) => {
                let (code, mut value) = err.refusal.status_and_json();
                if let Ok(Value::Object(extra)) = serde_json::to_value(err.instructions) {
                    if let Some(map) = value.as_object_mut() {
                        for (k, v) in extra {
                            map.entry(k).or_insert(v);
                        }
                    }
                }
                Reply {
                    code,
                    head: String::new(),
                    body: value.to_string(),
                }
            }
        }
    }

    pub fn instruct_add(&self, add: &InstructionAdd) -> Reply {
        Self::reply_instructions(InstructRoutes::add_typed(&self.runtime, add))
    }

    pub fn instruct_edit(&self, edit: &InstructionEdit) -> Reply {
        Self::reply_instructions(InstructRoutes::edit_typed(&self.runtime, edit))
    }

    pub fn instruct_remove(&self, id: i64) -> Reply {
        Self::reply_instructions(InstructRoutes::remove_typed(&self.runtime, id))
    }

    pub fn instruct_mine(&self, skill: &str) -> Reply {
        Self::reply_instructions(InstructRoutes::mine_typed(&self.runtime, skill))
    }

    pub fn instruct_learned_edit(&self, scope: &str, text: &str) -> Reply {
        Self::reply_instructions(InstructRoutes::edit_learned_typed(
            &self.runtime,
            scope,
            text,
        ))
    }

    pub fn instruct_learned_remove(&self, scope: &str) -> Reply {
        Self::reply_instructions(InstructRoutes::remove_learned_typed(&self.runtime, scope))
    }

    pub fn draft_press(&self, chat: &str, version: Option<i64>, press: &DraftPress) -> Reply {
        match ChatRoutes::press_draft_typed(&self.runtime, chat, version, press) {
            Ok(reply) => Reply {
                code: reply.code,
                head: String::new(),
                body: json!({
                    "ok": reply.said.ok,
                    "message": reply.said.message,
                    "link": reply.said.link,
                    "duplicate": reply.said.duplicate,
                    "changed": reply.said.changed,
                    "version": reply.said.version,
                    "key": reply.key,
                    "notLinked": reply.not_linked,
                    "changedInJira": reply.changed_in_jira,
                })
                .to_string(),
            },
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    pub fn needed_open(&self, id: &str, how: NeededHow) -> Reply {
        match ChatRoutes::needed_open_typed(&self.runtime, id, how) {
            Ok(opened) => Reply {
                code: 200,
                head: String::new(),
                body: json!({"ok": true, "chat": {"id": opened.chat_id}}).to_string(),
            },
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    pub fn needed_dismiss(&self, id: &str) -> Reply {
        Self::reply_msg(ChatRoutes::needed_dismiss_typed(&self.runtime, id).map(|()| String::new()))
    }

    pub fn chat_press(&self, press: &ChatPress) -> Reply {
        match ChatRoutes::press_typed(&self.runtime, press) {
            Ok(outcome) => Reply {
                code: 200,
                head: String::new(),
                body: outcome.raw.to_string(),
            },
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    pub fn session_size(&self, id: &str, cols: Option<u16>, rows: Option<u16>) -> Reply {
        match (cols, rows) {
            (Some(cols), Some(rows)) => {
                match SessionRoutes::size_typed(&*self.runtime.parts, id, cols, rows) {
                    Ok(was) => Reply {
                        code: 200,
                        head: String::new(),
                        body: json!({"ok": true, "was": {"cols": was.cols, "rows": was.rows}})
                            .to_string(),
                    },
                    Err(refusal) => Self::reply_msg(Err(refusal)),
                }
            }
            _ => Self::reply_msg(Err(Refusal::bad_input("The size needs cols and rows."))),
        }
    }

    pub fn session_keys(&self, id: &str, keys: &str) -> Reply {
        match SessionRoutes::keys_typed(&*self.runtime.parts, id, keys) {
            Ok(()) => Reply {
                code: 200,
                head: String::new(),
                body: json!({"ok": true}).to_string(),
            },
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    pub fn terminal_export(&self, target: &ExportTarget) -> Reply {
        match ExportPress::export_typed(&self.runtime.state_dir, target) {
            Ok(done) => Reply {
                code: 200,
                head: String::new(),
                body: json!({"ok": true, "path": done.path, "message": done.message}).to_string(),
            },
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    fn coded_json(code: u16, value: &Value) -> Reply {
        Reply {
            code,
            head: String::new(),
            body: value.to_string(),
        }
    }

    pub fn look_save(&self, look: &Look) -> Reply {
        match LookPress::save_typed(&self.runtime, look) {
            Ok(saved) => Self::coded_json(200, &json!(saved)),
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    pub fn keys_keep(&self, keys: &BTreeMap<String, String>) -> Reply {
        Self::reply_msg(KeyRoutes::keep_typed(&self.runtime, keys))
    }

    pub fn repo_add(&self, repo: &str) -> Reply {
        Self::reply_msg(RepoRoutes::add_typed(&self.runtime, repo))
    }

    pub fn repos_press(&self, press: &ReposPress) -> Reply {
        let outcome = ToolRoutes::repos_press_typed(&self.runtime, press);
        Self::coded_json(outcome.status, &json!(outcome))
    }

    pub fn claude_switch(&self, which: &str, on: bool) -> Reply {
        match ToolRoutes::switch_typed(&self.runtime, which, on) {
            Ok(outcome) => Self::coded_json(200, &json!(outcome)),
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }

    pub fn claude_rules(&self) -> Reply {
        Self::reply_msg(ToolRoutes::rules_typed(&self.runtime))
    }

    pub fn config_save(&self, save: &ConfigSave) -> Reply {
        match SettingsPress::save_typed(&self.runtime, save) {
            Ok(outcome) => Self::coded_json(200, &json!(outcome)),
            Err((kind, outcome)) => Self::coded_json(kind.code(), &json!(outcome)),
        }
    }

    pub fn config_rollback(&self, mark: Option<&str>) -> Reply {
        match SettingsPress::rollback_typed(&self.runtime, mark) {
            Ok(outcome) => Self::coded_json(200, &json!(outcome)),
            Err((kind, outcome)) => Self::coded_json(kind.code(), &json!(outcome)),
        }
    }

    pub fn setting_set(&self, key: &str, value: &Value) -> Reply {
        match AccountRoutes::set_typed(&self.runtime, key, value) {
            Ok(saved) => Self::coded_json(200, &json!(saved)),
            Err(refused) => Self::coded_json(400, &json!(refused)),
        }
    }

    pub fn github_token(&self, host: &str, token: &str) -> Reply {
        Self::reply_msg(AccountRoutes::github_token_typed(
            &self.runtime,
            host,
            token,
        ))
    }

    pub fn github_access(&self) -> Reply {
        Self::json_reply(&Refusal::json_result(AccountRoutes::access_typed(
            &self.runtime.state_dir,
            &*self.runtime.parts,
        )))
    }

    pub fn jira_test(&self, site: &str, email: &str, token: &str) -> Reply {
        Self::reply_msg(AccountRoutes::jira_test_typed(
            &self.runtime,
            site,
            email,
            token,
        ))
    }

    pub fn jira_login(&self, email: &str, token: &str) -> Reply {
        Self::reply_msg(AccountRoutes::jira_login_typed(&self.runtime, email, token))
    }

    pub fn update_check(&self) -> Reply {
        match UpdatePress::check_typed(&self.runtime) {
            Ok(outcome) => Self::coded_json(200, &json!(outcome)),
            Err((kind, outcome)) => Self::coded_json(kind.code(), &json!(outcome)),
        }
    }

    pub fn update_apply(&self, edition: Option<&str>) -> Reply {
        match UpdatePress::apply_typed(&self.runtime, edition) {
            Ok(outcome) => Self::coded_json(200, &json!(outcome)),
            Err((kind, outcome)) => Self::coded_json(kind.code(), &json!(outcome)),
        }
    }

    pub fn uninstall(&self, ask: UninstallAsk) -> Reply {
        match self.tokio.block_on(InstallPress::uninstall_typed(
            Arc::clone(&self.runtime),
            &ask,
        )) {
            Ok(outcome) => Self::coded_json(200, &json!(outcome)),
            Err(refusal) => Self::reply_msg(Err(refusal)),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.tokio.block_on(self.runtime.shutdown("test"));
        if let Some(cwd) = self.prev_cwd.take() {
            let _ = std::env::set_current_dir(cwd);
        }
        for (key, value) in self.prev_env.drain(..) {
            match value {
                Some(value) => std::env::set_var(key, value),
                None => std::env::remove_var(key),
            }
        }
    }
}

pub struct Reply {
    pub code: u16,
    pub head: String,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|why| panic!("not JSON ({why}): {}", self.body))
    }
}
