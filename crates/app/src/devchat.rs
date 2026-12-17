use prw_adapters::notify::HostNotifier;
use prw_adapters::programs::HostPrograms;
use prw_adapters::provider::HostProvider;
use prw_adapters::session::sessionhost::SessionHost;
use prw_chat::api::Api;
use prw_chat::session::ChatSession;
use prw_chat::undo::Undo;
use prw_chat::view::View;
use prw_cli::adapters::Adapters;
use prw_core::cli::pick::Pick;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::here::Here;
use prw_core::log::{self, OrLog};
use prw_core::programs::Programs;
use prw_core::session::start::use_program;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_sessions::record::Record;
use prw_sessions::rogue::Rogue;
use prw_sessions::Session;
use prw_store::chat::Chat;
use prw_store::store::{self, Db};
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use prw_window::prw::Told;
use prw_window::prw_dev::cmds::devhome::DevHome;
use prw_window::prw_dev::cmds::tools_folder;
use prw_window::prw_dev::devchat::{DevChat, TITLE};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct DevChatApi {
    app_state_dir: StateDir,
    dev_home: PathBuf,
    dev_state_dir: StateDir,
    checkout: PathBuf,
    program: Option<PathBuf>,
    chips: Option<Arc<dyn Provider>>,
    sessions: Arc<dyn Sessions>,
    programs: Arc<dyn Programs>,
}

impl DevChatApi {
    pub fn for_tools(app_state_dir: &StateDir) -> Option<Self> {
        let tools = tools_folder()?;
        let dev_home = DevHome::of(&tools);
        let checkout = DevChat::checkout(&tools);
        let mut api = Self::with_paths(app_state_dir.clone(), dev_home.to_path_buf(), checkout);
        api.chips = Some(Arc::new(HostProvider));
        Some(api)
    }

    pub fn with_paths(app_state_dir: StateDir, dev_home: PathBuf, checkout: PathBuf) -> Self {
        let dev_state_dir = StateDir::new(dev_home.join("state/devchat"));
        DevChatApi {
            app_state_dir,
            dev_home,
            sessions: Arc::new(SessionHost::new(&dev_state_dir)),
            programs: Arc::new(HostPrograms),
            dev_state_dir,
            checkout,
            program: None,
            chips: None,
        }
    }

    #[cfg(test)]
    #[must_use]
    pub fn with_hosts(mut self, sessions: Arc<dyn Sessions>, programs: Arc<dyn Programs>) -> Self {
        self.sessions = sessions;
        self.programs = programs;
        self
    }

    pub fn end_leftovers(&self) {
        if self.dev_state_dir.db().exists() {
            Rogue::end_leftovers(&self.dev_state_dir, &*self.sessions);
        }
    }

    pub fn sweep(&self, now: i64) {
        if !self.dev_state_dir.db().exists() {
            return;
        }
        let Ok(mut conn) = store::open(&self.dev_state_dir.db()) else {
            return;
        };
        self.configure_program();
        ChatSession::sweep(
            &self.dev_state_dir,
            &*self.sessions,
            &*self.programs,
            &HostProvider,
            &HostNotifier,
            &mut conn,
            now,
        );
    }

    fn finish_later(&self, record: Record) {
        let state_dir = self.dev_state_dir.clone();
        let sessions = Arc::clone(&self.sessions);
        let programs = Arc::clone(&self.programs);
        let spawned = std::thread::Builder::new()
            .name("prw-dev-chat-end".into())
            .spawn(move || {
                ChatSession::finish(&state_dir, &*sessions, &*programs, &record);
            });
        if let Err(why) = spawned {
            log::action(&format!("dev chat: its session did not end: {why}"));
        }
    }

    #[cfg(test)]
    #[must_use]
    pub fn with_program(mut self, program: PathBuf) -> Self {
        self.program = Some(program);
        self
    }

    #[cfg(test)]
    #[must_use]
    pub fn with_provider(mut self, provider: Arc<dyn Provider>) -> Self {
        self.chips = Some(provider);
        self
    }

    pub fn program_for(
        exe: Option<&Path>,
        here: Option<&Path>,
        checkout: &Path,
    ) -> Option<PathBuf> {
        let host = format!("pr-watch-session{}", std::env::consts::EXE_SUFFIX);
        let mut candidates = Vec::new();
        if let Some(exe) = exe {
            if exe
                .parent()
                .and_then(|dir| dir.file_name())
                .is_some_and(|name| name == "MacOS")
            {
                if let Some(contents) = exe.parent().and_then(Path::parent) {
                    candidates.push(contents.join("Resources/pr-watch/bin/ticket-workflow"));
                }
            }
        }
        if let Some(here) = here {
            candidates.push(here.join("bin/ticket-workflow"));
        }
        if let Some(exe) = exe {
            candidates.push(exe.to_path_buf());
        }
        candidates.push(checkout.join("bin/ticket-workflow"));
        candidates.push(checkout.join("target/release/ticket-workflow"));
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            candidates.push(PathBuf::from(home).join(".local/bin/prw"));
        }
        for candidate in candidates {
            let resolved = std::fs::canonicalize(&candidate).unwrap_or(candidate);
            if resolved.with_file_name(&host).is_file() {
                return Some(resolved);
            }
        }
        None
    }

    fn configure_program(&self) {
        let chosen = self
            .program
            .as_ref()
            .map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()))
            .or_else(|| {
                let exe = std::env::current_exe().ok();
                let here = Here::find().ok();
                Self::program_for(
                    exe.as_deref(),
                    here.as_ref().map(|h| h.dir.as_path()),
                    &self.checkout,
                )
            });
        if let Some(program) = chosen {
            use_program(program);
        }
    }

    #[cfg(test)]
    pub fn dev_state_dir(&self) -> &StateDir {
        &self.dev_state_dir
    }

    fn query(path: &str, key: &str) -> String {
        path.split_once('?')
            .map_or("", |(_, rest)| rest)
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(name, _)| *name == key)
            .map_or_else(String::new, |(_, value)| value.to_string())
    }

    pub fn pick_provider_with_room(
        &self,
        claude_has_room: bool,
        agy_has_room: bool,
    ) -> (Cli, String, String) {
        let settings = Settings::of(&self.app_state_dir);
        let pick = Pick::of(&settings, Kind::Chat);
        let active = match (pick.cli, claude_has_room, agy_has_room) {
            (Cli::Claude, false, true) => Cli::Agy,
            (Cli::Agy, true, false) => Cli::Claude,
            _ => pick.cli,
        };
        if active == pick.cli {
            (active, pick.model, pick.effort)
        } else {
            (active, String::new(), String::new())
        }
    }

    fn sync_settings(&self, active: Cli, model: &str, effort: &str) {
        let github = Settings::of(&self.app_state_dir).setting("github");
        if !github.is_null() {
            Settings::put(&self.dev_state_dir, &["github"], github).or_log("dev settings");
        }
        Settings::put(
            &self.dev_state_dir,
            &["sessions", "cli"],
            json!(active.word()),
        )
        .or_log("dev settings");
        Settings::put(
            &self.dev_state_dir,
            &["sessions", "usage_fallback"],
            json!(true),
        )
        .or_log("dev settings");
        let rules = if !model.is_empty() || !effort.is_empty() {
            json!([{"session": "chat", "cli": active.word(), "model": model, "effort": effort}])
        } else {
            json!([])
        };
        Settings::put(&self.dev_state_dir, &["sessions", "provider_rules"], rules)
            .or_log("dev settings");
    }

    pub fn prepare_for(
        &self,
        conn: &mut Db,
        chat_id: Option<&str>,
        claude_has_room: bool,
        agy_has_room: bool,
    ) -> (Cli, String, String) {
        let (active, model, effort) = self.pick_provider_with_room(claude_has_room, agy_has_room);
        self.sync_settings(active, &model, &effort);
        let sessions = &self.sessions;
        if let Some(id) = chat_id {
            if let Some(chat) = Chat::get(conn, id) {
                if let Ok(sid) = chat.session.parse::<SessionId>() {
                    if let Ok(Some(record)) = Record::get(conn, &sid) {
                        if record.cli != active {
                            if record.state != "ended" {
                                if let Some(ref host) = record.host {
                                    sessions.end(host).or_log("end dev chat session");
                                }
                                Record::set_state(conn, &record.id, Session::Ended)
                                    .or_log("dev chat session state");
                            }
                            Chat::set(conn, &chat.id, Some(""), "stopped", "")
                                .or_log("dev chat stopped");
                        }
                    }
                }
            }
        }
        (active, model, effort)
    }

    fn normalized_open_body(&self, body: &Value) -> Value {
        let mut out = body.clone();
        if out["args"].is_object() && out["args"]["folder"].as_str().is_none_or(str::is_empty) {
            out["args"]["folder"] = json!(self.checkout);
        }
        out
    }

    fn route_post(&self, conn: &mut Db, path: &str, body: &Value, active: Cli) -> (u16, Value) {
        self.configure_program();
        let first = DevChat::first_words_for(&self.checkout, &self.dev_home, active);
        let mut api = Api::new(
            &self.dev_state_dir,
            &*self.sessions,
            &*self.programs,
            &HostProvider,
            &HostNotifier,
            conn,
            clock::now(),
        )
        .with_card(&first);
        if let Some(provider) = &self.chips {
            api = api.with_chips(Arc::clone(provider), Arc::new(HostNotifier));
        }
        match path {
            "/api/chat/open" => api.open(&self.normalized_open_body(body), ""),
            "/api/chat/send" => api.send_and_type(body),
            "/api/chat/stop" => api.stop(body).answered(|record| self.finish_later(record)),
            "/api/chat/model" => api.model(body),
            "/api/chat/close" => api.close(body).answered(|record| self.finish_later(record)),
            "/api/chat/seen" => api.seen(body),
            "/api/chat/widget" => api.widget_action(body),
            "/api/chat/widget/close" => api.widget_close(body),
            "/api/chat/undo" => api.undo(body, |_, _, _| Err(Undo::Gone)),
            "/api/chat/clear" => {
                let closed = api.close(body).answered(|record| self.finish_later(record));
                if closed.0 >= 300 {
                    return closed;
                }
                let opened = api.open(&json!({"args": DevChat::args(&self.checkout)}), "");
                (
                    opened.0,
                    json!({"ok": opened.0 < 300, "chat": opened.1["chat"]}),
                )
            }
            other => (
                404,
                json!({"ok": false, "message": format!("The dev chat has no {other}.")}),
            ),
        }
    }

    pub fn handle_read(&self, path: &str) -> Option<Told> {
        let route = path.split('?').next().unwrap_or(path);
        if route != "/api/chat" {
            return None;
        }
        let id = Self::query(path, "id");
        if id.is_empty() {
            return None;
        }
        let conn = store::open(&self.dev_state_dir.db()).ok()?;
        Chat::get(&conn, &id)?;
        let (active, model, effort) = self.pick_provider_with_room(
            DevChat::claude_has_room_now(&self.dev_home),
            DevChat::agy_has_room_now(&self.dev_home),
        );
        self.sync_settings(active, &model, &effort);
        let since = Self::query(path, "since").parse().unwrap_or(0);
        let adapters = Adapters::new(&self.dev_state_dir);
        let (status, body) =
            View::of(&self.dev_state_dir, &conn, adapters.board()).read(&id, since, clock::now());
        Some(Told {
            ok: status < 300,
            body,
        })
    }

    pub fn handle_post(&self, path: &str, body: &Value) -> Option<Told> {
        let is_open = path == "/api/chat/open";
        if is_open {
            if body["args"]["name"].as_str() != Some(TITLE) {
                return None;
            }
        } else if !matches!(
            path,
            "/api/chat/send"
                | "/api/chat/stop"
                | "/api/chat/model"
                | "/api/chat/close"
                | "/api/chat/clear"
                | "/api/chat/seen"
                | "/api/chat/widget"
                | "/api/chat/widget/close"
                | "/api/chat/undo"
        ) {
            return None;
        }
        let mut conn = store::open(&self.dev_state_dir.db()).ok()?;
        let chat_id = if is_open {
            let norm = self.normalized_open_body(body);
            Chat::find_open(&conn, &norm["args"]).map(|chat| chat.id)
        } else {
            let id = body["id"].as_str().filter(|id| !id.is_empty())?;
            Chat::get(&conn, id)?;
            Some(id.to_string())
        };
        let claude_room = DevChat::claude_has_room_now(&self.dev_home);
        let agy_room = DevChat::agy_has_room_now(&self.dev_home);
        let active = if matches!(
            path,
            "/api/chat/open" | "/api/chat/send" | "/api/chat/clear"
        ) {
            self.prepare_for(&mut conn, chat_id.as_deref(), claude_room, agy_room)
                .0
        } else {
            self.pick_provider_with_room(claude_room, agy_room).0
        };
        let (status, reply) = self.route_post(&mut conn, path, body, active);
        Some(Told {
            ok: status < 300,
            body: reply,
        })
    }
}

#[cfg(test)]
#[path = "tests/devchat.rs"]
mod tests;
