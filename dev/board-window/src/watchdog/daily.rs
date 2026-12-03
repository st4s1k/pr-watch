use super::trouble::CUT;
use super::WatchWorld;
use crate::cmds::devhome::DevHome;
use crate::cmds::docsweep::sweep::DOCS_SWEEP;
pub use crate::cmds::groomcheck::SWEEP;
use crate::loops::digs::DIG;
use crate::program::Program;
use crate::reader::holds::pause_id;
use crate::reader::jobclock::DAY;
use crate::ship::release::ReleaseCut;
use crate::ship::world::KIND;
use crate::ship::World as Ship;
use std::path::Path;

const CUT_TRIED: &str = ".watchdog-cut";
const CUT_WAIT: &str = ".watchdog-cut-wait";
pub const GAP: i64 = 3600;
pub const SYSTEMS: &str = "pr-watch-systems";
const SYSTEMS_TRIED: &str = ".watchdog-systems";
pub const FINDER: &str = "pr-watch-finder";
pub const FINDER_TRIED: &str = ".watchdog-finder";

pub struct Daily;

impl Daily {
    pub fn app_unreleased(w: &mut dyn Ship, sha: &str) -> bool {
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

    fn tried(w: &mut dyn WatchWorld, name: &str) -> i64 {
        w.read(name).trim().parse().unwrap_or(0)
    }

    fn say_wait_once(w: &mut dyn WatchWorld, line: &str) {
        if w.read(CUT_WAIT).trim() != line {
            w.write(CUT_WAIT, &format!("{line}\n"));
            w.say(line);
        }
    }

    fn clear_wait(w: &mut dyn WatchWorld) {
        if !w.read(CUT_WAIT).is_empty() {
            w.write(CUT_WAIT, "");
        }
    }

    pub fn cut_left(w: &mut dyn WatchWorld) {
        let now = w.seconds();
        if w.has(CUT) || Daily::paused(w, "release") || Daily::tried(w, CUT_TRIED) + GAP > now {
            return;
        }
        if !w.unreleased() {
            Self::clear_wait(w);
            return;
        }
        if w.tag_at() + GAP > now {
            return;
        }
        let feature = w.read(KIND).trim() == "minor";
        if !feature {
            let fix = w.fix_at();
            if !Daily::cut_due(now, w.tag_at(), false, fix) {
                if fix.is_some() {
                    Self::say_wait_once(
                        w,
                        "watchdog: release waits: a fix waits until it is 24 h old",
                    );
                }
                return;
            }
        }
        if let Some(why) = w.cut_waits() {
            Self::say_wait_once(w, &format!("watchdog: {}", why.trim()));
            return;
        }
        Self::clear_wait(w);
        w.write(CUT_TRIED, &format!("{now}\n"));
        w.start(
            CUT,
            &format!("LANE= {} release", Program::run_line(Path::new(&w.tools()))),
        );
        w.say("watchdog: unreleased commits on main: release cut");
    }

    fn start_refactor(w: &mut dyn WatchWorld, session: &str, file: &str, command: &str) {
        let now = w.seconds();
        w.write(file, &format!("{now}\n"));
        w.start(
            session,
            &format!(
                "LANE=refactor {} {command}",
                Program::run_line(Path::new(&w.tools()))
            ),
        );
    }

    pub fn systems_due(w: &mut dyn WatchWorld) {
        if w.has(SYSTEMS)
            || Daily::paused(w, "systems")
            || w.tag_at() <= Daily::tried(w, SYSTEMS_TRIED)
        {
            return;
        }
        Daily::start_refactor(w, SYSTEMS, SYSTEMS_TRIED, "systems-day");
    }

    pub fn finder_due(w: &mut dyn WatchWorld) {
        if w.has(FINDER)
            || Daily::paused(w, "finder")
            || w.held()
            || Daily::tried(w, FINDER_TRIED) + DAY > w.seconds()
        {
            return;
        }
        Daily::start_refactor(w, FINDER, FINDER_TRIED, "refactor-find");
    }

    pub fn docs_due(w: &mut dyn WatchWorld) {
        if w.has(DOCS_SWEEP) || w.held() {
            return;
        }
        let state = DevHome::of(Path::new(&w.tools())).join("state");
        let mark = |name: &str| state.join(name).display().to_string();
        let (tag, now) = (w.tag_at(), w.seconds());
        let seconds_of = |ms: i64| ms / 1000;
        let release = w
            .mtime(&mark(".docswept"))
            .map_or(tag > 0, |at| tag > seconds_of(at));
        let (kind, command) = if release && !Daily::paused(w, "docsweep") {
            ("release", "docsweep run")
        } else if !Daily::paused(w, "docsfull")
            && w.mtime(&mark(".docswept-all"))
                .is_none_or(|at| seconds_of(at) + DAY <= now)
        {
            ("full", "docsweep run --full")
        } else {
            return;
        };
        w.start(
            DOCS_SWEEP,
            &format!("{} {command}", Program::run_line(Path::new(&w.tools()))),
        );
        w.say(&format!("watchdog: docs sweep: {kind} started"));
    }

    pub(super) fn paused(w: &mut dyn WatchWorld, job_key: &str) -> bool {
        w.holds().paused.contains_key(pause_id(job_key))
    }

    pub fn dig_look(w: &mut dyn WatchWorld) {
        if Daily::paused(w, "dig") || w.has(DIG) || w.held() || !w.dig_queued() || !w.dig_room() {
            return;
        }
        w.start(
            DIG,
            &format!("{} dig", Program::run_line(Path::new(&w.tools()))),
        );
        w.say("watchdog: dig: a topic waits, started");
    }

    pub fn groom_look(w: &mut dyn WatchWorld) {
        if Daily::paused(w, "groom") {
            return;
        }
        let said = w.groom_tick();
        let due = said.lines().find_map(|line| {
            line.strip_prefix("sweep due: ")
                .filter(|kind| matches!(*kind, "daily" | "weekly" | "refill"))
        });
        let Some(kind) = due.filter(|_| !w.has(SWEEP) && !w.held()) else {
            return;
        };
        w.start(
            SWEEP,
            &format!("{} groom sweep", Program::run_line(Path::new(&w.tools()))),
        );
        w.say(&format!("watchdog: groom: a {kind} sweep is due, started"));
    }
}
