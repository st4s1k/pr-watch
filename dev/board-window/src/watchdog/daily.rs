use super::clock::Clock;
use super::releases::Releases;
use super::sessions::Sessions;
use super::state::WatchState;
use super::trouble::CUT;
use crate::cmds::devhome::DevHome;
use crate::cmds::docsweep::sweep::DOCS_SWEEP;
pub use crate::cmds::groomcheck::SWEEP;
use crate::loops::digs::DIG;
use crate::program::Program;
use crate::reader::holds::pause_id;
use crate::reader::jobclock::DAY;
use crate::ship::git::Git as Ship;
use crate::ship::release::ReleaseCut;
use crate::ship::world::KIND;
use std::path::Path;

const CUT_TRIED: &str = ".watchdog-cut";
const CUT_WAIT: &str = ".watchdog-cut-wait";
pub const GAP: i64 = 3600;
pub const SYSTEMS: &str = "pr-watch-systems";
const SYSTEMS_TRIED: &str = ".watchdog-systems";
pub const FINDER: &str = "pr-watch-finder";
pub const FINDER_TRIED: &str = ".watchdog-finder";
pub const OPTIMIZER: &str = "pr-watch-optimizer";
pub const OPTIMIZER_TRIED: &str = ".watchdog-optimizer";

pub struct Daily;

impl Daily {
    pub fn app_unreleased(w: &dyn Ship, sha: &str) -> bool {
        !w.shipped_since(sha).is_empty()
            && !ReleaseCut::next_version(&w.newest_tag(), &w.changelog_at(sha), "").is_empty()
    }

    pub fn cut_due(now: i64, tag_at: i64, feature: bool, fix_at: Option<i64>) -> bool {
        tag_at + GAP <= now && (feature || fix_at.is_some_and(|at| at + DAY <= now))
    }

    pub fn oldest_fix(log: &str) -> Option<i64> {
        for commit in log.split('\0').filter(|chunk| !chunk.is_empty()) {
            let mut lines = commit.lines();
            let Some(at) = lines
                .next()
                .and_then(|line| line.trim().parse::<i64>().ok())
            else {
                continue;
            };
            if lines
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .any(ReleaseCut::ships)
            {
                return Some(at);
            }
        }
        None
    }

    fn tried(state: &dyn WatchState, name: &str) -> i64 {
        state.read(name).trim().parse().unwrap_or(0)
    }

    fn say_wait_once(state: &dyn WatchState, line: &str) {
        if state.read(CUT_WAIT).trim() != line {
            state.write(CUT_WAIT, &format!("{line}\n"));
            state.say(line);
        }
    }

    fn clear_wait(state: &dyn WatchState) {
        if !state.read(CUT_WAIT).is_empty() {
            state.write(CUT_WAIT, "");
        }
    }

    pub fn cut_left(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        releases: &dyn Releases,
    ) {
        let now = clock.seconds();
        if sessions.has(CUT)
            || Daily::paused(state, "release")
            || Daily::tried(state, CUT_TRIED) + GAP > now
        {
            return;
        }
        if !releases.unreleased() {
            Self::clear_wait(state);
            return;
        }
        if releases.tag_at() + GAP > now {
            return;
        }
        let feature = state.read(KIND).trim() == "minor";
        if !feature {
            let fix = releases.fix_at();
            if !Daily::cut_due(now, releases.tag_at(), false, fix) {
                if fix.is_some() {
                    Self::say_wait_once(
                        state,
                        "watchdog: release waits: a fix waits until it is 24 h old",
                    );
                }
                return;
            }
        }
        if let Some(why) = releases.cut_waits() {
            Self::say_wait_once(state, &format!("watchdog: {}", why.trim()));
            return;
        }
        Self::clear_wait(state);
        state.write(CUT_TRIED, &format!("{now}\n"));
        sessions.start(
            CUT,
            &format!(
                "LANE= {} release",
                Program::utility_line(Path::new(&state.tools()))
            ),
        );
        state.say("watchdog: unreleased commits on main: release cut");
    }

    fn start_refactor(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        session: &str,
        file: &str,
        command: &str,
    ) {
        let now = clock.seconds();
        state.write(file, &format!("{now}\n"));
        sessions.start(
            session,
            &format!(
                "LANE=refactor {} {command}",
                Program::utility_line(Path::new(&state.tools()))
            ),
        );
    }

    pub fn systems_due(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        releases: &dyn Releases,
    ) {
        if sessions.has(SYSTEMS)
            || Daily::paused(state, "systems")
            || releases.tag_at() <= Daily::tried(state, SYSTEMS_TRIED)
        {
            return;
        }
        Daily::start_refactor(
            clock,
            state,
            sessions,
            SYSTEMS,
            SYSTEMS_TRIED,
            "systems-day",
        );
    }

    pub fn finder_due(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        releases: &dyn Releases,
    ) {
        if sessions.has(FINDER)
            || Daily::paused(state, "finder")
            || releases.held()
            || Daily::tried(state, FINDER_TRIED) + DAY > clock.seconds()
        {
            return;
        }
        Daily::start_refactor(
            clock,
            state,
            sessions,
            FINDER,
            FINDER_TRIED,
            "refactor-find",
        );
    }

    pub fn optimizer_due(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        releases: &dyn Releases,
    ) {
        if sessions.has(OPTIMIZER)
            || Daily::paused(state, "optimizer")
            || releases.held()
            || Daily::tried(state, OPTIMIZER_TRIED) + DAY > clock.seconds()
        {
            return;
        }
        let now = clock.seconds();
        state.write(OPTIMIZER_TRIED, &format!("{now}\n"));
        sessions.start(
            OPTIMIZER,
            &format!(
                "LANE=tools {} optimizer",
                Program::utility_line(Path::new(&state.tools()))
            ),
        );
    }

    pub fn docs_due(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        releases: &dyn Releases,
    ) {
        if sessions.has(DOCS_SWEEP) || releases.held() {
            return;
        }
        let state_dir = DevHome::of(Path::new(&state.tools())).join("state");
        let mark = |name: &str| state_dir.join(name).display().to_string();
        let (tag, now) = (releases.tag_at(), clock.seconds());
        let seconds_of = |ms: i64| ms / 1000;
        let release = releases
            .mtime(&mark(".docswept"))
            .map_or(tag > 0, |at| tag > seconds_of(at));
        let (kind, command) = if release && !Daily::paused(state, "docsweep") {
            ("release", "docsweep run")
        } else if !Daily::paused(state, "docsfull")
            && releases
                .mtime(&mark(".docswept-all"))
                .is_none_or(|at| seconds_of(at) + DAY <= now)
        {
            ("full", "docsweep run --full")
        } else {
            return;
        };
        sessions.start(
            DOCS_SWEEP,
            &format!("{} {command}", Program::run_line(Path::new(&state.tools()))),
        );
        state.say(&format!("watchdog: docs sweep: {kind} started"));
    }

    pub(super) fn paused(state: &dyn WatchState, job_key: &str) -> bool {
        state.holds().paused.contains_key(pause_id(job_key))
    }

    pub fn dig_look(state: &dyn WatchState, sessions: &dyn Sessions, releases: &dyn Releases) {
        if Daily::paused(state, "dig")
            || sessions.has(DIG)
            || releases.held()
            || !releases.dig_queued()
            || !releases.dig_room()
        {
            return;
        }
        sessions.start(
            DIG,
            &format!("{} dig", Program::run_line(Path::new(&state.tools()))),
        );
        state.say("watchdog: dig: a topic waits, started");
    }

    pub fn groom_look(state: &dyn WatchState, sessions: &dyn Sessions, releases: &dyn Releases) {
        if Daily::paused(state, "groom") {
            return;
        }
        let said = releases.groom_tick();
        let due = said.lines().find_map(|line| {
            line.strip_prefix("sweep due: ")
                .filter(|kind| matches!(*kind, "daily" | "weekly" | "refill"))
        });
        let Some(kind) = due.filter(|_| !sessions.has(SWEEP) && !releases.held()) else {
            return;
        };
        sessions.start(
            SWEEP,
            &format!(
                "{} groom sweep",
                Program::run_line(Path::new(&state.tools()))
            ),
        );
        state.say(&format!("watchdog: groom: a {kind} sweep is due, started"));
    }
}
