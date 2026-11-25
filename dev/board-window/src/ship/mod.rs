// The shipping, in Rust (part 6 of the dev tools' move): `prw-dev run ship` (shipping.rs: the checks, a fix session for each that
// fails, the push and the release of a built commit), `prw-dev run park` (park.rs), `prw-dev run release` (release.rs) and
// `prw-dev run push` (push.rs, the doctor's push; an item's mark is flight.rs), all under the ship lock (hold.rs, held.rs), a
// check and a release held while a ticket session waits for the Mac (macwait.rs). The checks: checked.rs, parsed.rs, cargo.rs, covered.rs
// (what they found wrong: wrong.rs); a tests batch: each.rs. The fix session is a process of its own (`prw-dev run session`,
// started by world.rs). The build loop (loops/) parks and retries through park.rs.
// The world comes in as a `World` (a ship's as a `ShipWorld`); the real one is world.rs. The runner's names are lane.rs; the
// word it says in the queue, queueby.rs; the commands it starts, process.rs and prw.rs.
pub mod cargo;
pub mod checked;
pub mod clash;
pub mod covered;
pub mod docs;
pub mod each;
pub mod flight;
pub mod freeze;
pub mod held;
pub mod hold;
pub mod lane;
pub mod leftovers;
pub mod macwait;
pub mod park;
pub mod parsed;
pub mod process;
pub mod prw;
pub mod push;
pub mod queueby;
pub mod rebase;
pub mod release;
pub mod sessionend;
pub mod shipped;
pub mod shipping;
pub mod suite;
pub mod world;
pub mod wrong;

use crate::Error;
use flight::Flight;
use macwait::MacWait;
use sessionend::SessionEnd;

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
    fn queue_parked(
        &mut self,
        names: &[String],
        why: &str,
        build: &str,
    ) -> Option<(String, String)>;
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
    /// That sha's commits that are not on origin/main replayed over it in the work folder `ship`
    fn replay(&mut self, sha: &str) -> Replayed;
    fn wait_for_source(&mut self) -> bool;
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
    fn not_last_part(&mut self, folder: &str, title: &str, ahead: u32) -> bool;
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
    /// Those items of that queue folder marked VIP, made by `who` ("the release")
    fn mark_vip(&mut self, folder: &str, ids: &[String], who: &str);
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
    /// When the last docs sweep began (state/.docswept, seconds since 1970); none: never
    fn docs_swept_at(&mut self) -> Option<i64>;
    /// When the docs item of the release's sweep was queued (seconds since 1970); none: not yet
    fn docs_wait_began(&mut self) -> Option<i64>;
    /// Why the docs sweep may not start (the sessions held, or its own Pause); none: it may
    fn docs_stopped(&mut self) -> Option<String>;
    /// The docs sweep of that sha, in this process: the ids of the app docs items it queued, or why it failed
    fn docs_sweep(&mut self, head: &str) -> Result<Vec<String>, Error>;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Replayed {
    On(String),
    Failed,
    WaitsForSource,
}

impl Replayed {
    pub fn sha(self) -> String {
        match self {
            Replayed::On(moved) => moved,
            _ => String::new(),
        }
    }
}

/// A commit of a build's branch that is not on main
#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
}

/// What a ship needs of the world besides a push's: the commit's files read from git, the parser, the fix folder, cargo there,
/// the item in the runner's own queue folder, the Bugs queue's size, and one fix session
pub trait ShipWorld: World {
    /// The files that sha changed since its fork from main
    fn changed(&mut self, sha: &str) -> Vec<String>;
    /// That file's text at that sha; none: the item removed it
    fn file_at(&mut self, sha: &str, path: &str) -> Option<String>;
    /// bash -n on that text, 60 s at most
    fn parse(&mut self, path: &str, text: &str) -> parsed::Parsed;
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
    fn fix_session(
        &mut self,
        prompt: &str,
        retry: bool,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> SessionEnd;
}

/// The branch every push lands on, as the clone names it
pub(crate) const MAIN: &str = "origin/main";

/// A sha as the log names it: its first 7 characters
pub fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}
