use crate::away::Away;
use crate::cmds::devhome::DevHome;
use crate::ship::prw::Prw as ShipPrw;
use crate::topics;
use eframe::egui;
use prw_chat::api::Api;
use prw_chat::view::View;
use prw_core::claudecli::ClaudeCli;
use prw_core::clock;
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::session::start::use_program;
use prw_core::statedir::StateDir;
use prw_core::store;
use prw_window::prw::{Prw, Told};
use serde_json::{json, Value};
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

    fn run(
        &self,
        work: impl FnOnce(&StateDir, &str) -> (u16, Value) + Send + 'static,
    ) -> Receiver<Told> {
        let (send, receive) = channel();
        let (state_dir, checkout, home, ctx) = (
            self.state_dir.clone(),
            self.checkout.clone(),
            self.home.clone(),
            self.ctx.clone(),
        );
        std::thread::spawn(move || {
            let first = first_words(&checkout, &home);
            let (status, body) = work(&state_dir, &first);
            let _ = send.send(Told {
                ok: status < 300,
                body,
            });
            ctx.request_repaint();
        });
        receive
    }
}

fn first_words(checkout: &Path, home: &Path) -> String {
    let mut lines = vec![
        format!(
            "This is pr-watch-dev, the devboard's dock chat, in {}.",
            checkout.display()
        ),
        "The settled choices: list their titles with grep -n '^- \\*\\*' DECISIONS.md, then open the files in decisions/ your work touches.".to_string(),
        format!("The waiting topics are in {}/topics/.", home.display()),
    ];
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

fn post(state_dir: &StateDir, first: &str, path: &str, body: &Value, args: &Value) -> (u16, Value) {
    let mut conn = match store::open(&state_dir.db()) {
        Ok(conn) => conn,
        Err(why) => return (500, json!({"ok": false, "message": why.to_string()})),
    };
    let sessions = SessionHost::new(state_dir);
    let mut api = Api::new(
        state_dir,
        &sessions,
        &HostPrograms,
        &ClaudeCli,
        &HostNotifier,
        &mut conn,
        clock::now(),
    )
    .with_card(first);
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
        self.run(move |state_dir, _| {
            let conn = match store::open(&state_dir.db()) {
                Ok(conn) => conn,
                Err(why) => return (500, json!({"ok": false, "message": why.to_string()})),
            };
            let since = query(&path, "since").parse().unwrap_or(0);
            View::of(state_dir, &conn).read(&query(&path, "id"), since, clock::now())
        })
    }

    fn tool_post(&self, path: String, body: Value) -> Receiver<Told> {
        let args = Self::args(&self.checkout);
        self.run(move |state_dir, first| post(state_dir, first, &path, &body, &args))
    }
}
