use super::cargo::{Cargo, Checks, CARGO_MISSING};
use super::clock::Clock;
use super::flight::Flight;
use super::git::Git;
use super::held::Held;
use super::queue::ShipQueue;
use super::queueby::QueueBy;
use super::release::ShipRelease;
use super::world::Real;
use super::{short, wait_for_room, Replayed, MAIN};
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

    fn moved(git: &dyn Git, old: &str, new: &str) -> Checks {
        let mut files = git.changed_in(&format!("{old}..{new}"));
        files.extend(git.changed_in(&format!("{MAIN}...{new}")));
        Checks::of(&files)
    }

    pub(super) fn replay_checked(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        old: &str,
        new: &str,
    ) -> Result<(), Option<Broke>> {
        Self::free_checked(clock, release, new, Self::moved(git, old, new))
    }

    pub(crate) fn free_checked(
        clock: &dyn Clock,
        release: &dyn ShipRelease,
        sha: &str,
        checks: Checks,
    ) -> Result<(), Option<Broke>> {
        if !checks.frees() {
            return Ok(());
        }
        let (bad, log) = loop {
            let (bad, log) = release.free_cargo(sha, &checks);
            if !Cargo::no_room(&bad) {
                break (bad, log);
            }
            wait_for_room(clock, release, sha);
        };
        if bad.first().is_some_and(|step| step == CARGO_MISSING) {
            release.say(&format!(
                "  cargo is not installed for {}: stopping",
                short(sha)
            ));
            return Err(None);
        }
        if bad.is_empty() {
            return Ok(());
        }
        release.say(&format!("  {} fails cargo: {}", short(sha), bad.join("; ")));
        Err(Some(Broke {
            sha: sha.to_string(),
            bad,
            log,
            checks,
        }))
    }

    fn over_main(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        sha: &str,
    ) -> Landing {
        let mut sha = sha.to_string();
        let mut tries = 0;
        while !git.is_ancestor(MAIN, &sha) {
            if tries == REPLAYS {
                release.say(&format!(
                    "  main moved under {} again and again: stopping (rebase by hand)",
                    short(&sha)
                ));
                return Err(None);
            }
            if tries > 0 {
                git.fetch();
            }
            let moved = match git.replay(&sha) {
                Replayed::On(moved) => moved,
                Replayed::WaitsForSource => {
                    release.say("  the rebase session waits for a source, the ship lock is free");
                    if !release.wait_for_source() {
                        release.say("  stopped while it waited for a source: nothing pushed");
                        return Err(None);
                    }
                    release.say("  a source has room, the ship lock is taken again");
                    git.fetch();
                    continue;
                }
                Replayed::Failed => String::new(),
            };
            if moved.is_empty() {
                release.say(&format!(
                    "  main moved under {}: stopping (rebase by hand)",
                    short(&sha)
                ));
                return Err(None);
            }
            release.say(&format!(
                "  {} replayed over main: {}",
                short(&sha),
                short(&moved)
            ));
            Self::replay_checked(clock, git, release, &sha, &moved)?;
            sha = moved;
            tries += 1;
        }
        Ok(sha)
    }

    fn to_main(clock: &dyn Clock, git: &dyn Git, release: &dyn ShipRelease, sha: &str) -> Landing {
        git.fetch();
        let mut sha = sha.to_string();
        for tries in 1.. {
            sha = Self::over_main(clock, git, release, &sha)?;
            if git.push(&sha) {
                break;
            }
            let wait = Self::wait(tries);
            if tries == 1 || tries % 6 == 0 {
                release.say(&format!(
                    "  push failed (GitHub not reachable?): trying again every {} min",
                    wait / 60
                ));
            }
            clock.sleep(wait);
            git.fetch();
        }
        Ok(sha)
    }

    fn landed(clock: &dyn Clock, git: &dyn Git, release: &dyn ShipRelease, sha: &str) -> Landing {
        let pushed = Self::to_main(clock, git, release, sha)?;
        release.shipped(&pushed);
        release.say(&format!("  pushed {} to main", short(&pushed)));
        Ok(pushed)
    }

    pub fn only(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        sha: &str,
    ) -> Option<String> {
        Self::landed(clock, git, release, sha).ok()
    }

    fn bump_of(
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        lane: &str,
        noted: Option<&str>,
        pushed: &str,
    ) -> &'static str {
        let Some(folder) = noted.filter(|_| lane.is_empty()) else {
            return Self::lane_kind(lane);
        };
        let titles = Flight::record_of(git, release, folder, pushed)
            .map(|record| record.titles)
            .unwrap_or_default();
        let not_last = |at: usize| {
            let (before, after) = (
                titles[..at].iter().filter(|t| **t == titles[at]).count(),
                titles[at + 1..].contains(&titles[at]),
            );
            let before = u32::try_from(before).unwrap_or(u32::MAX);
            after || queue.not_last_part(folder, &titles[at], before)
        };
        if !titles.is_empty() && (0..titles.len()).all(not_last) {
            "patch"
        } else {
            Self::lane_kind(lane)
        }
    }

    pub fn land(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        lane: &str,
        sha: &str,
        noted: Option<&str>,
    ) -> Landing {
        let build = short(sha);
        let _held = Held::take(
            release,
            &format!("push of {build}"),
            &format!("pushes {build}"),
        );
        let pushed = Self::landed(clock, git, release, sha)?;
        if let Some(folder) = noted {
            Flight::note_pushed(git, release, folder, &pushed);
        }
        if Self::bumps(lane) {
            let bump = Self::bump_of(git, queue, release, lane, noted, &pushed);
            let kind = Self::bigger(&release.kind_left(), bump);
            release.keep_kind(&kind);
        }
        Ok(pushed)
    }

    pub fn and_note(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        lane: &str,
        sha: &str,
        noted: Option<&str>,
    ) -> Option<String> {
        Self::land(clock, git, queue, release, lane, sha, noted).ok()
    }

    pub fn and_mark(
        clock: &dyn Clock,
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        lane: &str,
        own: &str,
        sha: &str,
    ) -> bool {
        let Some(pushed) = Self::and_note(clock, git, queue, release, lane, sha, None) else {
            return false;
        };
        let folders: Vec<&str> = lanes().map(|(folder, _)| folder).collect();
        Flight::mark_pushed_in(git, queue, release, own, &folders, &pushed);
        true
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let [sha] = args else {
            eprintln!("usage: prw-dev run push <sha>");
            return 2;
        };
        QueueBy::by_runner();
        let w = Real::at(tools, "");
        let (lane, own) = (w.lane.env.clone(), w.lane.folder.clone());
        i32::from(!Self::and_mark(&w, &w, &w, &w, &lane, &own, sha))
    }
}
