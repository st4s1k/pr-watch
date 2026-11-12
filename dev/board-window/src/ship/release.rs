// A release of main's head as the next version (it was runner/ts/release.ts, `releaseAgain` of push.ts and releasetime.mjs's
// `shipped`; a failed cut's log kept was releaselog.mjs): minor for a features push, patch for a bugs push, the bigger when both are in one cut
// (state/.release-kind; the maintainer, 2026-10-26: "Lane rule + cut check"); a cut by hand has no kind: minor with an **Added**
// in CHANGELOG.md's Unreleased section, else patch. Nothing when no file the app ships changed since the newest tag, or when
// there is no Unreleased section: that work ships with the next release. A cut that fails because main moved under it is cut
// again at main's new head. A ticket session that waits for the Mac holds the cut (macwait.rs). No suite runs first: the tests
// job tests each release (the maintainer, 2026-10-23: "tests go along but don't decide the release").
use super::macwait::{hold_while, Hold};
use super::world::Real;
use super::{short, Held, World};
use crate::progress::lines::hm;
use std::fs;
use std::path::{Path, PathBuf};

pub const RECUTS: usize = 3; // a cut that main moved under is cut again at most 3 times

// The files a release gives users: a path of the app's or the jobs' lists that is not in NOT_SHIPPED. A folder ends in "/".
const JOB_PATHS: [&str; 2] = ["bin/", "skills-prw/"];
const APP_PATHS: [&str; 20] = [
    "dashboard/", "presets/", "app/", "crates/", "Cargo.toml", "Cargo.lock", ".config/", "docs/", ".github/", ".claude-plugin/", ".gitignore",
    "ARCHITECTURE.md", "AGENTS.md", "CHANGELOG.md", "CLAUDE.md", "DECISIONS.md", "README.md", "WORK.md", "config.example.json", "support.json",
];
const NOT_SHIPPED: [&str; 9] = ["tests/", "dev/", "plugins/", ".github/", "AGENTS.md", "ARCHITECTURE.md", "CLAUDE.md", "DECISIONS.md", "WORK.md"];

fn named(path: &str, paths: &[&str]) -> bool {
    paths.iter().any(|known| path == *known || (known.ends_with('/') && path.starts_with(known)))
}

/// Whether a release gives users this file
pub fn ships(path: &str) -> bool {
    (named(path, &JOB_PATHS) || named(path, &APP_PATHS)) && !named(path, &NOT_SHIPPED)
}

/// The version after `last` (vX.Y.Z; "" as v0.0.0) for this changelog and kind; "" when it has no Unreleased section on top.
/// No kind (a cut by hand): minor when the section has an **Added**
pub fn next_version(last: &str, changelog: &str, kind: &str) -> String {
    let mut sections = changelog.lines().skip_while(|l| !l.starts_with("## "));
    if !sections.next().is_some_and(|top| top.starts_with("## Unreleased")) {
        return String::new();
    }
    let added = if kind.is_empty() { sections.take_while(|l| !l.starts_with("## ")).any(|l| l.contains("**Added**")) } else { kind == "minor" };
    let mut numbers = last.strip_prefix('v').unwrap_or(last).split('.').map(|n| n.parse::<u64>().unwrap_or(0));
    let (major, minor, patch) = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
    if added { format!("v{major}.{}.0", minor + 1) } else { format!("v{major}.{minor}.{}", patch + 1) }
}

/// main's head released as the next version; said in queue.log either way (a release that fails stops nothing)
pub fn release_cut(w: &mut dyn World) {
    hold_while(w, &mut Hold::default()); // a ticket session waits for the Mac: no cut starts
    w.fetch();
    let mut head = w.main_head();
    for again in 0.. {
        if w.shipped_since(&head).is_empty() {
            w.keep_kind(""); // no app change since the newest tag: no bump is owed
            return w.say("  nothing to release: no file the app ships changed");
        }
        let next = next_version(&w.newest_tag(), &w.changelog_at(&head), &w.kind_left());
        if next.is_empty() {
            return w.say("  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)");
        }
        if w.cut(&next, &head) {
            w.keep_kind("");
            return w.say(&format!("  released {next}"));
        }
        let log = w.keep_failed(&next);
        w.fetch();
        let moved = w.main_head();
        let out = w.newest_tag() == next; // its tag is out: what failed came after it, and the bump was spent
        if out {
            w.keep_kind("");
        }
        // its own fault, its own push or main keeps moving: the doctor
        if moved == head || out || again == RECUTS {
            return w.say(&format!("  release {next} failed (see {log})"));
        }
        w.say(&format!("  main moved during the cut: cut again at {}", short(&moved)));
        head = moved;
    }
}

/// Under the ship lock: main's head released, once more (a release that failed, its cause fixed by the watchdog's doctor)
pub fn release_again(w: &mut dyn World) {
    let held = Held::take(w, "release again", "releases main again");
    release_cut(&mut *held.0);
}

/// `log` (release-<version>.log) moved to release-<version>-failed-<HHMM>.log, -2, -3 … when that name is taken, so the next cut
/// of the same version does not wipe the reason; the path it is at now (`log` itself when the cut wrote none)
pub fn keep_failed(log: &Path, now: jiff::Timestamp) -> PathBuf {
    if !log.exists() {
        return log.to_path_buf();
    }
    let shown = log.display().to_string();
    let base = format!("{}-failed-{}", shown.strip_suffix(".log").unwrap_or(&shown), hm(now).replace(':', ""));
    let mut kept = PathBuf::from(format!("{base}.log"));
    let mut n = 2;
    while kept.exists() {
        kept = PathBuf::from(format!("{base}-{n}.log"));
        n += 1;
    }
    let _ = fs::rename(log, &kept);
    kept
}

/// `prw-dev run release`: main's head cut as the next release, under the ship lock. Exit 0 whatever the cut did (queue.log says);
/// 2 a wrong call
pub fn main(tools: &Path, args: &[String]) -> i32 {
    if !args.is_empty() {
        eprintln!("usage: run-queue.sh release");
        return 2;
    }
    release_again(&mut Real::at(tools, ""));
    0
}
