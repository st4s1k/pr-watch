use super::autoscale::{AutoScale, RealAutoScale};
use super::claudecheck::RealClaudeSource;
use super::clock::Clock;
use super::daily::Daily;
use super::doctor::Doctor;
use super::flowlook::FlowLook;
use super::handover::Handover;
use super::health::Health;
use super::healthlook::HealthLook;
use super::lane::{Lane, HAND};
use super::look::Look;
use super::pressure::{self, PressureWorld, RealPressure};
use super::releases::Releases;
use super::seen::Seen;
use super::sessions::Sessions;
use super::state::{read_holds, WatchState};
use super::trouble::Trouble;
use super::world::Real;
use crate::control::HostSessions;
use crate::loops::cmd::{LoopCmd, UntilStop};
use crate::standing::Standing;
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::time::Duration;

pub const LOOK: u64 = 60;
pub(crate) const UP: &str = ".watchdog-up";
pub(crate) const UP_FRESH: Duration = Duration::from_mins(10);
const NAP: u64 = 120;
const REFUSED: &str = ".spawn-refused";
const BACK_OFF: i64 = 600;

pub struct Watch<'a> {
    clock: &'a dyn Clock,
    state: &'a dyn WatchState,
    sessions: &'a dyn Sessions,
    releases: &'a dyn Releases,
    health: &'a dyn Health,
    pressure: &'a dyn PressureWorld,
    high_load_ticks: Cell<u32>,
}

impl<'a> Watch<'a> {
    pub fn new(
        clock: &'a dyn Clock,
        state: &'a dyn WatchState,
        sessions: &'a dyn Sessions,
        releases: &'a dyn Releases,
        health: &'a dyn Health,
        pressure: &'a dyn PressureWorld,
    ) -> Self {
        Self {
            clock,
            state,
            sessions,
            releases,
            health,
            pressure,
            high_load_ticks: Cell::new(0),
        }
    }

    pub fn main(tools: &Path) -> i32 {
        if let Err(why) = HostSessions::program() {
            eprintln!("{why}");
            return 1;
        }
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
            |w| Watch::new(w, w, w, w, w, &RealPressure::at(tools)).run(),
            |w, line| w.say(line),
            rest,
        )
    }

    pub fn run(&self) {
        let code = self.releases.code();
        self.first_marks();
        loop {
            self.clock.sleep(LOOK);
            if self.state.stopped() {
                return;
            }
            if self.releases.code() != code {
                self.state
                    .say("watchdog: its code changed: it starts again on the new files");
                return self.releases.again();
            }
            self.guarded("process count", || {
                pressure::tick(self.state, self.pressure);
            });
            if pressure::held(self.state) {
                self.state.write(UP, &self.state.read(UP));
            } else {
                self.work_looks();
            }
            self.guarded("orphan net", || self.health.orphan_net());
            self.guarded("target net", || self.health.target_net());
            self.guarded("sonar net", || self.health.sonar_net());
            self.guarded("github alerts", || self.releases.alerts_poll());
            self.guarded("spend now", || {
                let now = self.clock.seconds() * 1000;
                crate::spend::tick(Path::new(&self.state.tools()), now);
            });
        }
    }

    fn work_looks(&self) {
        self.look_once();
        self.guarded("cut or flow look", || {
            Daily::cut_left(self.clock, self.state, self.sessions, self.releases);
            FlowLook::run(self.clock, self.state, self.health);
        });
        self.guarded("health look", || {
            HealthLook::run(self.clock, self.state, self.health);
        });
        self.guarded("daily look", || {
            Daily::finder_due(self.clock, self.state, self.sessions, self.releases);
            Daily::optimizer_due(self.clock, self.state, self.sessions, self.releases);
            Daily::docs_due(self.clock, self.state, self.sessions, self.releases);
        });
        self.guarded("groom look", || {
            Daily::groom_look(self.state, self.sessions, self.releases);
        });
        self.guarded("dig look", || {
            Daily::dig_look(self.state, self.sessions, self.releases);
        });
        self.guarded("dev chat handover", || {
            let claude = RealClaudeSource::at(Path::new(&self.state.tools()));
            Handover::look(self.clock, self.state, self.sessions, &claude);
        });
        self.guarded("auto-scale workers", || {
            let scale = RealAutoScale::at(Path::new(&self.state.tools()), self.sessions);
            AutoScale::tick(&scale, &self.high_load_ticks);
        });
    }

    pub fn look_once(&self) -> bool {
        let until = self.state.read(REFUSED).trim().parse().unwrap_or(0);
        if self.clock.seconds() < until {
            return false;
        }
        let Some(holds) = read_holds(self.state) else {
            return false;
        };
        let now = Seen::now(
            self.clock,
            self.state,
            self.sessions,
            self.releases,
            self.health,
        );
        if self.sessions.spawn_refused() {
            self.back_off();
            return false;
        }
        let mut up: Vec<String> = self
            .state
            .read(UP)
            .lines()
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect();
        for l in self.watched(&now.panes) {
            if self.state.stopped() {
                return false;
            }
            if self.state.there(&format!(".restart-{}", l.tmux)) {
                Doctor::back_again(self.state, &l);
                continue;
            }
            if l.paused_by_you(&holds) {
                continue;
            }
            let k = Look::at(self.state, self.releases, self.health, &l, &now);
            let running = self.sessions.has(l.tmux);
            if !running && l.runner && self.sessions.running(HAND) {
                continue;
            }
            let was_up = up.iter().any(|name| name == l.tmux);
            up.retain(|name| name != l.tmux || running);
            if running && !was_up {
                up.push(l.tmux.to_string());
                Doctor::back_again(self.state, &l);
            }
            self.state.write(UP, &Self::lines_text(&up));
            let acted = (l.runner
                && l.key != "tools"
                && Trouble::release(self.clock, self.state, self.sessions, self.releases, &l, &k))
                || (!running
                    && Trouble::down(
                        self.clock,
                        self.state,
                        self.sessions,
                        &l,
                        &k,
                        was_up,
                        &holds,
                    ))
                || (running
                    && Trouble::stuck(
                        self.clock,
                        self.state,
                        self.sessions,
                        self.releases,
                        self.health,
                        &l,
                        &k,
                    ));
            if acted {
                if self.sessions.spawn_refused() {
                    Doctor::give_back(self.state, &l);
                    self.back_off();
                }
                return true;
            }
        }
        false
    }

    fn back_off(&self) {
        let until = self.clock.seconds() + BACK_OFF;
        self.state.write(REFUSED, &until.to_string());
        self.state
            .say("watchdog: the Mac refused a new process (os error 35): no restarts for 10 min");
    }

    pub fn first_marks(&self) {
        let log = Lane::lines_by_key(&self.state.lines());
        let panes = self.sessions.panes();
        for l in self.watched(&panes) {
            let mine = Lane::lines_of(&log, l.key);
            let saved = self.state.lane_mark(l.key, "seen");
            let body = saved.strip_suffix('\n').unwrap_or(&saved);
            if saved.is_empty() || (!body.is_empty() && body.bytes().all(|b| b.is_ascii_digit())) {
                let upto = if saved.is_empty() {
                    mine.len()
                } else {
                    l.seen(self.state, mine)
                };
                l.mark(self.state, mine, upto);
            }
            if saved.is_empty() && l.stop_seen(self.state).is_none() {
                if let Some(s) = Standing::parse(&self.state.read(&Standing::worker_file(l.key)))
                    .filter(|s| s.stop.is_some())
                {
                    l.mark_stop(self.state, Some(s.at));
                }
            }
        }
    }

    fn watched(&self, panes: &[(String, String)]) -> Vec<Lane> {
        let mut all = Lane::all();
        let sessions = self.state.read("sessions.json");
        all.extend(Lane::workers(&sessions, panes));
        all
    }

    fn lines_text(items: &[String]) -> String {
        items.iter().fold(String::new(), |mut out, name| {
            out.push_str(name);
            out.push('\n');
            out
        })
    }

    fn guarded(&self, what: &str, look: impl FnOnce()) {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(look)) {
            self.state.say(&format!(
                "watchdog: {what} failed ({})",
                LoopCmd::panic_line(panic.as_ref())
            ));
        }
    }
}
