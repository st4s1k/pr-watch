// `prw-dev run watch`: the watchdog until Stop (it was `node cli.mjs watch`; control/runners.rs starts it in tmux pr-watch-watchdog).
// The program failing in a look is said once while it is the same, then the watchdog tries again in 2 min, unless Stop came
// meanwhile (loops/cmd.rs's `UntilStop`). Node's watchdog ended with exit 1. The loop itself: one look at every lane
// (`look_once`), then the clock's jobs; the world comes in as a WatchWorld.
use super::daily::Daily;
use super::flowlook::FlowLook;
use super::healthlook::HealthLook;
use super::lane::{Lane, HAND};
use super::look::Look;
use super::seen::Seen;
use super::trouble::Trouble;
use super::world::Real;
use super::WatchWorld;
use crate::loops::cmd::{LoopCmd, UntilStop};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

pub const LOOK: u64 = 60; // seconds between two looks
const UP: &str = ".watchdog-up"; // the lanes' tmux sessions it saw running at its last look
const NAP: u64 = 120; // seconds before it tries again

/// The watchdog's loop
pub struct Watch;

impl Watch {
    /// Always 0: the watchdog ends at Stop, or its pane starts it again on new code
    pub fn main(tools: &Path) -> i32 {
        let rest = |w: &mut Real| {
            w.nap(NAP);
            w.stopped()
        };
        UntilStop {
            failed: "watchdog: it failed in prw-dev",
            bye: "",
        }
        .run(
            || Real::at(tools),
            |w| Watch::run(w),
            |w, line| w.say(line),
            rest,
        )
    }

    /// `prw-dev run watch`: until the devboard's Stop, or until its code changed (it starts again on the new program)
    pub fn run(w: &mut dyn WatchWorld) {
        let code = w.code();
        Watch::first_marks(w);
        loop {
            w.sleep(LOOK);
            if w.stopped() {
                return; // the devboard's Stop: nothing is started again
            }
            if w.code() != code {
                w.say("watchdog: its code changed: it starts again on the new files");
                return w.again();
            }
            Watch::look_once(w);
            Watch::guarded(w, "cut or flow look", |w| {
                Daily::cut_left(w);
                FlowLook::run(w); // PR Watch's flow, at most once per 10 min
            });
            Watch::guarded(w, "health look", HealthLook::run); // the dev and app health, at most once per 10 min
            Watch::guarded(w, "systems look", |w| {
                Daily::systems_due(w); // the three systems' run after a new tag, in a session of its own
                Daily::finder_due(w); // the Refactor lane's finder pass, once a day
            });
            Watch::guarded(w, "groom look", Daily::groom_look); // the queue groom's code check, and its model sweep when due
            Watch::guarded(w, "orphan net", |w| w.orphan_net()); // a session's busy loops that its own sweep missed
            Watch::guarded(w, "target net", |w| w.target_net()); // the build files' net, at most hourly while the disk has room
        }
    }

    /// One look at every lane, at most one doctor in it: true when it acted (the next look sees the world after it). The lanes it
    /// saw running are kept in state/.watchdog-up, so one gone since is seen after its own restart too
    pub fn look_once(w: &mut dyn WatchWorld) -> bool {
        let now = Seen::now(w);
        let mut up: Vec<String> = w
            .read(UP)
            .lines()
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect();
        for l in Watch::watched(w, &now.panes) {
            if w.stopped() {
                return false;
            }
            // a planned restart starts it itself; paused by you: no doctor until Resume (a builder over the count is watched only while it runs)
            if w.there(&format!(".restart-{}", l.tmux)) || l.paused_by_you(w) {
                continue;
            }
            let k = Look::at(w, &l, &now);
            let running = w.has(l.tmux);
            if !running && l.runner && w.running(HAND) {
                continue; // a push, a fix or a park by hand: after it
            }
            let was_up = up.iter().any(|name| name == l.tmux);
            up.retain(|name| name != l.tmux || running);
            if running && !was_up {
                up.push(l.tmux.to_string());
            }
            w.write(
                UP,
                &up.iter()
                    .map(|name| format!("{name}\n"))
                    .collect::<String>(),
            );
            let acted = (l.runner && l.key != "tools" && Trouble::release(w, &l, &k))
                || (!running && Trouble::down(w, &l, &k, was_up))
                || (running && Trouble::stuck(w, &l, &k));
            if acted {
                return true;
            }
        }
        false
    }

    /// What went wrong before it first started is settled by whoever started it: each lane's mark is its last line now. A count
    /// saved before is made a line, once
    pub fn first_marks(w: &mut dyn WatchWorld) {
        let log = Lane::lines_by_key(&w.lines());
        let panes = w.panes();
        for l in Watch::watched(w, &panes) {
            let mine = Lane::lines_of(&log, l.key);
            let saved = w.lane_mark(l.key, "seen");
            let body = saved.strip_suffix('\n').unwrap_or(&saved);
            if saved.is_empty() || (!body.is_empty() && body.bytes().all(|b| b.is_ascii_digit())) {
                let upto = if saved.is_empty() {
                    mine.len()
                } else {
                    l.seen(w, mine)
                };
                l.mark(w, mine, upto);
            }
        }
    }

    /// Every lane a look takes: the fixed ones, then the build lanes' builders 2 up (and any over the count still running)
    fn watched(w: &mut dyn WatchWorld, panes: &[(String, String)]) -> Vec<Lane> {
        let mut all = Lane::all();
        let sessions = w.read("sessions.json");
        all.extend(Lane::builders(&sessions, panes));
        all
    }

    /// One look of the loop that must never end the watchdog: its failing is one line
    fn guarded(w: &mut dyn WatchWorld, what: &str, look: impl FnOnce(&mut dyn WatchWorld)) {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| look(&mut *w))) {
            w.say(&format!(
                "watchdog: {what} failed ({})",
                LoopCmd::panic_line(panic.as_ref())
            ));
        }
    }
}
