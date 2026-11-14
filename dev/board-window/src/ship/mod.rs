// The shipping, in Rust (part 6 of the dev tools' move): `prw-dev run ship` (ship.rs: the checks, a fix session for each that
// fails, the push and the release of a built commit), `prw-dev run park` (park.rs), `prw-dev run release` (release.rs) and
// `prw-dev run push` (push.rs, the doctor's push; an item's mark is mark.rs), all under the ship lock (hold.rs), a check and a
// release held while a ticket session waits for the Mac (macwait.rs). The checks: syntax.rs, cargo.rs, covered.rs; a tests
// batch: each.rs. The fix session is a process of its own (`prw-dev run session`, started by shipworld.rs). The build loop
// (loops/) parks and retries through park.rs.
// The world comes in as a `World` (a ship's as a `ShipWorld`); the real one is world.rs and shipworld.rs.
pub mod cargo;
pub mod covered;
pub mod each;
pub mod freeze;
pub mod hold;
pub mod leftovers;
pub mod macwait;
pub mod mark;
pub mod park;
pub mod push;
pub mod rebase;
pub mod rebaseworld;
pub mod release;
#[allow(clippy::module_inception)] // the ship itself, among the shipping's files
pub mod ship;
pub mod shipworld;
pub mod suite;
pub mod syntax;
pub mod world;

use crate::control::builder;
use crate::Error;
use crate::reader::doctors::{LANES, RUNNERS};
use macwait::MacWait;
use mark::Flight;

/// The runner that ships: its lane as LANE names it ("" the feature runner), who it is in a lock ("the bug runner"), its
/// queue.log tag, the lane whose file keeps the last sha it shipped, its queue folder, and the names of its build and fix
/// folders among the work folders (twin of `OWN` and `folders()` in runner/ts/world.mjs)
#[derive(Clone)]
pub struct Lane {
    pub env: String,
    pub who: String,
    pub tag: String,
    pub marks: String,
    pub folder: String,
    pub dev: String,
    pub fix: String,
    pub builder: u32, // this builder's number in its lane: 1, or 2 and up for the lane's other builders
}

/// A runner's name in a lock by its lane (twin of `RUNNERS` in hold.ts); a lane that is no runner's is the feature runner
fn runner(state: &str) -> &'static str {
    LANES.iter().take(RUNNERS).find(|l| l.1 == state).map_or(LANES[0].3, |l| l.3)
}

/// Whether a lock's holder or waiter is one of the runners (any other names itself in its wait: "a doctor waits for …")
pub(crate) fn is_runner(who: &str) -> bool {
    LANES.iter().take(RUNNERS).any(|l| l.3 == who)
}

/// A runner's state name by its lane as LANE names it: its own, and "queue" for the feature runner
pub(crate) fn state_of(lane: &str) -> &str {
    if matches!(lane, "bugs" | "testfix" | "tools" | "refactor") { lane } else { "queue" }
}

impl Lane {
    /// `lane`: LANE; `builder`: BUILDER ("2" and up are a build lane's other builders); `who`: WHO, another name in a lock (a
    /// doctor's push says so); `folder`: the queue folder a park looks in, "" for the lane's own
    pub fn of(lane: &str, builder: &str, who: &str, folder: &str) -> Lane {
        let state = state_of(lane);
        let n = if state == "tools" { 1 } else { builder.parse::<u32>().unwrap_or(1).max(1) }; // the tools runner has one builder
        let own = match state {
            "queue" | "tools" => "", // the tools runner shares the feature runner's mark
            own => own,
        };
        let (dev, fix) = match state {
            "queue" | "tools" => ("dev", "fix"), // the tools runner's ship by hand uses the feature runner's
            "bugs" => ("bugs", "bugfix"),
            "testfix" => ("testfix", "testfix-fix"),
            _ => ("refactor", "refactor-fix"),
        };
        let (dev, fix) = if n >= 2 { builder::folders(dev, n) } else { (dev.to_string(), fix.to_string()) };
        Lane {
            dev,
            fix,
            builder: n,
            env: lane.to_string(),
            who: if who.is_empty() { runner(state).to_string() } else { who.to_string() },
            tag: builder::tag(state, n),
            marks: builder::marks(own, state, n),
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
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error>;
    /// Whether commit `a` is under `b` (origin/main under a sha: main did not move)
    fn is_ancestor(&mut self, a: &str, b: &str) -> bool;
    /// That sha's commits that are not on origin/main replayed over it in the work folder `ship`: the new sha, "" when it could not
    fn replay(&mut self, sha: &str) -> String;
    /// The files a git range changed ("a..b", "main...b")
    fn changed_in(&mut self, range: &str) -> Vec<String>;
    /// fmt and clippy of that replayed sha (checked out in the work folder `ship`): the failing step, none when both pass; and
    /// the log of the run
    fn free_cargo(&mut self, sha: &str) -> (Vec<String>, String);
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
    /// The ids queued in that queue folder on origin/queue now, but those of a push that is on main and not yet marked; none when
    /// the look failed (freeze.rs)
    fn queued_now(&mut self, folder: &str) -> Option<Vec<String>>;
    /// The ids of that folder queued at the last release; none: no list yet
    fn freeze(&mut self, folder: &str) -> Option<Vec<String>>;
    /// That list kept
    fn keep_freeze(&mut self, folder: &str, ids: &[String]);
    /// The full suite on that sha, in the test checkout (suite.rs)
    fn suite(&mut self, sha: &str) -> suite::Suite;
    /// The failed tests `failed` of the suite on that sha, queued in the tests lane (`log`: the suite's log)
    fn queue_failures(&mut self, sha: &str, log: &str, failed: &[String]);
    /// The parked item `id` of that queue folder: its title and its whole text; none when it is not parked
    fn parked_text(&mut self, folder: &str, id: &str) -> Option<(String, String)>;
    /// dev/topics/<name>.md written; false when the file is there already (never overwritten)
    fn write_topic(&mut self, name: &str, text: &str) -> bool;
    /// The seconds the usage gate holds the bug runner's builds still; none: it does not
    fn gate_wait(&mut self) -> Option<i64>;
    /// When the newest release was cut (seconds since 1970), 0 when none
    fn tag_at(&mut self) -> i64;
    /// Now, in seconds since 1970
    fn seconds(&mut self) -> i64;
}

/// A commit of a build's branch that is not on main
#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
}

/// How a fix session ended (twin of `SessionEnd` in runner/ts/session.ts, the fields a ship reads): its last line, the model it
/// ran on, what cut it off (the usage limit, the network, the login, the API credit), whether its wait to start ended with the
/// item, and the wait a usage limit asks for ("again at 14:05")
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionEnd {
    pub result: String,
    pub model: String,
    pub limited: bool,
    pub offline: bool,
    pub login: bool,
    pub credit: bool,
    pub stopped: bool,
    pub limit_seconds: u64,
    pub limit_again: String,
}

/// What a ship needs of the world besides a push's: the commit's files read from git, the parser, the fix folder, cargo there,
/// the item in the runner's own queue folder, the Bugs queue's size, and one fix session
pub trait ShipWorld: World {
    /// The files that sha changed since its fork from main
    fn changed(&mut self, sha: &str) -> Vec<String>;
    /// That file's text at that sha; none: the item removed it
    fn file_at(&mut self, sha: &str, path: &str) -> Option<String>;
    /// bash -n on that text, 60 s at most
    fn parse(&mut self, path: &str, text: &str) -> syntax::Parsed;
    fn write(&mut self, path: &str, text: &str);
    /// sessions/<kind>-<sha>.log
    fn log_of(&mut self, kind: &str, sha: &str) -> String;
    /// The fix folder, clean, at that sha; false: it could not
    fn fix_tree(&mut self, sha: &str) -> bool;
    /// fmt, clippy, the tests and the doctests in the fix folder's Rust workspace, into that log: the failing step and the
    /// tests it named (`guard_only`: just the app's layout guard, for a commit of devboard source). The wait for the cargo lock
    /// and the start of the tests are said in queue.log
    fn cargo(&mut self, sha: &str, log: &str, guard_only: bool) -> Vec<String>;
    /// origin/main..<sha>, oldest first
    fn base_commits(&mut self, sha: &str) -> Vec<Commit>;
    /// Whether a queued item has that subject as its title
    fn names_item(&mut self, subject: &str) -> bool;
    /// The queued item's text now; none when no queued item has that whole title (gone or parked)
    fn item_text(&mut self, title: &str) -> Option<String>;
    /// The item is in done/ with this commit (its sha, or its change is on main already)
    fn item_done(&mut self, title: &str, sha: &str) -> bool;
    /// The slug of the parked item whose whole title is that; none: not parked
    fn parked_slug(&mut self, title: &str) -> Option<String>;
    /// The items in the Bugs queue now
    fn bugs_queued(&mut self) -> usize;
    /// One fix session in the clone; `retry`: on Opus, high. Its wait to start ends when the item of `sha` and `title`, read as
    /// `seen` when the ship began, ended meanwhile
    fn fix_session(&mut self, prompt: &str, retry: bool, sha: &str, title: &str, seen: Option<&str>) -> SessionEnd;
}

/// The ship lock, held: let go when dropped, so every way out lets go (a lock left behind would stop every push)
pub(crate) struct Held<'a, W: World + ?Sized = dyn World>(pub &'a mut W);

impl<'a, W: World + ?Sized> Held<'a, W> {
    pub(crate) fn take(w: &'a mut W, what: &str, next: &str) -> Held<'a, W> {
        w.hold(what, next);
        Held(w)
    }
}

impl<W: World + ?Sized> Drop for Held<'_, W> {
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
