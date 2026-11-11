// The shipping by hand, in Rust (part 6, second and third slices, of the dev tools' move): `prw-dev run park` (park.rs),
// `prw-dev run release` (release.rs) and `prw-dev run push` (push.rs, the doctor's push; its item's mark is mark.rs), all under
// the ship lock (hold.rs), a release held while a ticket session waits for the Mac (macwait.rs). Each file is the twin of the
// node file it names, with the same words, files and exit codes. The ship and the loops still call node's park.ts, release.ts,
// push.ts, shipmark.ts, hold.ts and macwait.ts: change both or neither. The world comes in as a `World`; the real one is world.rs.
pub mod hold;
pub mod macwait;
pub mod mark;
pub mod park;
pub mod push;
pub mod release;
pub mod world;

use crate::control::tag_of;
use crate::reader::doctors::{LANES, RUNNERS};
use crate::reader::lanes::REFACTOR2;
use macwait::MacWait;
use mark::Flight;

/// The runner that ships: its lane as LANE names it ("" the feature runner), who it is in a lock ("the bug runner"), its
/// queue.log tag, the lane whose file keeps the last sha it shipped, and its queue folder (twin of `OWN` and `folders()` in
/// runner/ts/world.mjs)
pub struct Lane {
    pub env: String,
    pub who: String,
    pub tag: String,
    pub marks: String,
    pub folder: String,
}

/// A runner's name in a lock by its lane (twin of `RUNNERS` in hold.ts); a lane that is no runner's is the feature runner
fn runner(state: &str) -> &'static str {
    LANES.iter().take(RUNNERS).find(|l| l.1 == state).map_or(LANES[0].3, |l| l.3)
}

/// Whether a lock's holder or waiter is one of the runners (any other names itself in its wait: "a doctor waits for …")
pub(crate) fn is_runner(who: &str) -> bool {
    LANES.iter().take(RUNNERS).any(|l| l.3 == who)
}

impl Lane {
    /// `lane`: LANE; `builder`: BUILDER ("2" is the Refactor lane's second builder); `who`: WHO, another name in a lock (a
    /// doctor's push says so); `folder`: the queue folder a park looks in, "" for the lane's own
    pub fn of(lane: &str, builder: &str, who: &str, folder: &str) -> Lane {
        let state = if matches!(lane, "bugs" | "testfix" | "tools" | "refactor") { lane } else { "queue" };
        let second = lane == "refactor" && builder == "2";
        let marks = match state {
            "queue" | "tools" => "", // the tools runner shares the feature runner's mark
            _ if second => "refactor2",
            own => own,
        };
        Lane {
            env: lane.to_string(),
            who: if who.is_empty() { runner(state).to_string() } else { who.to_string() },
            tag: if second { REFACTOR2.to_string() } else { tag_of(state) },
            marks: marks.to_string(),
            folder: if folder.is_empty() { crate::read::folder(state).to_string() } else { folder.to_string() },
        }
    }
}

/// What a park, a release and a push need of the world: the ship lock, git in the clone, the queue folder, the release's files,
/// the ticket sessions that wait for the Mac, and queue.log
pub trait World {
    /// The ship lock held for that step: what it does, and what it does once it has the lock
    fn hold(&mut self, what: &str, next: &str);
    fn let_go(&mut self);
    /// git fetch origin in the clone
    fn fetch(&mut self);
    /// origin/main's sha
    fn main_head(&mut self) -> String;
    /// A queue.log line
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    /// A commit's subject, "" when none
    fn subject(&mut self, sha: &str) -> String;
    /// The first of `names` that a queued item has, moved to parked/<lane>/ with `why` and `build`: its title and its slug
    fn queue_parked(&mut self, names: &[String], why: &str, build: &str) -> Option<(String, String)>;
    /// refs/parked/<slug>
    fn mark_parked(&mut self, slug: &str, sha: &str);
    /// The last sha this runner put on main (its lane's shipped mark)
    fn shipped(&mut self, sha: &str);
    /// The newest vX.Y.Z tag, "" when none
    fn newest_tag(&mut self) -> String;
    /// CHANGELOG.md at that sha
    fn changelog_at(&mut self, sha: &str) -> String;
    /// The files the app ships that changed between the newest tag and that sha
    fn shipped_since(&mut self, sha: &str) -> Vec<String>;
    /// The bump the pushes since the newest tag asked for (state/.release-kind): "", minor or patch
    fn kind_left(&mut self) -> String;
    /// That kept; "" clears it
    fn keep_kind(&mut self, kind: &str);
    /// bin/release.sh <version> on that sha; what it says is in sessions/release-<version>.log
    fn cut(&mut self, version: &str, sha: &str) -> bool;
    /// That log kept as release-<version>-failed-<HHMM>.log: its path
    fn keep_failed(&mut self, version: &str) -> String;
    /// The ticket sessions that wait for the Mac, or why the read failed
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, String>;
    /// Whether commit `a` is under `b` (origin/main under a sha: main did not move)
    fn is_ancestor(&mut self, a: &str, b: &str) -> bool;
    /// That sha's commits that are not on origin/main replayed over it in the work folder `ship`: the new sha, "" when it could not
    fn replay(&mut self, sha: &str) -> String;
    /// git push origin <sha>:main
    fn push(&mut self, sha: &str) -> bool;
    /// The item in flight of that queue folder (state/shipping-<folder>.json)
    fn flight(&mut self, folder: &str) -> Option<Flight>;
    /// That record kept; none takes the file away
    fn set_flight(&mut self, folder: &str, record: Option<&Flight>);
    /// Whether that queue folder has just one queued item with this whole title
    fn queued_as(&mut self, folder: &str, title: &str) -> bool;
    /// The item with this title out of that queue folder, done with that sha (a part built: its new words in). "" when marked or
    /// nothing more to try (said); else why it failed and may work later
    fn queue_done(&mut self, folder: &str, title: &str, sha: &str) -> String;
}

/// The ship lock, held: let go when dropped, so every way out lets go (a lock left behind would stop every push)
pub(crate) struct Held<'a>(pub &'a mut dyn World);

impl<'a> Held<'a> {
    pub(crate) fn take(w: &'a mut dyn World, what: &str, next: &str) -> Held<'a> {
        w.hold(what, next);
        Held(w)
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.let_go();
    }
}

/// The branch every push lands on, as the clone names it
pub(crate) const MAIN: &str = "origin/main";

/// A sha as the log names it: its first 7 characters
pub fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}
