// What the watchdog starts by the clock, each in a tmux session of its own, so it never waits for one: the cut of what pushes
// left unreleased, the three systems' daily run (cmds/systemsday.rs), the Refactor lane's finder pass (cmds/refactorfind.rs),
// the queue groom's model sweep when its code check says one is due (the maintainer, 2026-11-06 10:27: "I need a scheduled or
// conditional grooming sweep of all queue items"), and the daily docs sweep (the maintainer, 2026-10-13: "dont forget a docs
// sweep periodically"). Twins of these parts of runner/ts/watchdog.ts and of groomtick.ts, docsweep.ts and release.ts, which are
// gone; tests/watchdaily.rs. The release cut, the docs sweep and the systems run each start at their When time
// (state/sessions.json, reader/jobclock.rs: a time of the cron line passed since the job last started, so a time missed while
// the Mac sleeps runs at the next look); the job's own rule then says whether there is work, and its own Pause holds it.
// The groom's sweep has no When time: its own rule (cmds/groomcheck/sweep.rs) starts it, on news once in 24 h and weekly.
use super::trouble::CUT;
use super::WatchWorld;
pub use crate::cmds::docsweep::sweep::DOCS_SWEEP;
pub use crate::cmds::groomcheck::SWEEP;
use crate::program::Program;
use crate::devchat::NAME as DEV;
use crate::reader::holds::pause_id;
use crate::reader::jobclock::{JobClock, DAY};
use crate::ship::release::ReleaseCut;
use crate::ship::World as Ship;
use jiff::{tz::TimeZone, Timestamp};
use regex::Regex;
use std::path::Path;

const CUT_TRIED: &str = ".watchdog-cut"; // when it last started a cut: not again within the hour
pub const GAP: i64 = 3600; // seconds: the watchdog cuts what is left once the newest tag is this old
pub const SYSTEMS: &str = "pr-watch-systems"; // the tmux session of the three systems' run
const SYSTEMS_TRIED: &str = ".watchdog-systems"; // when it last started that run
pub const FINDER: &str = "pr-watch-finder"; // the tmux session of the Refactor lane's finder pass
pub const FINDER_TRIED: &str = ".watchdog-finder"; // when it last started that pass: once a day

/// The jobs the watchdog starts by the clock
pub struct Daily;

impl Daily {
    /// Whether main at `sha` has a release to cut: a file the app ships changed since the newest tag and CHANGELOG.md has an
    /// Unreleased section on top
    pub fn app_unreleased(w: &mut dyn Ship, sha: &str) -> bool {
        !w.shipped_since(sha).is_empty() && !ReleaseCut::next_version(&w.newest_tag(), &w.changelog_at(sha), "").is_empty()
    }

    /// Whether the watchdog cuts now: main has an app change after the newest tag, and that tag is 1 h old (so nothing finished
    /// waits overnight)
    pub fn cut_due(now: i64, tag_at: i64, unreleased: bool) -> bool {
        unreleased && tag_at + GAP <= now
    }

    /// When state/<name> says that job was last started, 0 when never
    fn tried(w: &mut dyn WatchWorld, name: &str) -> i64 {
        w.read(name).trim().parse().unwrap_or(0)
    }

    /// Whether the When line of that job (state/sessions.json) says it is due: a time of it passed since `last` (seconds since
    /// 1970; none or 0: never started, so due). An Off line is never due
    fn at_time(w: &mut dyn WatchWorld, key: &str, last: Option<i64>) -> bool {
        let line = JobClock::line_in(&w.read("sessions.json"), key);
        let now = Timestamp::from_second(w.seconds()).unwrap_or_default().to_zoned(TimeZone::system());
        JobClock::due(&line, last.and_then(JobClock::stamp), &now)
    }

    /// The cut of what pushes left unreleased, when it is due: `prw-dev run release` in its own session. Its When line says
    /// when it looks (every hour till set), then `cut_due` says whether there is a release to cut
    pub fn cut_left(w: &mut dyn WatchWorld) {
        let now = w.seconds();
        let last = Some(Daily::tried(w, CUT_TRIED));
        if w.has(CUT) || Daily::paused(w, "release") || !Daily::at_time(w, "release", last) || !Daily::cut_due(now, w.tag_at(), w.unreleased()) {
            return; // a cut that released nothing is tried again at the line's next time
        }
        w.write(CUT_TRIED, &format!("{now}\n"));
        w.start(CUT, &format!("LANE= {} release", Program::run_line(Path::new(&w.tools()))));
        w.say("watchdog: unreleased commits on main: release cut");
    }

    /// Starts `command` with the Refactor lane's tag in its tmux `session`, and keeps the time in state/`file`
    fn start_refactor(w: &mut dyn WatchWorld, session: &str, file: &str, command: &str) {
        let now = w.seconds();
        w.write(file, &format!("{now}\n"));
        w.start(session, &format!("LANE=refactor {} {command}", Program::run_line(Path::new(&w.tools()))));
    }

    /// The three systems' run, with the Refactor lane's tag in queue.log, at its When time (18:40 till set) unless you paused it.
    /// The copy's run takes up to an hour when a machine is off
    pub fn systems_due(w: &mut dyn WatchWorld) {
        let last = Some(Daily::tried(w, SYSTEMS_TRIED));
        if w.has(SYSTEMS) || Daily::paused(w, "systems") || !Daily::at_time(w, "systems", last) {
            return;
        }
        Daily::start_refactor(w, SYSTEMS, SYSTEMS_TRIED, "systems-day");
    }

    /// The Refactor lane's finder pass, once a day: it does nothing while the Refactor queue has 3 items. Not while the sessions are
    /// held or you paused it
    pub fn finder_due(w: &mut dyn WatchWorld) {
        if w.has(FINDER) || Daily::paused(w, "finder") || w.held() || Daily::tried(w, FINDER_TRIED) + DAY > w.seconds() {
            return; // once a day
        }
        Daily::start_refactor(w, FINDER, FINDER_TRIED, "refactor-find");
    }

    /// Whether you paused that job (by its job key: groom, docsweep, doctor) with its own Pause
    pub(super) fn paused(w: &mut dyn WatchWorld, job_key: &str) -> bool {
        w.holds().paused.contains_key(pause_id(job_key))
    }

    /// The look at the queue groom: the code check's tick (it looks at most hourly and when the queue changed, moves freed items
    /// back and starts a down runner whose lane holds an item). Any move or start is told to the dev chat once. When it says a
    /// model sweep is due, `prw-dev run groom sweep` starts, unless one runs or the sessions are held. Groom paused by you: no
    /// tick and no sweep
    pub fn groom_look(w: &mut dyn WatchWorld) {
        if Daily::paused(w, "groom") {
            return;
        }
        let said = w.groom_tick();
        let moved = Regex::new(r"^groom (moved|started|could not): ").expect("a fixed pattern");
        let moves: Vec<&str> = said.lines().filter(|line| moved.is_match(line)).collect();
        if let Some(why) = Some(moves.join("\n")).filter(|told| !told.is_empty()).and_then(|told| w.tell(&told)) {
            w.say(&format!("watchdog: groom: {DEV} not reached ({why})"));
        }
        let due = said.lines().find_map(|line| line.strip_prefix("sweep due: ").filter(|kind| matches!(*kind, "daily" | "weekly" | "refill")));
        let Some(kind) = due.filter(|_| !w.has(SWEEP) && !w.held()) else { return };
        w.start(SWEEP, &format!("{} groom sweep", Program::run_line(Path::new(&w.tools()))));
        w.say(&format!("watchdog: groom: a {kind} sweep is due, started"));
    }

    /// The look at the docs sweep: started at its When time (13:30 till set: a time of its line passed since the last sweep began)
    /// and nothing holds it (the sessions held, or its own Pause)
    pub fn docs_look(w: &mut dyn WatchWorld) -> bool {
        let began = w.swept_ago().map(|ago| w.seconds() - ago as i64);
        if w.has(DOCS_SWEEP) || w.held() || Daily::paused(w, "docsweep") || !Daily::at_time(w, "docsweep", began) {
            return false;
        }
        w.start(DOCS_SWEEP, &format!("{} docsweep run", Program::run_line(Path::new(&w.tools()))));
        w.say(&format!("watchdog: started {DOCS_SWEEP}"));
        true
    }
}
