use super::cargo::{CargoEnd, Checks, SlotWait};
use super::clock::Clock;
use super::devchecks::DevParts;
use super::flight::Flight;
use super::freeze::Freeze;
use super::git::{CutEnd, Git, ReleaseState};
use super::held::{Cut, CutLock, Held, LandingTurn, RunsSince};
use super::macwait::{Hold, MacWait};
use super::push::Push;
use super::queue::ShipQueue;
use super::short;
use super::steps::Steps;
use super::suite::{Outcome, Suite};
use super::world::Real;
use crate::diskfull::DiskFull;
use crate::progress::lines::Lines;
use crate::testsjob::item::Item;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use std::fs;
use std::path::{Path, PathBuf};

pub trait ScanStop {
    fn scan_pause(&self, why: &str) -> Result<(), Error>;
    fn lift_scan_pause(&self);
}

pub trait SymbolsKeep {
    fn keep_symbols(&self, version: &str);
}

pub trait ShipRelease: LandingTurn + CutLock + ScanStop + SymbolsKeep + DevParts {
    fn hold(&self, what: &str, next: &str);
    fn let_go(&self);
    fn say(&self, line: &str);
    fn disk_free(&self) -> f64 {
        DiskFull::main_free_gb()
    }
    fn shipped(&self, sha: &str);
    fn kind_left(&self) -> String;
    fn keep_kind(&self, kind: &str);
    fn keep_failed(&self, version: &str) -> String;
    fn mac_waits(&self) -> Result<Vec<MacWait>, Error>;
    fn wait_for_source(&self) -> bool;
    fn cargo_steps(
        &self,
        sha: &str,
        checks: &Checks,
        steps: Steps,
        wait: SlotWait,
    ) -> Option<(CargoEnd, String)>;
    fn flight(&self, folder: &str) -> Option<Flight>;
    fn set_flight(&self, folder: &str, record: Option<&Flight>);
    fn suite(&self, sha: &str) -> Suite;
    fn test_passes(&self, _sha: &str, _tests: &[String]) -> bool {
        false
    }
}

pub const RECUTS: usize = 3;

const JOB_PATHS: [&str; 2] = ["bin/", "skills-prw/"];
const APP_PATHS: [&str; 19] = [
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

    pub fn waits(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        look: bool,
    ) -> Option<String> {
        Freeze::hold(clock, queue, release, look)
            .or_else(|| Suite::waits(clock, git, queue, release, look))
    }

    fn cut_main(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        waits: bool,
    ) {
        let _cut = match Cut::take(release) {
            Ok(cut) => cut,
            Err(RunsSince(since)) => {
                return release.say(&format!("  a release already runs since {since}"));
            }
        };
        crate::standing::update_current(|s, now| {
            s.set_stage(crate::standing::Stage::Release, "", now);
        });
        MacWait::hold_while(clock, release, &mut Hold::default());
        git.fetch();
        let latest = git.newest_tag();
        if !latest.is_empty() {
            match git.release_state(&latest) {
                ReleaseState::Published => {}
                ReleaseState::Unpublished => {
                    return Self::resume_draft(clock, git, queue, release, &latest);
                }
                ReleaseState::Unknown(why) => {
                    return release
                        .say(&format!("  cannot check release {latest} on GitHub: {why}"));
                }
            }
        }
        let mut head = git.main_head();
        let mut checked_waits = false;
        let (passed, next, kind) = loop {
            let kind = release.kind_left();
            if git.shipped_since(&head).is_empty() {
                Self::spend(release, &kind);
                return release.say("  nothing to release: no file the app ships changed");
            }
            let next = Self::next_version(&git.newest_tag(), &git.changelog_at(&head), &kind);
            if next.is_empty() {
                return release.say("  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)");
            }
            if !checked_waits {
                checked_waits = true;
                release.lift_scan_pause();
                let held = if waits {
                    Self::waits(clock, git, queue, release, false)
                } else {
                    Suite::waits(clock, git, queue, release, false)
                };
                if let Some(why) = held {
                    return release.say(&why);
                }
            }
            match Suite::run(queue, release, &head) {
                Outcome::Go => break (head, next, kind),
                Outcome::Wait(why) => return release.say(&why),
                Outcome::Yielded => {
                    MacWait::hold_while(clock, release, &mut Hold::default());
                    git.fetch();
                    head = git.main_head();
                }
            }
        };
        Self::finish_cut(clock, git, queue, release, &passed, &next, &kind);
    }

    fn spend(release: &dyn ShipRelease, kind: &str) {
        let _held = Held::take_past_stop(
            release,
            "spend of the release size",
            "spends the release size",
        );
        if release.kind_left() == kind {
            release.keep_kind("");
        }
    }

    fn scan_stop_topic(
        clock: &dyn Clock,
        queue: &dyn ShipQueue,
        version: &str,
        said: &str,
        log: &str,
        pause_err: Option<&Error>,
    ) {
        let name = Item::name_of("release-scan-stop", version);
        let when = Timestamp::from_second(clock.seconds())
            .unwrap_or_default()
            .to_zoned(TimeZone::system())
            .strftime("%Y-%m-%d %H:%M")
            .to_string();
        let pause_line = match pause_err {
            None => "The release pause lifts when the next release cut starts.".to_string(),
            Some(why) => format!("releases are NOT paused: {why}"),
        };
        let body = format!(
            "# Release {version} stopped by the file scan\n\n\
             State: asking, high ({version} release scan stop). Opened: {when}.\n\n\
             Release {version} stopped during the file scan.\n\
             Scan: {said}\n\
             Log: {log}\n\n\
             Two ways on:\n\
             - False find: prove it in the built file, ask the maintainer for a typed yes before any change to the scan, then run `prw-dev run release again`.\n\
             - Real find: remove it from the source, then cut again.\n\n\
             {pause_line}\n"
        );
        if !queue.write_topic(&name, &body) {
            queue.append_topic(
                &name,
                &format!("\nStopped again ({when}): {said}, log {log}\n"),
            );
        }
    }

    fn scan_stopped(
        clock: &dyn Clock,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        version: &str,
        said: &str,
    ) {
        let log = release.keep_failed(version);
        let pause = release.scan_pause(said);
        Self::scan_stop_topic(clock, queue, version, said, &log, pause.as_ref().err());
        let suffix = match &pause {
            Ok(()) => String::new(),
            Err(why) => format!("; releases are NOT paused: {why}"),
        };
        release.say(&format!(
            "  release {version} stopped by the scan of its files: {said} (see {log}){suffix}"
        ));
    }

    fn resume_draft(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        version: &str,
    ) {
        release.lift_scan_pause();
        release.say(&format!("  resuming draft release {version}"));
        match git.resume_draft(version) {
            CutEnd::Released => {
                Freeze::reset(queue);
                release.say(&format!("  released {version}"));
                release.keep_symbols(version);
            }
            CutEnd::ScanStopped(said) => {
                Self::scan_stopped(clock, queue, release, version, &said);
            }
            CutEnd::Failed => {
                let log = release.keep_failed(version);
                release.say(&format!("  release {version} failed (see {log})"));
            }
        }
    }

    fn finish_cut(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        passed: &str,
        next: &str,
        kind: &str,
    ) {
        crate::standing::update_current(|s, now| {
            s.set_stage(crate::standing::Stage::Release, "", now);
        });
        let mut seen_head = passed.to_string();
        let mut cut_at = passed.to_string();
        let mut behind = false;
        let mut recuts = 0;
        loop {
            match git.cut(next, &cut_at, behind) {
                CutEnd::Released => {
                    Self::spend(release, kind);
                    Freeze::reset(queue);
                    release.say(&format!("  released {next}"));
                    release.keep_symbols(next);
                    return;
                }
                CutEnd::ScanStopped(said) => {
                    Self::scan_stopped(clock, queue, release, next, &said);
                    return;
                }
                CutEnd::Failed => {}
            }
            let log = release.keep_failed(next);
            git.fetch();
            let moved = git.main_head();
            let out = git.tag_out(next);
            if out {
                Self::spend(release, kind);
                if git.release_state(next) == ReleaseState::Published {
                    Freeze::reset(queue);
                }
            }
            if moved == seen_head || out || recuts == RECUTS {
                return release.say(&format!("  release {next} failed (see {log})"));
            }
            recuts += 1;
            let ships = git
                .changed_in(&format!("{passed}..{moved}"))
                .is_none_or(|paths| paths.iter().any(|path| Self::ships(path)));
            if ships {
                release.say(&format!(
                    "  main moved during the cut: cut {next} at {}",
                    short(passed)
                ));
                cut_at = passed.to_string();
                behind = true;
            } else {
                release.say(&format!(
                    "  main moved during the cut: cut again at {}",
                    short(&moved)
                ));
                cut_at.clone_from(&moved);
                behind = false;
            }
            seen_head = moved;
        }
    }

    pub fn again(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
    ) {
        Self::cut_main(clock, git, queue, release, false);
    }

    pub fn after_hand_done(release: &dyn ShipRelease, lane: &str) {
        let bump = match lane {
            "app" => "minor",
            "bugs" => "patch",
            "refactor" => "",
            _ => return,
        };
        let _held = Held::take_past_stop(
            release,
            &format!("hand done in {lane}"),
            "raises the release size",
        );
        let kind = Push::bigger(&release.kind_left(), bump);
        release.keep_kind(&kind);
    }

    pub fn left(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
    ) {
        Self::cut_main(clock, git, queue, release, true);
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
        let w = Real::at(tools, "");
        match args {
            [] => Self::left(&w, &w, &w, &w),
            [again] if again == "again" => Self::again(&w, &w, &w, &w),
            [again, flag, sha] if again == "again" && flag == "--push" => {
                if !crate::ship::valid_sha(sha) {
                    eprintln!("invalid sha: {sha}");
                    return 2;
                }
                let code = Push::main(tools, std::slice::from_ref(sha));
                if code != 0 {
                    return code;
                }
                Self::again(&w, &w, &w, &w);
            }
            _ => {
                eprintln!("usage: prw-dev run release [again [--push <sha>]]");
                return 2;
            }
        }
        0
    }
}
