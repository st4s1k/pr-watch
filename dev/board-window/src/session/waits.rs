use super::clock::Clock;
use super::config::SessionConfig;
use super::state::SessionState;
use crate::control::holds::Bar;
use crate::control::stop::StopAll;
use crate::ship::macwait::{Hold, POLL};
use crate::standing::{self, WaitWhy};

pub const LOOK: u64 = 30;
pub const PROBE_EVERY: i64 = 300;

pub const PAUSED_WHY: &str = "paused by you: no session starts until Resume";
pub const STOP_WHY: &str = "Stop now pressed: no session starts";
const GOES_ON_WHEN_GREEN: &str = "; goes on by itself when green";

pub struct Waits;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    Go { waited: bool },
    Ended,
    HolderGoesOn,
}

pub struct Wait<'a> {
    pub file: &'a str,
    pub held: &'a str,
    pub item: &'a str,
    pub wait_only: bool,
}

enum HoldWhy {
    Clear,
    Wait(String),
    SkipWait(&'static str),
    Unread(String),
}

impl Waits {
    pub fn login_failed(clock: &dyn Clock, state: &dyn SessionState) {
        if state.login_read().is_empty() {
            let text = format!("{}\n{}\n", clock.clock(), clock.seconds());
            state.login_write(&text);
        }
    }

    pub fn login_why(
        clock: &dyn Clock,
        state: &dyn SessionState,
        config: &dyn SessionConfig,
    ) -> String {
        let text = state.login_read();
        let mut lines = text.split('\n');
        let at = lines.next().unwrap_or("");
        if at.is_empty() {
            return String::new();
        }
        let probed: i64 = lines
            .next()
            .and_then(|l| l.trim().parse().ok())
            .unwrap_or(0);
        let said = format!("login failed at {at}, waiting");
        if clock.seconds() - probed < PROBE_EVERY {
            return said;
        }
        if !config.probe() {
            let text = format!("{at}\n{}\n", clock.seconds());
            state.login_write(&text);
            return said;
        }
        state.login_clear();
        let line = format!("{said}; started again at {}", clock.clock());
        state.say(&line);
        String::new()
    }

    fn why_of(
        clock: &dyn Clock,
        state: &dyn SessionState,
        config: &dyn SessionConfig,
        held: &str,
    ) -> HoldWhy {
        if StopAll::stops_now(&state.stopped()) && held.is_empty() {
            return HoldWhy::SkipWait(STOP_WHY);
        }
        if let Some(why) = state.mac_wait() {
            return HoldWhy::Wait(why.to_string());
        }
        match state.paused() {
            Some(Bar::Paused) => return HoldWhy::SkipWait(PAUSED_WHY),
            Some(Bar::Unread(why)) => return HoldWhy::Unread(why),
            None => {}
        }
        if let Some(red) = state.red() {
            return HoldWhy::Wait(format!(
                "paused: {}{GOES_ON_WHEN_GREEN}",
                red.strip_prefix("red: ").unwrap_or(&red)
            ));
        }
        let login = Self::login_why(clock, state, config);
        if login.is_empty() {
            HoldWhy::Clear
        } else {
            HoldWhy::Wait(login)
        }
    }

    pub fn why_not(
        clock: &dyn Clock,
        state: &dyn SessionState,
        config: &dyn SessionConfig,
        held: &str,
    ) -> String {
        match Self::why_of(clock, state, config, held) {
            HoldWhy::Clear => String::new(),
            HoldWhy::Wait(why) | HoldWhy::Unread(why) => why,
            HoldWhy::SkipWait(why) => why.to_string(),
        }
    }

    pub fn ready(
        clock: &dyn Clock,
        state: &dyn SessionState,
        config: &dyn SessionConfig,
        wait: &Wait,
        over: &mut dyn FnMut() -> bool,
    ) -> Ready {
        let Wait {
            file,
            held,
            item,
            wait_only,
        } = *wait;
        let mut said = String::new();
        let mut h = Hold::default();
        let mut pause = None;
        let mut waited = false;
        let mut unread = false;
        loop {
            if over() {
                return Self::end(state, Ready::Ended, unread);
            }
            if !item.is_empty() && state.item_parked(item) {
                return Self::end(state, Ready::Ended, unread);
            }
            if state.came(file) && (!said.is_empty() || !h.said.is_empty() || !wait_only) {
                return Self::end(state, Ready::Ended, unread);
            }
            let (why, write_wait, is_unread) = match Self::why_of(clock, state, config, held) {
                HoldWhy::Clear => (String::new(), true, false),
                HoldWhy::Wait(why) => (why, true, false),
                HoldWhy::SkipWait(why) => (why.to_string(), false, false),
                HoldWhy::Unread(why) => (why, false, true),
            };
            unread = is_unread;
            if why.is_empty() {
                drop(pause.take());
                if !said.is_empty() {
                    state.say("resumed: nothing paused, the health check is green");
                }
                said.clear();
                if config.mac_holds(&mut h) {
                    let hold = h.said.trim_start().strip_prefix("holds: ");
                    let hold = hold.unwrap_or(&h.said);
                    if !held.is_empty() {
                        return Self::holder_goes_on(state, hold, false);
                    }
                    state.waiting(hold);
                    standing::update_current(|s, now| s.set_wait(WaitWhy::Hold, None, now));
                    waited = true;
                    clock.nap(POLL);
                    continue;
                }
                return Self::end(state, Ready::Go { waited }, false);
            }
            if !held.is_empty() {
                return Self::holder_goes_on(state, &why, unread);
            }
            if why != said {
                state.say(&why);
                if !unread {
                    state.waiting(if write_wait { &why } else { "" });
                }
            }
            standing::update_current(|s, now| {
                s.set_wait(WaitWhy::from_wait_text(&why), None, now);
            });
            pause.get_or_insert_with(|| crate::pausespan::PauseSpan::of(&why).entered());
            said = why;
            waited = true;
            clock.nap(LOOK);
        }
    }

    fn holder_goes_on(state: &dyn SessionState, why: &str, unread: bool) -> Ready {
        let why = why.strip_suffix(GOES_ON_WHEN_GREEN).unwrap_or(why);
        state.say(&format!("{why}; the lock's holder does not wait"));
        Self::end(state, Ready::HolderGoesOn, unread)
    }

    fn end(state: &dyn SessionState, ready: Ready, unread: bool) -> Ready {
        if !unread {
            state.waiting("");
        }
        standing::update_current(standing::Standing::clear_wait);
        ready
    }
}
