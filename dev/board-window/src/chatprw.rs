use crate::away::Away;
use crate::chatprovider::ChatProvider;
use crate::cmds::devhome::DevHome;
use crate::ship::prw::Prw as ShipPrw;
use crate::topics;
use eframe::egui;
use jiff::Timestamp;
use prw_chat::api::Api;
use prw_chat::view::View;
use prw_core::chat::Chat;
use prw_core::claudecli::ClaudeCli;
use prw_core::cli::Cli;
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::jira::RestBoard;
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::session::start::use_program;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_sessions::record::Record;
use prw_sessions::Session;
use prw_window::prw::{Prw, Told};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

pub const TITLE: &str = "pr-watch-dev";

pub struct ChatPrw {
    state_dir: StateDir,
    checkout: PathBuf,
    home: PathBuf,
    ctx: egui::Context,
}

impl ChatPrw {
    pub fn new(tools: &Path, ctx: egui::Context) -> ChatPrw {
        let program = ShipPrw::path(tools);
        use_program(std::fs::canonicalize(&program).unwrap_or(program));
        let home = DevHome::of(tools);
        let checkout = Self::checkout(tools);
        let state_dir = StateDir::new(home.join("state/devchat"));
        ChatPrw {
            state_dir,
            checkout,
            home: home.to_path_buf(),
            ctx,
        }
    }

    pub fn args(checkout: &Path) -> Value {
        json!({"folder": checkout, "name": TITLE})
    }

    pub fn checkout(tools: &Path) -> PathBuf {
        tools.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    pub fn claude_has_room(home: &Path, now: Timestamp) -> bool {
        let usage = home.join("usage");
        for name in ["usage-live.json", "usage-anchor.json"] {
            let Ok(text) = fs::read_to_string(usage.join(name)) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let Some(reset) = value["week_reset"]
                .as_str()
                .and_then(|raw| raw.parse::<Timestamp>().ok())
            else {
                continue;
            };
            if reset > now {
                if let Some(week) = value["week"].as_f64() {
                    return week < 100.0;
                }
            }
        }
        true
    }

    pub fn agy_has_room(home: &Path, now: Timestamp) -> bool {
        crate::watchdog::world::agy_has_room_in(&home.join("state"), now)
    }

    pub fn active_cli(home: &Path, state_dir: &Path, now: Timestamp) -> Cli {
        let pick = ChatProvider::load(state_dir);
        pick.resolve(
            Self::claude_has_room(home, now),
            Self::agy_has_room(home, now),
        )
    }

    pub fn prepare_provider(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        conn: &mut Connection,
        chat_id: Option<&str>,
        pick: ChatProvider,
        claude_has_room: bool,
        agy_has_room: bool,
    ) -> Cli {
        let active = pick.resolve(claude_has_room, agy_has_room);
        let _ = Settings::put(state_dir, &["sessions", "cli"], json!(active.word()));
        let _ = Settings::put(
            state_dir,
            &["sessions", "usage_fallback"],
            json!(pick == ChatProvider::Auto),
        );
        if let Some(id) = chat_id {
            if let Some(chat) = Chat::get(conn, id) {
                if !chat.session.is_empty() {
                    if let Ok(Some(record)) = Record::get(conn, &chat.session) {
                        if record.cli != active {
                            if record.state != "ended" {
                                let _ = sessions.end(&record.host);
                                let _ = Record::set_state(conn, &record.id, Session::Ended);
                            }
                            let _ = Chat::set(conn, &chat.id, Some(""), "stopped", "");
                        }
                    }
                }
            }
        }
        active
    }

    fn run(
        &self,
        work: impl FnOnce(&StateDir, &Path, &Path) -> (u16, Value) + Send + 'static,
    ) -> Receiver<Told> {
        let (send, receive) = channel();
        let (state_dir, checkout, home, ctx) = (
            self.state_dir.clone(),
            self.checkout.clone(),
            self.home.clone(),
            self.ctx.clone(),
        );
        std::thread::spawn(move || {
            let (status, body) = work(&state_dir, &checkout, &home);
            let _ = send.send(Told {
                ok: status < 300,
                body,
            });
            ctx.request_repaint();
        });
        receive
    }
}

pub fn first_words_for(checkout: &Path, home: &Path, cli: Cli) -> String {
    let mut lines = vec![
        format!(
            "This is pr-watch-dev, the devboard's dock chat, in {}.",
            checkout.display()
        ),
        "The settled choices: list their titles with grep -n '^- \\*\\*' DECISIONS.md, then open the files in decisions/ your work touches.".to_string(),
        format!("The waiting topics are in {}/topics/.", home.display()),
    ];
    if cli == Cli::Agy {
        lines.push(format!(
            "Read {}/topics/handover-agy.md and the open topics first, then answer. Follow AGENTS.md, load dev skills, and run under the dev guard.",
            home.display()
        ));
    }
    let topics = home.join("topics");
    lines.extend(
        Away::here()
            .mode()
            .map(|mode| topics::mode_line(&mode, &topics)),
    );
    lines.join("\n")
}

fn query(path: &str, key: &str) -> String {
    path.split_once('?')
        .map_or("", |(_, rest)| rest)
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| *name == key)
        .map_or_else(String::new, |(_, value)| value.to_string())
}

fn post(
    state_dir: &StateDir,
    checkout: &Path,
    home: &Path,
    path: &str,
    body: &Value,
    args: &Value,
) -> (u16, Value) {
    let mut conn = match store::open(&state_dir.db()) {
        Ok(conn) => conn,
        Err(why) => return (500, json!({"ok": false, "message": why.to_string()})),
    };
    let sessions = SessionHost::new(state_dir);
    let now = Timestamp::now();
    let pick = ChatProvider::load(state_dir);
    let claude_room = ChatPrw::claude_has_room(home, now);
    let agy_room = ChatPrw::agy_has_room(home, now);
    let active = if matches!(
        path,
        "/api/chat/open" | "/api/chat/send" | "/api/chat/clear"
    ) {
        let chat_id = match path {
            "/api/chat/send" => body["id"].as_str().map(String::from),
            "/api/chat/open" => Chat::find_open(&conn, args).map(|chat| chat.id),
            _ => None,
        };
        ChatPrw::prepare_provider(
            state_dir,
            &sessions,
            &mut conn,
            chat_id.as_deref(),
            pick,
            claude_room,
            agy_room,
        )
    } else {
        pick.resolve(claude_room, agy_room)
    };
    let first = first_words_for(checkout, home, active);
    let mut api = Api::new(
        state_dir,
        &sessions,
        &HostPrograms,
        &ClaudeCli,
        &HostNotifier,
        &mut conn,
        clock::now(),
    )
    .with_card(&first);
    match path {
        "/api/chat/open" => api.open(body, ""),
        "/api/chat/send" => api.send(body),
        "/api/chat/stop" => api.stop(body),
        "/api/chat/close" => api.close(body),
        "/api/chat/seen" => api.seen(body),
        "/api/chat/widget" => api.widget_action(body),
        "/api/chat/widget/close" => api.widget_close(body),
        "/api/chat/clear" => {
            let closed = api.close(body);
            if closed.0 >= 300 {
                return closed;
            }
            let opened = api.open(&json!({"args": args}), "");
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

impl Prw for ChatPrw {
    fn tool_read(&self, path: String) -> Receiver<Told> {
        self.run(move |state_dir, _, _| {
            let conn = match store::open(&state_dir.db()) {
                Ok(conn) => conn,
                Err(why) => return (500, json!({"ok": false, "message": why.to_string()})),
            };
            let since = query(&path, "since").parse().unwrap_or(0);
            let board = RestBoard::new(state_dir);
            View::of(state_dir, &conn, &board).read(&query(&path, "id"), since, clock::now())
        })
    }

    fn tool_post(&self, path: String, body: Value) -> Receiver<Told> {
        let args = Self::args(&self.checkout);
        self.run(move |state_dir, checkout, home| {
            post(state_dir, checkout, home, &path, &body, &args)
        })
    }
}
