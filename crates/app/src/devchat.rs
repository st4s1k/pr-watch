use prw_action::action::ButtonWord;
use prw_adapters::notify::HostNotifier;
use prw_adapters::programs::HostPrograms;
use prw_adapters::provider::HostProvider;
use prw_adapters::session::sessionhost::SessionHost;
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer};
use prw_answers::refusal::Refusal;
use prw_answers::sessions::{ExportTarget, Screen, ScreenSize, SessionRow, SessionsAnswer};
use prw_backend::exportpress::ExportPress;
use prw_backend::sessions::SessionRoutes;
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
use prw_sessions::end::End;
use prw_sessions::hosted::Hosted;
use prw_sessions::lane::Direct;
use prw_sessions::page::{Page, PER_PAGE};
use prw_sessions::record::Record;
use prw_sessions::rogue::Rogue;
use prw_sessions::view::View as SessionsView;
use prw_sessions::{Session, Standing};
use prw_store::chat::Chat;
use prw_store::store::{self, Db, Store};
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

    fn owns_session(&self, id: &str) -> bool {
        if !self.dev_state_dir.db().exists() {
            return false;
        }
        let Ok(sid) = id.parse::<SessionId>() else {
            return false;
        };
        let conn = match Store::open_read(&self.dev_state_dir.db()) {
            Ok(conn) => conn,
            Err(why) => {
                log::action(&format!("dev chat sessions: {why}"));
                return false;
            }
        };
        match Record::get(&conn, &sid) {
            Ok(found) => found.is_some(),
            Err(why) => {
                log::action(&format!("dev chat sessions: {why}"));
                false
            }
        }
    }

    fn all_sessions(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
    ) -> Result<SessionsAnswer, Refusal> {
        let mut first = SessionRoutes::list_for(state_dir, sessions, 1)?;
        for page in 2..=first.pages {
            let next = SessionRoutes::list_for(state_dir, sessions, page)?;
            first.rows.extend(next.rows);
        }
        Ok(first)
    }

    fn merge_sessions(
        app: SessionsAnswer,
        dev_rows: Vec<SessionRow>,
        page: usize,
    ) -> SessionsAnswer {
        fn time(row: &SessionRow) -> Option<&str> {
            row.ended_at.as_deref().or(row.started_at.as_deref())
        }
        let mut rows = app.rows;
        rows.extend(dev_rows.into_iter().filter(|row| row.own.is_empty()));
        let ended = |row: &SessionRow| row.state == "ended";
        rows.sort_by(|a, b| ended(a).cmp(&ended(b)).then_with(|| time(b).cmp(&time(a))));
        let total = rows.len();
        let pages = total.div_ceil(PER_PAGE).max(1);
        let page = page.clamp(1, pages);
        let live = rows
            .iter()
            .filter(|row| row.state != "ended" && row.own.is_empty())
            .count();
        let rogue = rows
            .iter()
            .filter(|row| {
                row.extra
                    .get("rogue")
                    .and_then(Value::as_str)
                    .is_some_and(|text| !text.is_empty())
            })
            .count();
        let shown = rows
            .into_iter()
            .skip((page - 1) * PER_PAGE)
            .take(PER_PAGE)
            .collect();
        SessionsAnswer {
            rows: shown,
            page,
            pages,
            total,
            live,
            rogue,
            path: app.path,
        }
    }

    pub fn sessions(
        &self,
        app_sessions: &dyn Sessions,
        page: usize,
    ) -> Result<SessionsAnswer, Refusal> {
        if !self.dev_state_dir.db().exists() {
            return SessionRoutes::list_for(&self.app_state_dir, app_sessions, page);
        }
        let app = Self::all_sessions(&self.app_state_dir, app_sessions)?;
        let dev_rows = match Self::all_sessions(&self.dev_state_dir, &*self.sessions) {
            Ok(dev) => dev.rows,
            Err(why) => {
                log::action(&format!("dev chat sessions: {}", why.words));
                Vec::new()
            }
        };
        Ok(Self::merge_sessions(app, dev_rows, page))
    }

    pub fn session_screen(&self, id: &str, since: &str) -> Option<Result<Screen, Refusal>> {
        if !self.owns_session(id) {
            return None;
        }
        Some(SessionRoutes::screen_for(
            &self.dev_state_dir,
            &*self.sessions,
            id,
            since,
        ))
    }

    pub fn session_size(
        &self,
        id: &str,
        cols: u16,
        rows: u16,
    ) -> Option<Result<ScreenSize, Refusal>> {
        if !self.owns_session(id) {
            return None;
        }
        Some(SessionRoutes::size_for(&*self.sessions, id, cols, rows))
    }

    pub fn session_keys(&self, id: &str, keys: &str) -> Option<Result<(), Refusal>> {
        if !self.owns_session(id) {
            return None;
        }
        Some(SessionRoutes::keys_for(&*self.sessions, id, keys))
    }

    fn end_session(&self, id: &str) -> Result<String, Refusal> {
        let mut conn = store::open(&self.dev_state_dir.db())
            .map_err(|why| Refusal::failed(why.to_string()))?;
        let record = Record::live(&conn)
            .map_err(|why| Refusal::failed(why.to_string()))?
            .into_iter()
            .find(|one| one.id.as_str() == id);
        let Some(record) = record else {
            return Err(Refusal::not_found("No such session is running."));
        };
        match Page::job_open(&conn, &record) {
            Ok(false) => {}
            Ok(true) => {
                return Err(Refusal::conflict(
                    "Its job is still open: use Stop instead.",
                ))
            }
            Err(why) => return Err(Refusal::failed(why.to_string())),
        }
        let ended = End::of(&self.dev_state_dir, &*self.sessions, &*self.programs)
            .close_in(&Direct::on(&mut conn), &record)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        if ended {
            Ok(String::new())
        } else {
            Err(Refusal::not_found("No such session is running."))
        }
    }

    fn end_rogue(&self, id: &str) -> Option<Result<String, Refusal>> {
        if !self.dev_state_dir.db().exists() {
            return None;
        }
        let conn = match Store::open_read(&self.dev_state_dir.db()) {
            Ok(conn) => conn,
            Err(why) => {
                log::action(&format!("dev chat sessions: {why}"));
                return None;
            }
        };
        match SessionsView::of(&*self.sessions, &conn).standing(id) {
            Err(why) => Some(Err(Refusal::failed(why.to_string()))),
            Ok(Standing::NotRunning) => None,
            Ok(Standing::Ours) => Some(Err(Refusal::conflict(
                "A session of PR Watch is not ended here.",
            ))),
            Ok(Standing::Rogue) => {
                let Ok(sid) = id.parse() else {
                    return Some(Err(Refusal::not_found("No such session is running.")));
                };
                Some(
                    self.sessions
                        .end(&sid)
                        .map(|()| String::new())
                        .map_err(|why| Refusal::failed(why.to_string())),
                )
            }
        }
    }

    pub fn press_session(&self, id: &str, word: &str) -> Option<Result<String, Refusal>> {
        if word == Page::EXPORT {
            if !self.owns_session(id) {
                return None;
            }
            return Some(
                ExportPress::export_typed(
                    &self.dev_state_dir,
                    &ExportTarget {
                        session: id.to_string(),
                        ..ExportTarget::default()
                    },
                )
                .map(|done| done.message),
            );
        }
        if word == ButtonWord::SessionEnd.as_str() {
            if !self.owns_session(id) {
                return None;
            }
            return Some(self.end_session(id));
        }
        if word == ButtonWord::EndRogue.as_str() {
            return self.end_rogue(id);
        }
        None
    }
}

#[cfg(test)]
#[path = "tests/devchat.rs"]
mod tests;
