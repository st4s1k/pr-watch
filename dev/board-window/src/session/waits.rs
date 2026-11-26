use super::World;
use crate::control::stop::StopAll;
use crate::ship::macwait::{Hold, POLL};

pub const LOOK: u64 = 30;
pub const PROBE_EVERY: i64 = 300;

pub const PAUSED_WHY: &str = "paused by you: no Claude session starts until Resume";
pub const STOP_WHY: &str = "Stop now pressed: no Claude session starts";

pub struct Waits;

impl Waits {
    pub fn login_failed(w: &mut dyn World) {
        if w.login_read().is_empty() {
            let text = format!("{}\n{}\n", w.clock(), w.seconds());
            w.login_write(&text);
        }
    }

    pub fn login_why(w: &mut dyn World) -> String {
        let text = w.login_read();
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
        if w.seconds() - probed < PROBE_EVERY {
            return said;
        }
        if !w.probe() {
            let text = format!("{at}\n{}\n", w.seconds());
            w.login_write(&text);
            return said;
        }
        w.login_clear();
        let line = format!("{said}; started again at {}", w.clock());
        w.say(&line);
        String::new()
    }

    pub fn why_not(w: &mut dyn World, held: &str) -> String {
        if StopAll::stops_now(&w.stopped()) && held.is_empty() {
            return STOP_WHY.to_string();
        }
        if w.paused() {
            return PAUSED_WHY.to_string();
        }
        if let Some(red) = w.red() {
            return format!(
                "paused: {}; goes on by itself when green",
                red.strip_prefix("red: ").unwrap_or(&red)
            );
        }
        Self::login_why(w)
    }

    pub fn ready(
        w: &mut dyn World,
        file: &str,
        held: &str,
        item: &str,
        wait_only: bool,
        over: &mut dyn FnMut() -> bool,
    ) -> bool {
        let mut said = String::new();
        let mut h = Hold::default();
        loop {
            if over() {
                w.waiting("");
                return false;
            }
            if !item.is_empty() && w.item_parked(item) {
                w.waiting("");
                return false;
            }
            if w.came(file) && (!said.is_empty() || !h.said.is_empty() || !wait_only) {
                w.waiting("");
                return false;
            }
            let why = Self::why_not(w, held);
            if why.is_empty() {
                if !said.is_empty() {
                    w.say("resumed: nothing paused, the health check is green");
                }
                said.clear();
                if w.mac_holds(&mut h) {
                    w.waiting(
                        h.said
                            .trim_start()
                            .strip_prefix("holds: ")
                            .unwrap_or(&h.said),
                    );
                    w.sleep(POLL);
                    continue;
                }
                w.waiting("");
                return true;
            }
            if why != said {
                w.say(&why);
                w.waiting(if why == PAUSED_WHY || why == STOP_WHY {
                    ""
                } else {
                    &why
                });
            }
            said = why;
            w.sleep(LOOK);
        }
    }
}
