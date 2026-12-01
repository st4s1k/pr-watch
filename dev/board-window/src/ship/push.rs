use super::cargo::{Cargo, Checks, CARGO_MISSING};
use super::flight::Flight;
use super::held::Held;
use super::queueby::QueueBy;
use super::world::Real;
use super::{short, wait_for_room, Replayed, World, MAIN};
use crate::reader::items::lanes;
use std::path::Path;

const REPLAYS: u32 = 3;

pub struct Broke {
    pub sha: String,
    pub bad: Vec<String>,
    pub log: String,
    pub checks: Checks,
}

pub type Landing = Result<String, Option<Broke>>;

pub struct Push;

impl Push {
    pub fn wait(tries: u32) -> u64 {
        (60 << (tries.max(1) - 1).min(4)).min(600)
    }

    pub fn bumps(lane: &str) -> bool {
        matches!(lane, "" | "bugs" | "refactor")
    }

    pub fn lane_kind(lane: &str) -> &'static str {
        match lane {
            "" => "minor",
            "bugs" => "patch",
            _ => "",
        }
    }

    pub fn bigger(a: &str, b: &str) -> String {
        if a == "minor" || b == "minor" {
            "minor".to_string()
        } else if a.is_empty() {
            b.to_string()
        } else {
            a.to_string()
        }
    }

    fn moved(w: &mut dyn World, old: &str, new: &str) -> Checks {
        let mut files = w.changed_in(&format!("{old}..{new}"));
        files.extend(w.changed_in(&format!("{MAIN}...{new}")));
        Checks::of(&files)
    }

    fn replay_checked(w: &mut dyn World, old: &str, new: &str) -> Result<(), Option<Broke>> {
        let checks = Self::moved(w, old, new);
        if !checks.frees() {
            return Ok(());
        }
        let (bad, log) = loop {
            let (bad, log) = w.free_cargo(new, &checks);
            if !Cargo::no_room(&bad) {
                break (bad, log);
            }
            wait_for_room(w, new);
        };
        if bad.first().is_some_and(|step| step == CARGO_MISSING) {
            w.say(&format!(
                "  cargo is not installed for {}: stopping",
                short(new)
            ));
            return Err(None);
        }
        if bad.is_empty() {
            return Ok(());
        }
        w.say(&format!("  {} fails cargo: {}", short(new), bad.join(" ")));
        Err(Some(Broke {
            sha: new.to_string(),
            bad,
            log,
            checks,
        }))
    }

    fn over_main(w: &mut dyn World, sha: &str) -> Landing {
        let mut sha = sha.to_string();
        let mut tries = 0;
        while !w.is_ancestor(MAIN, &sha) {
            if tries == REPLAYS {
                w.say(&format!(
                    "  main moved under {} again and again: stopping (rebase by hand)",
                    short(&sha)
                ));
                return Err(None);
            }
            if tries > 0 {
                w.fetch();
            }
            let moved = match w.replay(&sha) {
                Replayed::On(moved) => moved,
                Replayed::WaitsForSource => {
                    w.say("  the rebase session waits for a source, the ship lock is free");
                    if !w.wait_for_source() {
                        w.say("  stopped while it waited for a source: nothing pushed");
                        return Err(None);
                    }
                    w.say("  a source has room, the ship lock is taken again");
                    w.fetch();
                    continue;
                }
                Replayed::Failed => String::new(),
            };
            if moved.is_empty() {
                w.say(&format!(
                    "  main moved under {}: stopping (rebase by hand)",
                    short(&sha)
                ));
                return Err(None);
            }
            w.say(&format!(
                "  {} replayed over main: {}",
                short(&sha),
                short(&moved)
            ));
            Self::replay_checked(w, &sha, &moved)?;
            sha = moved;
            tries += 1;
        }
        Ok(sha)
    }

    fn to_main(w: &mut dyn World, sha: &str) -> Landing {
        w.fetch();
        let mut sha = sha.to_string();
        for tries in 1.. {
            sha = Self::over_main(w, &sha)?;
            if w.push(&sha) {
                break;
            }
            let wait = Self::wait(tries);
            if tries == 1 || tries % 6 == 0 {
                w.say(&format!(
                    "  push failed (GitHub not reachable?): trying again every {} min",
                    wait / 60
                ));
            }
            w.sleep(wait);
            w.fetch();
        }
        Ok(sha)
    }

    fn landed(w: &mut dyn World, sha: &str) -> Landing {
        let pushed = Self::to_main(w, sha)?;
        w.shipped(&pushed);
        w.say(&format!("  pushed {} to main", short(&pushed)));
        Ok(pushed)
    }

    pub fn only(w: &mut dyn World, sha: &str) -> Option<String> {
        Self::landed(w, sha).ok()
    }

    fn bump_of(w: &mut dyn World, lane: &str, noted: Option<&str>, pushed: &str) -> &'static str {
        let Some(folder) = noted.filter(|_| lane.is_empty()) else {
            return Self::lane_kind(lane);
        };
        let titles = Flight::record_of(w, folder, pushed)
            .map(|record| record.titles)
            .unwrap_or_default();
        let not_last = |w: &mut dyn World, at: usize| {
            let (before, after) = (
                titles[..at].iter().filter(|t| **t == titles[at]).count(),
                titles[at + 1..].contains(&titles[at]),
            );
            let before = u32::try_from(before).unwrap_or(u32::MAX);
            after || w.not_last_part(folder, &titles[at], before)
        };
        if !titles.is_empty() && (0..titles.len()).all(|at| not_last(&mut *w, at)) {
            "patch"
        } else {
            Self::lane_kind(lane)
        }
    }

    pub fn land(w: &mut dyn World, lane: &str, sha: &str, noted: Option<&str>) -> Landing {
        let build = short(sha);
        let held = Held::take(w, &format!("push of {build}"), &format!("pushes {build}"));
        let pushed = Self::landed(&mut *held.0, sha)?;
        if let Some(folder) = noted {
            Flight::note_pushed(&mut *held.0, folder, &pushed);
        }
        if Self::bumps(lane) {
            let bump = Self::bump_of(&mut *held.0, lane, noted, &pushed);
            let kind = Self::bigger(&held.0.kind_left(), bump);
            held.0.keep_kind(&kind);
        }
        Ok(pushed)
    }

    pub fn and_note(
        w: &mut dyn World,
        lane: &str,
        sha: &str,
        noted: Option<&str>,
    ) -> Option<String> {
        Self::land(w, lane, sha, noted).ok()
    }

    pub fn and_mark(w: &mut dyn World, lane: &str, own: &str, sha: &str) -> bool {
        let Some(pushed) = Self::and_note(w, lane, sha, None) else {
            return false;
        };
        let folders: Vec<&str> = lanes().map(|(folder, _)| folder).collect();
        Flight::mark_pushed_in(w, own, &folders, &pushed);
        true
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let [sha] = args else {
            eprintln!("usage: prw-dev run push <sha>");
            return 2;
        };
        QueueBy::by_runner();
        let mut w = Real::at(tools, "");
        let (lane, own) = (w.lane.env.clone(), w.lane.folder.clone());
        i32::from(!Self::and_mark(&mut w, &lane, &own, sha))
    }
}
