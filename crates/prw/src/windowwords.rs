//! `prw window`: the egui window of PR Watch. It reads state through `prw serve`, as the page does, and presses its buttons
//! the same way; it keeps no state of its own but the layout of its panes (`StateDir::window_layout`).
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use prw_core::action::LoopButton;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Reply};
use prw_window::icon::AppIcon;
use prw_window::myprs::MyPrs;
use prw_window::prw::{CardAction, Prw};
use prw_window::window::Window;
use serde_json::json;

use crate::app::App;

pub struct WindowWords<'a> {
    pub(crate) app: &'a App,
}

impl WindowWords<'_> {
    /// Opens the window and answers when it is closed.
    pub fn open(&self) -> Reply {
        let state_dir = self.app.state_dir();
        Window::open(
            state_dir.window_layout(),
            Box::new(Served(state_dir.clone())),
        )
        .map_err(|failed| usage(format!("the window did not open: {failed}")))?;
        Ok(String::new())
    }

    /// Writes PR Watch's app icon to `path` (`.icns`, `.ico`, or `.png`).
    pub fn icon(path: &str, size: Option<u32>) -> Reply {
        AppIcon::write_file(Path::new(path), size)
            .map_err(|failed| usage(format!("the app icon could not be written: {failed}")))?;
        Ok(String::new())
    }
}

/// The window's door to `prw`: a button it presses is the page's, answered by the running `prw serve`.
struct Served(StateDir);

impl Served {
    /// The address and the body of the page's own press that a card action is.
    fn request(action: CardAction) -> (&'static str, serde_json::Value) {
        match action {
            CardAction::AutoFix {
                repo, number, on, ..
            } => (
                "/api/action",
                json!({"action": "thread-autofix", "repo": repo, "pr": number, "on": on}),
            ),
            CardAction::AutoPush {
                repo, number, on, ..
            } => (
                "/api/action",
                json!({"action": "thread-autopush", "repo": repo, "pr": number, "on": on}),
            ),
            CardAction::Press {
                repo, number, word, ..
            } => (
                "/api/action",
                json!({"action": word, "repo": repo, "pr": number}),
            ),
            CardAction::Start { repo, number, .. } => (
                "/api/action",
                json!({"action": "thread-tell", "repo": repo, "pr": number, "do": "start"}),
            ),
            CardAction::Fold { key, part, open } => (
                "/api/my-prs/fold",
                json!({"key": key, "part": part, "open": open}),
            ),
            CardAction::Group { group, open } => {
                ("/api/my-prs/group", json!({"group": group, "open": open}))
            }
        }
    }
}

impl Prw for Served {
    /// The page's Check now: `prw run`, on a thread of its own so the window keeps drawing. The answer is what `prw run`
    /// says, or why it could not.
    fn check_now(&self) -> Receiver<String> {
        let (send, receive) = mpsc::channel();
        let state_dir = self.0.clone();
        std::thread::spawn(move || {
            let words = match prw_serve::Serve::of(&state_dir).press(LoopButton::Run, false) {
                Ok(said) => said.trim_end().to_string(),
                Err(failure) => failure.line,
            };
            let _ = send.send(words);
        });
        receive
    }

    /// Reads `GET /api/my-prs` from the running `prw serve` on its own thread; 200 is parsed, anything else gives its line.
    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        let (send, receive) = mpsc::channel();
        let state_dir = self.0.clone();
        std::thread::spawn(move || {
            let reply = match prw_serve::Serve::of(&state_dir).get("/api/my-prs") {
                Ok((200, body)) => MyPrs::parse(&body)
                    .map_err(|err| format!("could not read My PRs answer: {err}")),
                Ok((status, body)) => {
                    let msg = serde_json::from_str::<serde_json::Value>(&body)
                        .ok()
                        .and_then(|v| v["message"].as_str().map(str::to_string))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("prw serve answered HTTP {status}"));
                    Err(msg)
                }
                Err(failure) => Err(failure.line),
            };
            let _ = send.send(reply);
        });
        receive
    }

    /// Posts a card action to the running `prw serve`: a switch or a press to `POST /api/action`, a fold to
    /// `POST /api/my-prs/fold`, a group's fold to `POST /api/my-prs/group`.
    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        let (send, receive) = mpsc::channel();
        let state_dir = self.0.clone();
        let (path, body) = Self::request(action);
        let body = body.to_string();
        std::thread::spawn(move || {
            let reply = match prw_serve::Serve::of(&state_dir).post(path, &body) {
                Ok((status, raw)) => {
                    let parsed = serde_json::from_str::<serde_json::Value>(&raw).ok();
                    let said = parsed
                        .as_ref()
                        .and_then(|v| v["message"].as_str().map(str::to_string))
                        .filter(|s| !s.is_empty());
                    if status == 200 && parsed.as_ref().is_some_and(|v| v["ok"] == true) {
                        Ok(said.unwrap_or_default())
                    } else {
                        Err(said.unwrap_or_else(|| format!("prw serve answered HTTP {status}")))
                    }
                }
                Err(failure) => Err(failure.line),
            };
            let _ = send.send(reply);
        });
        receive
    }
}

#[cfg(test)]
#[path = "tests/windowwords.rs"]
mod tests;
