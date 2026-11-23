// Quit: everything of PR Watch stops first (`prw quit`), then the app ends. The window and the icon go at once; the app ends when
// the stop is done (a running check is waited for), or after two minutes whatever it still does. A way out that is not Quit (the
// system's own, Cmd-Q or a logout) stops it too, as the app ends. An update's swap and an uninstall end the app at once.
use crate::around::Around;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How long the stop may take, in seconds.
const LONGEST: f64 = 120.0;

enum State {
    /// Nothing is stopping: the app runs.
    Running,
    Stopping {
        since: f64,
        done: Receiver<String>,
    },
    /// Everything is stopped, or nothing is to be.
    Stopped,
}

pub struct Quit {
    state: State,
}

impl Default for Quit {
    fn default() -> Self {
        Quit {
            state: State::Running,
        }
    }
}

impl Quit {
    /// Starts the stop. A second ask while one runs does nothing.
    pub fn begin(&mut self, around: &dyn Around, now: f64) {
        if matches!(self.state, State::Running) {
            self.state = State::Stopping {
                since: now,
                done: around.stop_everything(),
            };
        }
    }

    pub fn is_stopping(&self) -> bool {
        matches!(self.state, State::Stopping { .. })
    }

    /// Whether the stop is over (done, or too long): the app may end.
    pub fn finished(&mut self, now: f64) -> bool {
        let over = match &self.state {
            State::Stopping { since, done } => {
                !matches!(done.try_recv(), Err(TryRecvError::Empty)) || now - since >= LONGEST
            }
            State::Stopped => return true,
            State::Running => return false,
        };
        if over {
            self.state = State::Stopped;
        }
        over
    }

    /// The app ends without a Quit asked (Cmd-Q, a logout): what is not stopped stops now, and this waits for it.
    pub fn on_exit(&mut self, around: &dyn Around) {
        match std::mem::replace(&mut self.state, State::Stopped) {
            State::Running => {
                let _ = around.stop_everything().recv();
            }
            State::Stopping { done, .. } => {
                let _ = done.recv();
            }
            State::Stopped => {}
        }
    }

    /// The app ends and nothing is stopped: an update's swap, an uninstall.
    pub fn leave_alone(&mut self) {
        self.state = State::Stopped;
    }
}
