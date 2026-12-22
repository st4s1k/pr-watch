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
use super::pressure::{self, RealPressure};
use super::releases::Releases;
use super::seen::Seen;
use super::sessions::Sessions;
use super::state::WatchState;
use super::trouble::Trouble;
use super::world::Real;
use crate::loops::cmd::{LoopCmd, UntilStop};
use crate::standing::Standing;
use std::cell::Cell;
use std::fmt::Write as _;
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
    high_load_ticks: Cell<u32>,
}

impl<'a> Watch<'a> {
    pub fn new(
        clock: &'a dyn Clock,
        state: &'a dyn WatchState,
        sessions: &'a dyn Sessions,
        releases: &'a dyn Releases,
        health: &'a dyn Health,
    ) -> Self {
        Self {
            clock,
            state,
            sessions,
            releases,
            health,
            high_load_ticks: Cell::new(0),
        }
    }

    pub fn migrate_from_tmux(
        in_tmux: bool,
        active_tmux: bool,
        host_has_watchdog: impl FnOnce() -> bool,
        start_watchdog: impl FnOnce(),
    ) -> bool {
        if !in_tmux || active_tmux {
            return false;
        }
        if !host_has_watchdog() {
            start_watchdog();
        }
        true
    }

    pub fn main(tools: &Path) -> i32 {
        let in_tmux = std::env::var_os("TMUX").is_some();
        let active_tmux = crate::control::active_tmux();
        if Self::migrate_from_tmux(
            in_tmux,
            active_tmux,
            || crate::control::mux(tools).has(crate::control::runners::WATCHDOG),
            || {
                let command = crate::control::runners::LoopSessions::retried(
                    &crate::control::runners::LoopSessions::watchdog_command(
                        &tools.display().to_string(),
                    ),
                );
                crate::control::mux(tools).start(crate::control::runners::WATCHDOG, &command);
            },
        ) {
            return 0;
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
            |w| Watch::new(w, w, w, w, w).run(),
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
                let tools = self.state.tools();
                let world = RealPressure::at(Path::new(&tools));
                pressure::tick(self.state, &world);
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
        self.guarded("systems look", || {
            Daily::systems_due(self.clock, self.state, self.sessions, self.releases);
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
            if l.paused_by_you(self.state) {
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
            self.state.write(
                UP,
                &up.iter().fold(String::new(), |mut out, name| {
                    let _ = writeln!(out, "{name}");
                    out
                }),
            );
            let acted = (l.runner
                && l.key != "tools"
                && Trouble::release(self.clock, self.state, self.sessions, self.releases, &l, &k))
                || (!running
                    && Trouble::down(self.clock, self.state, self.sessions, &l, &k, was_up))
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

    fn guarded(&self, what: &str, look: impl FnOnce()) {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(look)) {
            self.state.say(&format!(
                "watchdog: {what} failed ({})",
                LoopCmd::panic_line(panic.as_ref())
            ));
        }
    }
}
