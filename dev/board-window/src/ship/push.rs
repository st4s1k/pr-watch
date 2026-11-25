// The doctor's push (it was runner/ts/push.ts; `prw-dev run push <sha>`): a built commit pushed to main, under the
// ship lock, so the runners and a doctor's push take turns. A push releases nothing: it keeps its bump (state/.release-kind) for the
// next cut, which runs the one suite for every lane's commits since the last release (release.rs). It is replayed over main first when main got a release or another
// runner's item since its base (the work folder `ship`). No network, VPN off or GitHub down: the push waits for it (1, 2, 4, 8,
// then every 10 min), replayed again over main each time main moved meanwhile. Then its item leaves its queue (flight.rs). The
// runners' own ship (shipping.rs) pushes through here too.
use super::cargo::{Cargo, CARGO_MISSING};
use super::flight::Flight;
use super::held::Held;
use super::queueby::QueueBy;
use super::world::Real;
use super::{short, Replayed, World, MAIN};
use crate::reader::items::lanes;
use std::path::Path;

const REPLAYS: u32 = 3; // main may move again while a session settles a clash: replayed at most 3 times

/// A replayed commit that fails cargo's fmt or clippy: it is not pushed. The ship sends it to a fix session
pub struct Broke {
    pub sha: String,
    pub bad: Vec<String>,
    pub log: String,
}

/// What a push gave: the sha that landed, or why not. `Err(None)`: it could not (said in queue.log)
pub type Landing = Result<String, Option<Broke>>;

/// The push to main and its bump
pub struct Push;

impl Push {
    /// Seconds before the next push after `tries` failed: 1, 2, 4, 8 min, then every 10 min
    pub fn wait(tries: u32) -> u64 {
        (60 << (tries.max(1) - 1).min(4)).min(600)
    }

    /// Whether that lane's push (LANE) asks for a bump: the app's, bugs' and the Refactor lane's. The bump waits for the next
    /// release; the cut itself skips when no shipped file changed
    pub fn bumps(lane: &str) -> bool {
        matches!(lane, "" | "bugs" | "refactor")
    }

    /// The lane's bump: minor for the queue's features, patch for the bugs, "" for any other
    pub fn lane_kind(lane: &str) -> &'static str {
        match lane {
            "" => "minor",
            "bugs" => "patch",
            _ => "",
        }
    }

    /// The bigger of two bumps: minor wins, else the one that is set
    pub fn bigger(a: &str, b: &str) -> String {
        if a == "minor" || b == "minor" {
            "minor".to_string()
        } else if a.is_empty() {
            b.to_string()
        } else {
            a.to_string()
        }
    }

    /// Whether the replay of `old` as `new` needs cargo's free steps: main's new commits or the replayed commit touch Rust
    fn rust_moved(w: &mut dyn World, old: &str, new: &str) -> bool {
        let mut files = w.changed_in(&format!("{old}..{new}")); // what main added since `old` forked
        files.extend(w.changed_in(&format!("{MAIN}...{new}"))); // what the replayed commit changes
        files.iter().any(|path| Cargo::is_rust(path))
    }

    /// `new`, the replay of `old`, held to fmt and clippy when Rust moved (2026-11-11: two builds that passed alone broke main
    /// together): the failure, none when it may go
    fn replay_checked(w: &mut dyn World, old: &str, new: &str) -> Result<(), Option<Broke>> {
        if !Self::rust_moved(w, old, new) {
            return Ok(());
        }
        let (bad, log) = w.free_cargo(new);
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
        }))
    }

    /// `sha` replayed over main when main moved (all its commits not on main): the sha on top of main, or why not (said in
    /// queue.log)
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

    /// `sha` pushed to main, replayed over it first when main moved, and again each time main moved while the push waited
    /// (2026-10-14: main moved during 5 h without the network, and the lane stopped once it came back): the sha pushed, or why not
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

    /// `sha` pushed to main, replayed over it first when main moved: the sha that landed, or why not (said in queue.log)
    fn landed(w: &mut dyn World, sha: &str) -> Landing {
        let pushed = Self::to_main(w, sha)?;
        w.shipped(&pushed);
        w.say(&format!("  pushed {} to main", short(&pushed)));
        Ok(pushed)
    }

    /// [landed], for a caller that needs only whether it did
    pub fn only(w: &mut dyn World, sha: &str) -> Option<String> {
        Self::landed(w, sha).ok()
    }

    /// The bump of this push: a part before the last of an app item keeps a patch, else the lane's own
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
            after || w.not_last_part(folder, &titles[at], before as u32)
        };
        if !titles.is_empty() && (0..titles.len()).all(|at| not_last(&mut *w, at)) {
            "patch"
        } else {
            Self::lane_kind(lane)
        }
    }

    /// Under the ship lock: `sha` pushed, its lane's bump kept for the next release (a test fix or a tools item keeps none). `noted`: the
    /// queue folder whose record says the item is on main (a ship's). The sha that landed, or why not
    pub fn land(w: &mut dyn World, lane: &str, sha: &str, noted: Option<&str>) -> Landing {
        let build = short(sha);
        let held = Held::take(w, &format!("push of {build}"), &format!("pushes {build}"));
        let pushed = Self::landed(&mut *held.0, sha)?;
        if let Some(folder) = noted {
            Flight::note_pushed(&mut *held.0, folder, &pushed);
        }
        if Self::bumps(lane) {
            let bump = Self::bump_of(&mut *held.0, lane, noted, &pushed);
            let kind = Self::bigger(&held.0.kind_left(), bump); // the lane's bump, kept until a cut lands
            held.0.keep_kind(&kind);
        }
        Ok(pushed)
    }

    /// [land], for a caller that needs only whether it did
    pub fn and_note(
        w: &mut dyn World,
        lane: &str,
        sha: &str,
        noted: Option<&str>,
    ) -> Option<String> {
        Self::land(w, lane, sha, noted).ok()
    }

    /// The doctor's push for that lane's runner: `sha` pushed, then its item out of its queue (the folder `own`, or any
    /// lane's that has it), marked with the sha that landed. False when the push did not land
    pub fn and_mark(w: &mut dyn World, lane: &str, own: &str, sha: &str) -> bool {
        let Some(pushed) = Self::and_note(w, lane, sha, None) else {
            return false;
        };
        let folders: Vec<&str> = lanes().map(|(folder, _)| folder).collect();
        Flight::mark_pushed_in(w, own, &folders, &pushed);
        true
    }

    /// `prw-dev run push <sha>`: 0 pushed, 1 not pushed, 2 a wrong call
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
