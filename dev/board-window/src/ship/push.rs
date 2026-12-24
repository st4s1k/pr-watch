use super::cargo::{Cargo, CargoEnd, Checks, SlotWait, BOARD_CRATE, CARGO_MISSING};
use super::cicheck::{CiCheck, CiOutcome};
use super::clock::Clock;
use super::devchecks::{CheckParts, DevEnd};
use super::flight::Flight;
use super::git::Git;
use super::held::{Door, Held};
use super::queue::ShipQueue;
use super::queueby::QueueBy;
use super::release::ShipRelease;
use super::steps::Steps;
use super::world::Real;
use super::wrong::Failing;
use super::{short, wait_for_room, Replayed, MAIN};
use crate::reader::items::lanes;
use std::path::Path;

const REPLAYS: u32 = 3;
const ROOT_MANIFESTS: [&str; 2] = ["Cargo.toml", "Cargo.lock"];

pub struct Broke {
    pub sha: String,
    pub bad: Vec<String>,
    pub log: String,
    pub failing: Failing,
}

pub type Landing = Result<String, Option<Broke>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickEnd {
    Passed,
    Skipped,
}

#[derive(Clone, Copy)]
pub struct Who<'a> {
    pub lane: &'a str,
    pub noted: Option<&'a str>,
    pub unchecked: bool,
}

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

    pub(super) fn moved(git: &dyn Git, old: &str, new: &str) -> Checks {
        let (Some(gained), Some(files)) = (
            git.changed_in(&format!("{old}..{new}")),
            git.changed_in(&format!("{MAIN}...{new}")),
        ) else {
            return Checks::of_changed(None);
        };
        let delta = Checks::of(&gained);
        let mut own = Checks::of(&files);
        let paired = delta.crates.contains(&BOARD_CRATE) && Checks::build_with_board(&files);
        let ci_moved = gained.iter().any(|path| Checks::sets_up_ci(path));
        if !ci_moved
            && (delta.is_empty()
                || (!delta.app
                    && !delta.skills.is_changed()
                    && !own.devboard
                    && own.crates.is_empty()
                    && !paired))
        {
            return Checks::default();
        }
        let board_unmoved = !ci_moved
            && !delta.devboard
            && delta.crates.is_empty()
            && !Checks::build_with_board(&gained)
            && !Checks::change_guards(&gained)
            && !gained
                .iter()
                .any(|path| ROOT_MANIFESTS.contains(&path.as_str()));
        if !own.app && !own.skills.is_changed() && board_unmoved {
            return Checks::default();
        }
        if own.devboard && delta.crates.contains(&BOARD_CRATE) && !own.crates.contains(&BOARD_CRATE)
        {
            own.crates.push(BOARD_CRATE);
        }
        own
    }

    pub(super) fn replay_checked(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        old: &str,
        new: &str,
    ) -> Result<bool, Option<Broke>> {
        if Self::own_files_moved(git, old, new) {
            Self::dev_checked(git, release, new)?;
        }
        let checks = Self::moved(git, old, new);
        let needed = !checks.is_empty();
        Self::fully_checked(clock, git, release, new, checks)?;
        Ok(needed)
    }

    pub(super) fn needed(git: &dyn Git, old: &str, new: &str) -> Checks {
        let carried = git.cloud_checked(old) && Self::moved(git, old, new).is_empty();
        if carried || git.cloud_checked(new) {
            return Checks::default();
        }
        Checks::of_changed(git.changed_in(&format!("{MAIN}...{new}")).as_deref())
    }

    fn own_checked(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        sha: &str,
    ) -> Result<(), Option<Broke>> {
        Self::dev_checked(git, release, sha)?;
        let checks = Self::needed(git, sha, sha);
        Self::fully_checked(clock, git, release, sha, checks)
    }

    fn own_files_moved(git: &dyn Git, old: &str, new: &str) -> bool {
        let (Some(gained), Some(own)) = (
            git.changed_in(&format!("{old}..{new}")),
            git.changed_in(&format!("{MAIN}...{new}")),
        ) else {
            return true;
        };
        gained.iter().any(|path| own.contains(path))
    }

    pub(super) fn dev_checked(
        git: &dyn Git,
        release: &dyn ShipRelease,
        sha: &str,
    ) -> Result<(), Option<Broke>> {
        let files = git.changed_in(&format!("{MAIN}...{sha}"));
        match release.dev_parts(sha, &CheckParts::asked_by(files.as_deref())) {
            DevEnd::Passed => Ok(()),
            DevEnd::NoFolder => {
                release.say(&DevEnd::no_folder("fix", sha));
                Err(None)
            }
            DevEnd::Red { bad, log } => {
                release.say(&format!(
                    "  {} fails the dev checks: {} (log: {log})",
                    short(sha),
                    bad.join(" ")
                ));
                Err(Some(Broke {
                    sha: sha.to_string(),
                    bad,
                    log,
                    failing: Failing::Dev,
                }))
            }
        }
    }

    pub(super) fn quick_checked(
        clock: &dyn Clock,
        release: &dyn ShipRelease,
        sha: &str,
        checks: &Checks,
        wait: SlotWait,
    ) -> Result<QuickEnd, Option<Broke>> {
        if !Steps::Quick.any(checks) {
            return Ok(QuickEnd::Passed);
        }
        let (end, log) = Self::cargo_here(clock, release, sha, checks, Steps::Quick, wait)?;
        match end {
            CargoEnd::Skipped => Ok(QuickEnd::Skipped),
            CargoEnd::Ran(bad) => {
                Self::verdict(release, sha, checks.clone(), bad, log)?;
                Ok(QuickEnd::Passed)
            }
        }
    }

    pub(super) fn fully_checked(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        sha: &str,
        checks: Checks,
    ) -> Result<(), Option<Broke>> {
        if checks.is_empty() || git.cloud_checked(sha) {
            return Ok(());
        }
        Self::quick_checked(clock, release, sha, &checks, SlotWait::Block)?;
        let cloud = CiCheck::settled(git.ci_check(sha, &|| false));
        Self::judged(clock, release, sha, checks, cloud, Steps::Rest)
    }

    pub(super) fn judged(
        clock: &dyn Clock,
        release: &dyn ShipRelease,
        sha: &str,
        checks: Checks,
        cloud: CiOutcome,
        here: Steps,
    ) -> Result<(), Option<Broke>> {
        let (bad, log) = match cloud {
            CiOutcome::Green { .. } => return Ok(()),
            CiOutcome::Red { bad, log } => (bad, log),
            CiOutcome::Unavailable(_) => {
                if !here.any(&checks) {
                    return Ok(());
                }
                match Self::cargo_here(clock, release, sha, &checks, here, SlotWait::Block)? {
                    (CargoEnd::Ran(bad), log) => (bad, log),
                    (CargoEnd::Skipped, _) => return Ok(()),
                }
            }
        };
        Self::verdict(release, sha, checks, bad, log)
    }

    fn verdict(
        release: &dyn ShipRelease,
        sha: &str,
        checks: Checks,
        bad: Vec<String>,
        log: String,
    ) -> Result<(), Option<Broke>> {
        if bad.is_empty() {
            return Ok(());
        }
        let kept = if log.is_empty() {
            String::new()
        } else {
            format!(" (log: {log})")
        };
        release.say(&format!(
            "  {} fails cargo: {}{kept}",
            short(sha),
            bad.join("; ")
        ));
        Err(Some(Broke {
            sha: sha.to_string(),
            bad,
            log,
            failing: Failing::Cargo(checks),
        }))
    }

    fn cargo_here(
        clock: &dyn Clock,
        release: &dyn ShipRelease,
        sha: &str,
        checks: &Checks,
        steps: Steps,
        wait: SlotWait,
    ) -> Result<(CargoEnd, String), Option<Broke>> {
        crate::standing::update_current(|s, now| {
            s.set_check(crate::standing::CheckKind::Cargo, now);
        });
        loop {
            let Some((end, log)) = release.cargo_steps(sha, checks, steps, wait) else {
                release.say(&format!(
                    "  the fix folder could not be put at {} for cargo: stopping",
                    short(sha)
                ));
                return Err(None);
            };
            let CargoEnd::Ran(bad) = end else {
                return Ok((CargoEnd::Skipped, log));
            };
            if bad.first().is_some_and(|step| step == CARGO_MISSING) {
                release.say(&format!(
                    "  cargo is not installed for {}: stopping",
                    short(sha)
                ));
                return Err(None);
            }
            if !Cargo::no_room(&bad) {
                return Ok((CargoEnd::Ran(bad), log));
            }
            wait_for_room(clock, release, sha);
        }
    }

    pub(super) fn over_main(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        replay: &dyn Fn(&str) -> Replayed,
        sha: &str,
        tries: &mut u32,
    ) -> Landing {
        let mut sha = sha.to_string();
        let mut first = true;
        while !git.is_ancestor(MAIN, &sha) {
            if *tries == REPLAYS {
                release.say(&format!(
                    "  main moved under {} again and again: stopping (rebase by hand)",
                    short(&sha)
                ));
                return Err(None);
            }
            if !first {
                git.fetch();
            }
            first = false;
            let moved = match replay(&sha) {
                Replayed::On(moved) => moved,
                Replayed::WaitsForSource => {
                    release.say("  the rebase session cannot start now, the ship lock is free");
                    crate::standing::update_current(|s, now| {
                        s.set_wait(crate::standing::WaitWhy::Room, None, now);
                    });
                    if !release.wait_for_source() {
                        crate::standing::update_current(crate::standing::Standing::clear_wait);
                        release.say("  stopped while it waited for a source: nothing pushed");
                        return Err(None);
                    }
                    crate::standing::update_current(crate::standing::Standing::clear_wait);
                    release.say("  a source has room, the ship lock is taken again");
                    git.fetch();
                    first = true;
                    continue;
                }
                Replayed::Clashes => return Err(None),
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
            if Self::replay_checked(clock, git, release, &sha, &moved)? {
                *tries += 1;
            }
            sha = moved;
        }
        Ok(sha)
    }

    pub(super) fn wait_push(
        clock: &dyn Clock,
        git: &dyn Git,
        release: &dyn ShipRelease,
        tries: u32,
    ) {
        let wait = Self::wait(tries);
        if tries == 1 || tries.is_multiple_of(6) {
            release.say(&format!(
                "  push failed (GitHub not reachable?): trying again every {} min",
                wait / 60
            ));
        }
        crate::standing::update_current(|s, now| {
            s.set_wait(crate::standing::WaitWhy::PushRetry, None, now);
        });
        crate::pausespan::PauseSpan::of("push").in_scope(|| clock.sleep(wait));
        crate::standing::update_current(crate::standing::Standing::clear_wait);
        git.fetch();
    }

    pub(crate) fn bump_of(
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
        who: &Who,
        sha: &str,
    ) -> Landing {
        crate::standing::update_current(|s, now| {
            s.set_stage(crate::standing::Stage::Push, "", now);
        });
        let Who {
            lane,
            noted,
            mut unchecked,
        } = *who;
        let mut sha = sha.to_string();
        let replay = |sha: &str| git.replay(sha);
        let mut replays = 0;
        let mut tries = 1;
        let mut door = None;
        loop {
            if door.is_none() {
                door = Some(Self::door(release, &sha));
                git.fetch();
                if std::mem::take(&mut unchecked) {
                    Self::own_checked(clock, git, release, &sha)?;
                }
            }
            sha = Self::over_main(clock, git, release, &replay, &sha, &mut replays)?;
            crate::standing::update_current(|s, now| {
                s.set_stage(crate::standing::Stage::Push, "", now);
            });
            let build = short(&sha);
            let held = Held::take(
                release,
                &format!("push of {build}"),
                &format!("pushes {build}"),
            );
            git.fetch();
            if !git.is_ancestor(MAIN, &sha) {
                drop(held);
                continue;
            }
            if git.push(&sha) {
                release.shipped(&sha);
                release.say(&format!("  pushed {} to main", short(&sha)));
                if let Some(folder) = noted {
                    Flight::note_pushed(git, release, folder, &sha);
                }
                if Self::bumps(lane) {
                    let bump = Self::bump_of(git, queue, release, lane, noted, &sha);
                    let kind = Self::bigger(&release.kind_left(), bump);
                    release.keep_kind(&kind);
                }
                return Ok(sha);
            }
            drop(held);
            door = None;
            Self::wait_push(clock, git, release, tries);
            tries += 1;
        }
    }

    fn door<'a>(release: &'a dyn ShipRelease, sha: &str) -> Door<'a> {
        let build = short(sha);
        Door::take(
            release,
            &format!("landing of {build}"),
            &format!("lands {build}"),
        )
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
        let who = Who {
            lane,
            noted: None,
            unchecked: true,
        };
        let Ok(pushed) = Self::land(clock, git, queue, release, &who, sha) else {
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
