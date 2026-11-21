//! `prw window`: the egui window of PR Watch. It reads state through `prw serve`, as the page does, and presses its buttons
//! the same way; it keeps no state of its own but the layout of its panes (`StateDir::window_layout`).
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use prw_core::action::LoopButton;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Reply};
use prw_window::icon::AppIcon;
use prw_window::prw::Prw;
use prw_window::window::Window;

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
}

#[cfg(test)]
#[path = "tests/windowwords.rs"]
mod tests;
