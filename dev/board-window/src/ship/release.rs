// A release of main's head as the next version (it was runner/ts/release.ts, `releaseAgain` of push.ts and releasetime.mjs's
// `shipped`; a failed cut's log kept was releaselog.mjs): minor for a features push, patch for a bugs push, the bigger when both are in one cut
// (state/.release-kind; the maintainer, 2026-10-26: "Lane rule + cut check"); a cut by hand has no kind: minor with an **Added**
// in CHANGELOG.md's Unreleased section, else patch. Nothing when no file the app ships changed since the newest tag, or when
// there is no Unreleased section: that work ships with the next release. A cut that fails because main moved under it is cut
// again at main's new head. A ticket session that waits for the Mac holds the cut (macwait.rs). The cut is one chain (the maintainer,
// 2026-11-13 03:18: "existing bugs finish, tests run, failed tests are fixed, tests green, release is a go"): the bugs and refactor
// items queued at the last release are done (freeze.rs), but for a doctor's cut again, whose version was decided; then the items a
// red suite queued (suite.rs); then the full suite on main's head, on every head a cut tries. Red: its failures are queued in the tests
// lane and nothing is cut; green: the docs sweep reads what changed (docs.rs; an app page that drifted queues a docs item that the
// next cut waits for, 3 hours at most), then the release goes. Pushes keep their bump (state/.release-kind) and release nothing.
use super::docs::Docs;
use super::freeze::Freeze;
use super::held::Held;
use super::macwait::{Hold, MacWait};
use super::suite::Suite;
use super::world::Real;
use super::{short, World};
use crate::progress::lines::Lines;
use std::fs;
use std::path::{Path, PathBuf};

pub const RECUTS: usize = 3; // a cut that main moved under is cut again at most 3 times

// The files a release gives users: a path of the app's or the jobs' lists that is not in NOT_SHIPPED. A folder ends in "/".
const JOB_PATHS: [&str; 2] = ["bin/", "skills-prw/"];
const APP_PATHS: [&str; 20] = [
    "dashboard/",
    "presets/",
    "app/",
    "crates/",
    "Cargo.toml",
    "Cargo.lock",
    ".config/",
    "docs/",
    ".github/",
    ".claude-plugin/",
    ".gitignore",
    "AGENTS.md",
    "CHANGELOG.md",
    "changelog/",
    "CLAUDE.md",
    "DECISIONS.md",
    "README.md",
    "BUILDING.md",
    "config.example.json",
    "support.json",
];
const NOT_SHIPPED: [&str; 9] = [
    "tests/",
    "dev/",
    "plugins/",
    ".github/",
    "AGENTS.md",
    "CLAUDE.md",
    "DECISIONS.md",
    "BUILDING.md",
    "docs/development/",
];

/// The release cut of main's head
pub struct ReleaseCut;

impl ReleaseCut {
    fn named(path: &str, paths: &[&str]) -> bool {
        paths
            .iter()
            .any(|known| path == *known || (known.ends_with('/') && path.starts_with(known)))
    }

    /// Whether a release gives users this file
    pub fn ships(path: &str) -> bool {
        (Self::named(path, &JOB_PATHS) || Self::named(path, &APP_PATHS))
            && !Self::named(path, &NOT_SHIPPED)
    }

    /// The version after `last` (vX.Y.Z; "" as v0.0.0) for this changelog and kind; "" when it has no Unreleased section on top.
    /// No kind (a cut by hand): minor when the section has an **Added**
    pub fn next_version(last: &str, changelog: &str, kind: &str) -> String {
        let mut sections = changelog.lines().skip_while(|l| !l.starts_with("## "));
        if !sections
            .next()
            .is_some_and(|top| top.starts_with("## Unreleased"))
        {
            return String::new();
        }
        let added = if kind.is_empty() {
            sections
                .take_while(|l| !l.starts_with("## "))
                .any(|l| l.contains("**Added**"))
        } else {
            kind == "minor"
        };
        let mut numbers = last
            .strip_prefix('v')
            .unwrap_or(last)
            .split('.')
            .map(|n| n.parse::<u64>().unwrap_or(0));
        let (major, minor, patch) = (
            numbers.next().unwrap_or(0),
            numbers.next().unwrap_or(0),
            numbers.next().unwrap_or(0),
        );
        if added {
            format!("v{major}.{}.0", minor + 1)
        } else {
            format!("v{major}.{minor}.{}", patch + 1)
        }
    }

    /// Why the release chain would wait (none: it can go). With `look`, no freeze list is kept and no 3-hour line is said; a parked
    /// red test still writes its topic once
    pub fn waits(w: &mut dyn World, look: bool) -> Option<String> {
        Freeze::hold(w, look)
            .or_else(|| Suite::waits(w))
            .or_else(|| Docs::waits(w, look))
    }

    /// main's head released as the next version, once the bugs queued at the last release are done; said in queue.log either way (a
    /// release that fails stops nothing)
    pub fn cut(w: &mut dyn World) {
        Self::cut_main(w, true);
    }

    /// main's head released as the version already decided (a doctor's cut again): no wait for the bugs
    pub fn decided(w: &mut dyn World) {
        Self::cut_main(w, false);
    }

    /// `waits`: the cut holds while a bug of the last release's list is left
    fn cut_main(w: &mut dyn World, waits: bool) {
        MacWait::hold_while(w, &mut Hold::default()); // a ticket session waits for the Mac: no cut starts
        w.fetch();
        let mut head = w.main_head();
        for again in 0.. {
            if w.shipped_since(&head).is_empty() {
                w.keep_kind(""); // no app change since the newest tag: no bump is owed
                return w.say("  nothing to release: no file the app ships changed");
            }
            let next = Self::next_version(&w.newest_tag(), &w.changelog_at(&head), &w.kind_left());
            if next.is_empty() {
                return w.say("  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)");
            }
            if again == 0 {
                let held = if waits {
                    Self::waits(w, false)
                } else {
                    Suite::waits(w)
                }; // a doctor's cut again: no wait for the bugs
                if let Some(why) = held {
                    return w.say(&why); // the kind stays kept
                }
            }
            if let Some(why) = Suite::run(w, &head) {
                return w.say(&why); // red or not counted: nothing is cut, the kind stays kept
            }
            if let Some(why) = Docs::step(w, &head) {
                return w.say(&why); // the docs item of this release is not done: the kind stays kept
            }
            if w.cut(&next, &head) {
                w.keep_kind("");
                Freeze::reset(w);
                return w.say(&format!("  released {next}"));
            }
            let log = w.keep_failed(&next);
            w.fetch();
            let moved = w.main_head();
            let out = w.newest_tag() == next; // its tag is out: what failed came after it, and the bump was spent
            if out {
                w.keep_kind("");
                Freeze::reset(w);
            }
            // its own fault, its own push or main keeps moving: the doctor
            if moved == head || out || again == RECUTS {
                return w.say(&format!("  release {next} failed (see {log})"));
            }
            w.say(&format!(
                "  main moved during the cut: cut again at {}",
                short(&moved)
            ));
            head = moved;
        }
    }

    /// Under the ship lock: main's head released, once more (a release that failed, its cause fixed by the watchdog's doctor)
    pub fn again(w: &mut dyn World) {
        let held = Held::take(w, "release again", "releases main again");
        Self::decided(&mut *held.0);
    }

    /// Under the ship lock: main's head cut as the next release, after the bugs of the last release
    pub fn left(w: &mut dyn World) {
        let held = Held::take(w, "release cut", "cuts main's head as the next release");
        Self::cut(&mut *held.0);
    }

    /// `log` (release-<version>.log) moved to release-<version>-failed-<HHMM>.log, -2, -3 … when that name is taken, so the next cut
    /// of the same version does not wipe the reason; the path it is at now (`log` itself when the cut wrote none)
    pub fn keep_failed(log: &Path, now: jiff::Timestamp) -> PathBuf {
        if !log.exists() {
            return log.to_path_buf();
        }
        let shown = log.display().to_string();
        let base = format!(
            "{}-failed-{}",
            shown.strip_suffix(".log").unwrap_or(&shown),
            Lines::hm(now).replace(':', "")
        );
        let mut kept = PathBuf::from(format!("{base}.log"));
        let mut n = 2;
        while kept.exists() {
            kept = PathBuf::from(format!("{base}-{n}.log"));
            n += 1;
        }
        let _ = fs::rename(log, &kept);
        kept
    }

    /// `prw-dev run release [again]`: main's head cut as the next release, under the ship lock; it waits for the bugs queued at the last
    /// release, then runs the full suite. `again`: a doctor's cut again, which does not wait for the bugs but runs the suite. Exit 0 whatever the cut did (queue.log says); 2 a wrong call
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let mut w = Real::at(tools, "");
        match args {
            [] => Self::left(&mut w),
            [again] if again == "again" => Self::again(&mut w),
            _ => {
                eprintln!("usage: prw-dev run release [again]");
                return 2;
            }
        }
        0
    }
}
