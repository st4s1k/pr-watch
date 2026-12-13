use crate::around::Around;
use std::sync::mpsc::{Receiver, TryRecvError};

const LONGEST: f64 = 120.0;

enum State {
    Running,
    Stopping { since: f64, done: Receiver<String> },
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

    pub fn is_stopping(&self) -> bool {
        matches!(self.state, State::Stopping { .. })
    }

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

    pub fn on_exit(&mut self, around: &dyn Around) {
        match std::mem::replace(&mut self.state, State::Stopped) {
            State::Running => {
                let _ = around.stop_everything("window close").recv();
            }
            State::Stopping { done, .. } => {
                let _ = done.recv();
            }
            State::Stopped => {}
        }
    }

    pub fn leave_alone(&mut self) {
        self.state = State::Stopped;
    }
}
