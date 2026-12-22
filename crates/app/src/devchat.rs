use prw_adapters::notify::HostNotifier;
use prw_adapters::programs::HostPrograms;
use prw_adapters::provider::HostProvider;
use prw_adapters::session::sessionhost::SessionHost;
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer};
use prw_answers::refusal::Refusal;
use prw_chat::api::Api;
use prw_chat::apityped::TypedApi;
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
use prw_sessions::hosted::Hosted;
use prw_sessions::record::Record;
use prw_sessions::rogue::Rogue;
use prw_sessions::Session;
use prw_store::chat::Chat;
use prw_store::store::{self, Db};
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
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

    fn finish_later(&self, ended: Hosted) {
        let state_dir = self.dev_state_dir.clone();
        let sessions = Arc::clone(&self.sessions);
        let programs = Arc::clone(&self.programs);
        let spawned = std::thread::Builder::new()
            .name("prw-dev-chat-end".into())
            .spawn(move || {
                ChatSession::finish(&state_dir, &*sessions, &*programs, &ended);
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
            let resolved = prw_types::hostpath::HostPath::canonical_or(&candidate);
            if resolved.with_file_name(&host).is_file() {
                return Some(resolved);
            }
        }
        None
    }

    fn configure_program(&self) {
        let chosen = self
            .program
            .as_deref()
            .map(prw_types::hostpath::HostPath::canonical_or)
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

    fn normalized_open_args(&self, args: &Value) -> Value {
        let mut out = args.clone();
        if out.is_object() && out["folder"].as_str().is_none_or(str::is_empty) {
            out["folder"] = json!(self.checkout);
        }
        out
    }

    fn route_press(
        &self,
        conn: &mut Db,
        press: &ChatPress,
        active: Cli,
    ) -> Result<ChatPressOutcome, Refusal> {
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
        let mut typed = TypedApi(&mut api);
        match press {
            ChatPress::Open { args } => typed.open_typed(&self.normalized_open_args(args), ""),
            ChatPress::Send { id, send } => typed.send_and_type_typed(id, send),
            ChatPress::Stop { id } => typed
                .stop_typed(id)
                .answered(|record| self.finish_later(record)),
            ChatPress::Model { id, model, effort } => typed.model_typed(id, model, effort),
            ChatPress::Close { id } => typed
                .close_typed(id)
                .answered(|record| self.finish_later(record)),
            ChatPress::Seen { id, n } => typed.seen_typed(id, *n),
            ChatPress::Widget { id, action } => typed.widget_action_typed(id, action),
            ChatPress::WidgetClose { id, n } => typed.widget_close_typed(id, *n),
            ChatPress::Undo { id, n } => typed.undo_typed(id, *n, |_, _, _| Err(Undo::Gone)),
            ChatPress::Clear { id } => {
                typed
                    .close_typed(id)
                    .answered(|record| self.finish_later(record))?;
                typed.open_typed(&DevChat::args(&self.checkout), "")
            }
        }
    }

    pub fn read_chat(&self, id: &str, since: i64) -> Option<Result<ThreadAnswer, Refusal>> {
        if id.is_empty() {
            return None;
        }
        let conn = store::open(&self.dev_state_dir.db()).ok()?;
        Chat::get(&conn, id)?;
        let (active, model, effort) = self.pick_provider_with_room(
            DevChat::claude_has_room_now(&self.dev_home),
            DevChat::agy_has_room_now(&self.dev_home),
        );
        self.sync_settings(active, &model, &effort);
        let adapters = Adapters::new(&self.dev_state_dir);
        let (status, body) =
            View::of(&self.dev_state_dir, &conn, adapters.board()).read(id, since, clock::now());
        if status >= 400 {
            return Some(Err(Refusal::from_reply(status, &body)));
        }
        Some(serde_json::from_value(body).map_err(|why| Refusal::failed(why.to_string())))
    }

    pub fn handle_press(&self, press: &ChatPress) -> Option<Result<ChatPressOutcome, Refusal>> {
        if let ChatPress::Open { args } = press {
            if args["name"].as_str() != Some(TITLE) {
                return None;
            }
        }
        let opened = store::open(&self.dev_state_dir.db());
        let mut conn = match (press, opened) {
            (_, Ok(conn)) => conn,
            (ChatPress::Open { .. }, Err(why)) => {
                return Some(Err(Refusal::failed(format!(
                    "The dev chat's database could not be opened: {why}"
                ))))
            }
            (_, Err(_)) => return None,
        };
        let chat_id = match press {
            ChatPress::Open { args } => {
                let norm = self.normalized_open_args(args);
                match Chat::find_open(&conn, &norm) {
                    Ok(found) => found.map(|chat| chat.id),
                    Err(why) => {
                        return Some(Err(Refusal::failed(format!(
                            "The dev chat's list of chats could not be read: {why}"
                        ))))
                    }
                }
            }
            ChatPress::Send { .. }
            | ChatPress::Stop { .. }
            | ChatPress::Model { .. }
            | ChatPress::Close { .. }
            | ChatPress::Clear { .. }
            | ChatPress::Undo { .. }
            | ChatPress::Seen { .. }
            | ChatPress::Widget { .. }
            | ChatPress::WidgetClose { .. } => {
                let id = press.chat_id().filter(|id| !id.is_empty())?;
                Chat::get(&conn, id)?;
                Some(id.to_string())
            }
        };
        let claude_room = DevChat::claude_has_room_now(&self.dev_home);
        let agy_room = DevChat::agy_has_room_now(&self.dev_home);
        let active = match press {
            ChatPress::Open { .. } | ChatPress::Send { .. } | ChatPress::Clear { .. } => {
                self.prepare_for(&mut conn, chat_id.as_deref(), claude_room, agy_room)
                    .0
            }
            ChatPress::Stop { .. }
            | ChatPress::Model { .. }
            | ChatPress::Close { .. }
            | ChatPress::Undo { .. }
            | ChatPress::Seen { .. }
            | ChatPress::Widget { .. }
            | ChatPress::WidgetClose { .. } => {
                self.pick_provider_with_room(claude_room, agy_room).0
            }
        };
        Some(self.route_press(&mut conn, press, active))
    }
}

#[cfg(test)]
#[path = "tests/devchat.rs"]
mod tests;
