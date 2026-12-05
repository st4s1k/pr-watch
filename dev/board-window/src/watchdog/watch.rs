use super::daily::Daily;
use super::flowlook::FlowLook;
use super::handover::Handover;
use super::healthlook::HealthLook;
use super::lane::{Lane, HAND};
use super::look::Look;
use super::seen::Seen;
use super::trouble::Trouble;
use super::world::Real;
use super::WatchWorld;
use crate::loops::cmd::{LoopCmd, UntilStop};
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

pub const LOOK: u64 = 60;
const UP: &str = ".watchdog-up";
const NAP: u64 = 120;

pub struct Watch;

impl Watch {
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
            super::WatchWorld::say,
            rest,
        )
    }

    pub fn run(w: &mut dyn WatchWorld) {
        let code = w.code();
        Watch::first_marks(w);
        loop {
            w.sleep(LOOK);
            if w.stopped() {
                return;
            }
            if w.code() != code {
                w.say("watchdog: its code changed: it starts again on the new files");
                return w.again();
            }
            Watch::look_once(w);
            Watch::guarded(w, "cut or flow look", |w| {
                Daily::cut_left(w);
                FlowLook::run(w);
            });
            Watch::guarded(w, "health look", HealthLook::run);
            Watch::guarded(w, "systems look", |w| {
                Daily::systems_due(w);
                Daily::finder_due(w);
                Daily::docs_due(w);
            });
            Watch::guarded(w, "groom look", Daily::groom_look);
            Watch::guarded(w, "dig look", Daily::dig_look);
            Watch::guarded(w, "dev chat handover", Handover::look);
            Watch::guarded(w, "orphan net", |w| w.orphan_net());
            Watch::guarded(w, "target net", |w| w.target_net());
            Watch::guarded(w, "sonar net", |w| w.sonar_net());
            Watch::guarded(w, "spend now", |w| {
                let now = w.seconds() * 1000;
                crate::spend::tick(Path::new(&w.tools()), now);
            });
        }
    }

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
            if w.there(&format!(".restart-{}", l.tmux)) || l.paused_by_you(w) {
                continue;
            }
            let k = Look::at(w, &l, &now);
            let running = w.has(l.tmux);
            if !running && l.runner && w.running(HAND) {
                continue;
            }
            let was_up = up.iter().any(|name| name == l.tmux);
            up.retain(|name| name != l.tmux || running);
            if running && !was_up {
                up.push(l.tmux.to_string());
            }
            w.write(
                UP,
                &up.iter().fold(String::new(), |mut out, name| {
                    let _ = writeln!(out, "{name}");
                    out
                }),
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

    fn watched(w: &mut dyn WatchWorld, panes: &[(String, String)]) -> Vec<Lane> {
        let mut all = Lane::all();
        let sessions = w.read("sessions.json");
        all.extend(Lane::workers(&sessions, panes));
        all
    }

    fn guarded(w: &mut dyn WatchWorld, what: &str, look: impl FnOnce(&mut dyn WatchWorld)) {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| look(&mut *w))) {
            w.say(&format!(
                "watchdog: {what} failed ({})",
                LoopCmd::panic_line(panic.as_ref())
            ));
        }
    }
}
