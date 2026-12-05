use super::freeze::Freeze;
use super::held::Held;
use super::macwait::{Hold, MacWait};
use super::push::Push;
use super::suite::{Outcome, Suite};
use super::world::Real;
use super::{short, World};
use crate::progress::lines::Lines;
use std::fs;
use std::path::{Path, PathBuf};

pub const RECUTS: usize = 3;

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
const NOT_SHIPPED: [&str; 10] = [
    "tests/",
    "dev/",
    "plugins/",
    ".agents/",
    ".github/",
    "AGENTS.md",
    "CLAUDE.md",
    "DECISIONS.md",
    "BUILDING.md",
    "docs/development/",
];

pub struct ReleaseCut;

impl ReleaseCut {
    fn named(path: &str, paths: &[&str]) -> bool {
        paths
            .iter()
            .any(|known| path == *known || (known.ends_with('/') && path.starts_with(known)))
    }

    pub fn ships(path: &str) -> bool {
        (Self::named(path, &JOB_PATHS) || Self::named(path, &APP_PATHS))
            && !Self::named(path, &NOT_SHIPPED)
    }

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

    pub fn waits(w: &mut dyn World, look: bool) -> Option<String> {
        Freeze::hold(w, look).or_else(|| Suite::waits(w, look))
    }

    pub fn cut(w: &mut dyn World) {
        Self::cut_main(w, true, None);
    }

    pub fn decided(w: &mut dyn World) {
        Self::cut_main(w, false, None);
    }

    fn cut_main(w: &mut dyn World, waits: bool, lock: Option<(&str, &str)>) {
        MacWait::hold_while(w, &mut Hold::default());
        w.fetch();
        let mut head = w.main_head();
        let mut checked_waits = false;
        let (passed, next) = loop {
            if w.shipped_since(&head).is_empty() {
                w.keep_kind("");
                return w.say("  nothing to release: no file the app ships changed");
            }
            let next = Self::next_version(&w.newest_tag(), &w.changelog_at(&head), &w.kind_left());
            if next.is_empty() {
                return w.say("  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)");
            }
            if !checked_waits {
                checked_waits = true;
                let held = if waits {
                    Self::waits(w, false)
                } else {
                    Suite::waits(w, false)
                };
                if let Some(why) = held {
                    return w.say(&why);
                }
            }
            match Suite::run(w, &head) {
                Outcome::Go => break (head, next),
                Outcome::Wait(why) => return w.say(&why),
                Outcome::Yielded => {
                    MacWait::hold_while(w, &mut Hold::default());
                    w.fetch();
                    head = w.main_head();
                }
            }
        };
        Self::finish_cut(w, lock, &passed, &next);
    }

    fn finish_cut(w: &mut dyn World, lock: Option<(&str, &str)>, passed: &str, next: &str) {
        let mut seen_head = passed.to_string();
        let mut cut_at = passed.to_string();
        let mut behind = false;
        let mut recuts = 0;
        loop {
            let cut_ok = if let Some((what, next_note)) = lock {
                let held = Held::take(w, what, next_note);
                held.0.cut(next, &cut_at, behind)
            } else {
                w.cut(next, &cut_at, behind)
            };
            if cut_ok {
                w.keep_kind("");
                Freeze::reset(w);
                return w.say(&format!("  released {next}"));
            }
            let log = w.keep_failed(next);
            w.fetch();
            let moved = w.main_head();
            let out = w.newest_tag() == next;
            if out {
                w.keep_kind("");
                Freeze::reset(w);
            }
            if moved == seen_head || out || recuts == RECUTS {
                return w.say(&format!("  release {next} failed (see {log})"));
            }
            recuts += 1;
            let ships = w
                .changed_in(&format!("{passed}..{moved}"))
                .iter()
                .any(|path| Self::ships(path));
            if ships {
                w.say(&format!(
                    "  main moved during the cut: cut {next} at {}",
                    short(passed)
                ));
                cut_at = passed.to_string();
                behind = true;
            } else {
                w.say(&format!(
                    "  main moved during the cut: cut again at {}",
                    short(&moved)
                ));
                cut_at.clone_from(&moved);
                behind = false;
            }
            seen_head = moved;
        }
    }

    pub fn again(w: &mut dyn World) {
        Self::cut_main(w, false, Some(("release again", "releases main again")));
    }

    pub fn after_hand_done(w: &mut dyn World, lane: &str) {
        let bump = match lane {
            "app" => "minor",
            "bugs" => "patch",
            "refactor" => "",
            _ => return,
        };
        let kind = Push::bigger(&w.kind_left(), bump);
        w.keep_kind(&kind);
        Self::left(w);
    }

    pub fn left(w: &mut dyn World) {
        Self::cut_main(
            w,
            true,
            Some(("release cut", "cuts main's head as the next release")),
        );
    }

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

#[cfg(test)]
#[path = "tests/release.rs"]
mod tests;
