use super::clock::Clock;
use super::config::SessionConfig;
use super::state::SessionState;
use crate::control::stop::StopAll;
use crate::ship::macwait::{Hold, POLL};

pub const LOOK: u64 = 30;
pub const PROBE_EVERY: i64 = 300;

pub const PAUSED_WHY: &str = "paused by you: no session starts until Resume";
pub const STOP_WHY: &str = "Stop now pressed: no session starts";

pub struct Waits;

pub struct Wait<'a> {
    pub file: &'a str,
    pub held: &'a str,
    pub item: &'a str,
    pub wait_only: bool,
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

    pub fn why_not(
        clock: &dyn Clock,
        state: &dyn SessionState,
        config: &dyn SessionConfig,
        held: &str,
    ) -> String {
        if StopAll::stops_now(&state.stopped()) && held.is_empty() {
            return STOP_WHY.to_string();
        }
        if state.paused() {
            return PAUSED_WHY.to_string();
        }
        if state.compact_wanted() {
            return crate::buildsdisk::COMPACT_WAIT.to_string();
        }
        if let Some(red) = state.red() {
            return format!(
                "paused: {}; goes on by itself when green",
                red.strip_prefix("red: ").unwrap_or(&red)
            );
        }
        Self::login_why(clock, state, config)
    }

    pub fn ready(
        clock: &dyn Clock,
        state: &dyn SessionState,
        config: &dyn SessionConfig,
        wait: &Wait,
        over: &mut dyn FnMut() -> bool,
    ) -> bool {
        let Wait {
            file,
            held,
            item,
            wait_only,
        } = *wait;
        let mut said = String::new();
        let mut h = Hold::default();
        let mut pause = None;
        loop {
            if over() {
                state.waiting("");
                return false;
            }
            if !item.is_empty() && state.item_parked(item) {
                state.waiting("");
                return false;
            }
            if state.came(file) && (!said.is_empty() || !h.said.is_empty() || !wait_only) {
                state.waiting("");
                return false;
            }
            let why = Self::why_not(clock, state, config, held);
            if why.is_empty() {
                drop(pause.take());
                if !said.is_empty() {
                    state.say("resumed: nothing paused, the health check is green");
                }
                said.clear();
                if config.mac_holds(&mut h) {
                    state.waiting(
                        h.said
                            .trim_start()
                            .strip_prefix("holds: ")
                            .unwrap_or(&h.said),
                    );
                    clock.sleep(POLL);
                    continue;
                }
                state.waiting("");
                return true;
            }
            if why != said {
                state.say(&why);
                state.waiting(if why == PAUSED_WHY || why == STOP_WHY {
                    ""
                } else {
                    &why
                });
            }
            pause.get_or_insert_with(|| crate::pausespan::PauseSpan::of(&why).entered());
            said = why;
            clock.sleep(LOOK);
        }
    }
}
