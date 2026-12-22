use crate::around::Around;
use crate::reading::Reading;
use prw_types::leave::Leave;
use std::path::Path;
use std::sync::mpsc::Receiver;

const LONGEST: f64 = 120.0;

enum State {
    Running,
    Stopping { since: f64, done: Receiver<String> },
    Leaving { done: Receiver<String> },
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
    pub fn begin(&mut self, around: &dyn Around, now: f64, reason: &str) {
        if matches!(self.state, State::Running) {
            self.state = State::Stopping {
                since: now,
                done: around.stop_everything(reason),
            };
        }
    }

    pub fn leave(&mut self, around: &dyn Around, shown: bool, reason: &str) {
        self.state = State::Leaving {
            done: around.leaving(shown, reason),
        };
    }

    pub fn restart(&mut self, around: &dyn Around, shown: bool) {
        if matches!(self.state, State::Running) {
            self.leave(around, shown, Leave::Restart.reason());
        }
    }

    pub fn leave_to(&mut self, around: &dyn Around, bundle: &Path, shown: bool, reason: &str) {
        if matches!(self.state, State::Running) {
            self.state = State::Leaving {
                done: around.leaving_to(bundle, shown, reason),
            };
        }
    }

    pub fn is_leaving(&self) -> bool {
        matches!(self.state, State::Leaving { .. })
    }

    pub fn left(&mut self) -> bool {
        let over = matches!(&self.state, State::Leaving { done } if Self::ended(done));
        if over {
            self.state = State::Stopped;
        }
        over
    }

    fn ended(done: &Receiver<String>) -> bool {
        Reading::<String>::recv_raw(done).is_some()
    }

    pub fn is_stopping(&self) -> bool {
        matches!(self.state, State::Stopping { .. })
    }

    pub fn finished(&mut self, now: f64) -> bool {
        let over = match &self.state {
            State::Stopping { since, done } => Self::ended(done) || now - since >= LONGEST,
            State::Stopped => return true,
            State::Running | State::Leaving { .. } => return false,
        };
        if over {
            self.state = State::Stopped;
        }
        over
    }

    pub fn on_exit(&mut self, around: &dyn Around) {
        match std::mem::replace(&mut self.state, State::Stopped) {
            State::Running => around.wait_exit(None, "window close"),
            State::Stopping { done, .. } | State::Leaving { done } => {
                around.wait_exit(Some(done), "window close");
            }
            State::Stopped => {}
        }
    }

    pub fn leave_alone(&mut self) {
        self.state = State::Stopped;
    }
}
