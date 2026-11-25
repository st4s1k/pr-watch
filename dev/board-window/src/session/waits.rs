// The waits before a Claude session starts (they were runner/ts/waits.ts's `ready` and login.ts): not while the maintainer
// paused the runners (the dev board's Pause), not while Stop now ends everything (a step that holds a lock goes on: it
// finishes first), not while the health check is red, not while a login failure waits for its probe (state/login-failed),
// not while a ticket session waits for the Mac (ship/macwait.rs). The login wait (the maintainer, 2026-10-22: "yes"; the
// account lost Claude Code access for 26 min and the runners stopped for good): a session that ends on a login failure
// writes state/login-failed; one small probe, at most every 5 min, finds when the login works again.
// Pure: the world comes in as a `World`.
use super::World;
use crate::control::stop::StopAll;
use crate::ship::macwait::{Hold, POLL};

pub const LOOK: u64 = 30; // seconds between two looks while a session may not start
pub const PROBE_EVERY: i64 = 300; // seconds between two probes of the login

pub const PAUSED_WHY: &str = "paused by you: no Claude session starts until Resume";
pub const STOP_WHY: &str = "Stop now pressed: no Claude session starts";

/// The waits before a Claude session starts
pub struct Waits;

impl Waits {
    /// A session ended on a login failure: the first one writes the file (the time it failed)
    pub fn login_failed(w: &mut dyn World) {
        if w.login_read().is_empty() {
            let text = format!("{}\n{}\n", w.clock(), w.seconds());
            w.login_write(&text);
        }
    }

    /// Why no session may start on the login now, "" when one may. While the file is there the probe runs at most every 5 min;
    /// when it works the file goes and the line is said once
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

    /// Why no Claude session may start now, "" when one may; `held`: the lock this runner holds, so its sessions start while
    /// stopping now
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

    /// Returns once a Claude session may start: true; false when its stop came first (`file`: its lane id). Each new reason to
    /// wait is said once (a wait by a rule is also given to the runner's holds), and "resumed" once it ends. A ticket session that
    /// waits for the Mac holds every start, looked at every 10 s. `wait_only`: the stop ends a wait only, never a start that has
    /// none (a session of an item that goes on when its runner's stop came). `over`: ends the wait too, at each look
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
                w.waiting(""); // the item the wait is for has ended meanwhile (a ship's fix session)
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
                }); // yours are holds of their own, not waits
            }
            said = why;
            w.sleep(LOOK);
        }
    }
}
