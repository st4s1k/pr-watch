use super::nap::Nap;
use crate::standing::{Stage, Stop, WaitWhy};
use jiff::Zoned;

pub const GATE_WAIT: u64 = 1800;
pub const IDLE_WAIT: u64 = 300;
pub const BETWEEN: u64 = 30;
pub const MOST_TRIES: u32 = 2;
pub const LOCK_WAIT: u64 = 300;

pub const NEW_CODE: &str = "its code changed: it starts again on the new files";
pub const STOP_WAIT: &str = "STOP file: the wait ends";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoopEnd {
    Stopped,
    Stopping,
}

impl LoopEnd {
    pub fn stopped(w: &mut dyn PassWorld, words: &str) -> LoopEnd {
        w.standing_stop(Stop::ByYou);
        w.say(words);
        w.unstop();
        LoopEnd::Stopped
    }
}

pub trait PassWorld {
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    fn came(&mut self) -> bool;
    fn restart_held(&mut self) -> bool;
    fn unstop(&mut self);
    fn gate(&mut self) -> bool;
    fn week_full(&mut self) -> bool;
    fn room(&mut self) -> String;
    fn now(&mut self) -> Zoned;
    fn gate_file(&mut self) -> String;
    fn lock(&mut self) -> String;
    fn idle(&mut self) -> bool;
    fn set_idle(&mut self, on: bool);
    fn pause_mark(&mut self) -> String;
    fn wait_now(&mut self) -> String;
    fn waiting(&mut self, why: &str);
    fn code(&mut self) -> String;
    fn restart_me(&mut self);
    fn lane_name(&mut self) -> String {
        String::new()
    }
    fn code_diff(&mut self) -> Option<Vec<String>> {
        None
    }
    fn standing_init(&mut self) {}
    fn standing_stage(&mut self, _stage: Stage, _item: &str) {}
    fn standing_wait(&mut self, _why: Option<WaitWhy>, _until: Option<i64>) {}
    fn standing_stop(&mut self, _stop: Stop) {}
}

#[derive(Default)]
pub struct LockGate {
    said: String,
}

impl LockGate {
    pub fn take(&mut self, w: &mut dyn PassWorld) -> bool {
        let why = w.lock();
        if !why.is_empty() && why != self.said {
            w.say(&why);
        }
        if why.is_empty() && !self.said.is_empty() {
            w.say("the lock on origin is this Mac's: builds go on");
        }
        self.said = why;
        self.said.is_empty()
    }

    pub fn wait(&self, w: &mut dyn PassWorld) {
        w.standing_wait(Some(WaitWhy::Lock), None);
        Nap::stop(w, LOCK_WAIT, &mut |_| false);
        w.standing_wait(None, None);
    }
}

#[derive(Default)]
pub struct Tries {
    last: String,
    count: u32,
}

impl Tries {
    pub fn stuck(&mut self, text: &str) -> bool {
        self.count = if text == self.last { self.count + 1 } else { 1 };
        self.last = text.to_string();
        self.count > MOST_TRIES
    }

    pub fn again(&mut self) {
        self.count = self.count.saturating_sub(1);
    }
}
