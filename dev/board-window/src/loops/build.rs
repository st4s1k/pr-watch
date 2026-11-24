// The feature, bug, tests and Refactor runners' loop (it was runner/ts/buildloop.ts; `prw-dev run loop`, LANE names the runner):
// one queue item at a time, item N+1 built on item N while N ships beside it (one build and one ship at a time). It ends at
// its stop, when an item does not move twice, or after two parked items in a row; an empty queue waits. A VIP mark goes first,
// past the Bugs wait (the usage gate holds it). Pure: the world comes in as a `BuildWorld`, the real one is buildworld.rs. One pass
// is in buildrun.rs (with the item being shipped), the Bugs look bugslook.rs, one item's sessions builditem.rs.
use super::bugslook::BugsLook;
use super::buildrun::{Next, Run};
use super::nap::Nap;
use super::passworld::{LockGate, LoopEnd, PassWorld, BETWEEN};
use super::pick::Pick;
use super::plan::Ask;
use crate::session::End;
use crate::ship::short;

/// What the build loop needs of the world beside a pass's: git in the clone and the build folder, the queue folder, the
/// sessions, the ship beside the next build, the replay and the park
pub trait BuildWorld: PassWorld {
    /// The lane runs off the subscription (API credit or an Antigravity pool): the usage gate is not asked, its builds spend none of the Claude week
    fn off_subscription(&mut self) -> bool;
    /// LANE: "" the feature runner, bugs, testfix or refactor
    fn lane(&self) -> String;
    /// Its build folder: ../pr-watch-work/dev (bugs, testfix, refactor, refactor-2)
    fn dev(&self) -> String;
    /// The commit is already on origin/main (its item shipped)
    fn on_main(&mut self, sha: &str) -> bool;
    /// The build folder there (a worktree of the clone)
    fn dev_tree(&mut self);
    /// git fetch origin in the clone
    fn fetch(&mut self);
    /// origin/main's sha
    fn main_head(&mut self) -> String;
    /// The titles of the items added since the last look
    fn new_items(&mut self) -> Vec<String>;
    /// The groom after an add, with the titles added
    fn groom(&mut self, added: &[String]);
    /// The queue's turn moves on past the item started
    fn turn(&mut self, item: &str);
    /// The commit subjects after `from` up to `to`, oldest first
    fn subjects(&mut self, from: &str, to: &str) -> Vec<String>;
    /// The queue folder's items it can build, in order, without the ones in that commit, in the ship or with the other builder
    fn work_at(&mut self, sha: &str) -> Vec<Pick>;
    /// The clone pulled, a fast-forward only
    fn pull(&mut self);
    /// runner/prompt.md
    fn prompt(&mut self) -> String;
    /// runner/prompt-plan.md
    fn plan_prompt(&mut self) -> String;
    /// BUILDING.md's Tests section at `base`
    fn test_rules(&mut self, base: &str) -> String;
    /// The ship of a built commit starts, beside the next build. `title`: its item's as the build started ("": by its
    /// subject); `past`: a VIP item, not held for Bugs
    fn ship(&mut self, sha: &str, title: &str, past: bool);
    /// A built commit that waits for its push (its record in state/shipping-<folder>.json, not pushed): its sha and first
    /// title; none when there is none, or its commit or item is gone
    fn resumable(&mut self) -> Option<(String, String)>;
    fn item_text(&mut self, title: &str) -> String {
        let _ = title;
        String::new()
    }
    /// The item of the commit shipped first, by its shipping record ("" when none)
    fn first_item(&mut self, sha: &str) -> String {
        let _ = sha;
        String::new()
    }
    /// A ship runs and a held commit waits behind it in the record (a VIP ship began over it)
    fn held_behind(&mut self) -> bool;
    /// A commit kept on top of that held one (built on `from`, the held one before its fix: replayed onto it when it is not on it):
    /// the record is for it, with both items. Its sha as kept; "" when it does not replay (the item is built again)
    fn follow(&mut self, sha: &str, from: &str, title: &str) -> String;
    /// That ship waited for: shipped, parked, held, retried, unpushed or else
    fn shipped(&mut self) -> String;
    /// The lane's shipped mark: the sha this runner put on main last
    fn last_shipped(&mut self) -> String;
    /// `sha`'s commits after `from` replayed onto `onto` in the build folder: the new sha, "" when it could not
    fn replay(&mut self, sha: &str, onto: &str, from: &str) -> String;
    /// The item `title` names to parked/<lane>/ with `why`, the queue goes on (`sha`: its build, "-" none)
    fn park(&mut self, sha: &str, why: &str, title: &str) -> bool;
    /// The item back at the top marked "Retry alone"
    fn retry_alone(&mut self, title: &str, why: &str) -> bool;
    /// Where a build writes its item's whole new text (a part built)
    fn part_path(&mut self, item: &str) -> String;
    /// The part file gone: an earlier build's text must not mark this one's ship (done once per item build, never at a review's fix)
    fn drop_part(&mut self, item: &str);
    /// What the build left is stashed, the build folder back at `base`
    fn set_aside(&mut self, base: &str);
    /// What the build folder has uncommitted goes on a branch, said
    fn keep(&mut self);
    /// The item's part files (a fold: 2 or more)
    fn parts(&mut self, item: &str) -> usize;
    /// The Refactor lane's two builders: false when the other builds or ships the item; true takes it
    fn claim(&mut self, item: &str) -> bool;
    /// The first VIP mark's item that is queued and not being shipped
    fn vip_item(&mut self) -> Option<Pick>;
    /// Its build ended with no READY: that item's mark is gone (`name`: its file's)
    fn vip_done(&mut self, name: &str);
    /// True when the picked item's pictures are all there; a missing one gets a wait record and starts the mockup session
    fn picture_ready(&mut self, pick: &Pick) -> bool {
        let _ = pick;
        true
    }
    /// target-sweep on the build folder: "stamp" before a build, "used" after it deletes what it did not use
    fn sweep(&mut self, verb: &str);
    /// The tests runner's recheck: which of `tests` still fail on `sha` in the build folder; none: no test ran
    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>>;
    /// The queue folder takes the item out
    fn drop_item(&mut self, title: &str, why: &str);
    /// The item `title` names to Later with `why` (the queue goes on)
    fn later_item(&mut self, title: &str, why: &str);
    /// The items in the Bugs queue now (the feature runner asks)
    fn bugs_queued(&mut self) -> usize;
    /// That count for the board's heading; 0 takes it away
    fn mark_bugs(&mut self, n: usize);
    /// "" when none
    fn read(&mut self, path: &str) -> String;
    /// A new plan file, state/plans/<lane>-<slug>.md (its folder made)
    fn plan_file(&mut self, slug: &str) -> String;
    /// runner/prompt-review.md
    fn review_prompt(&mut self) -> String;
    /// The Review row for that size, "<model> <effort> <workflows>"
    fn review_on(&mut self, size: &str) -> String;
    /// One Claude session in the clone, for an item of that size
    fn session(&mut self, task: &str, label: &str, size: &str, item: &str, ask: &Ask) -> End;
    /// Returns once a Claude session may start: true; false when its stop came first
    fn ready(&mut self) -> bool;
    /// The lane's builders when this builder's number is over them: it ends after its item
    fn over(&mut self) -> Option<u32> {
        None
    }
    /// This builder's claim gone, as it ends
    fn leave(&mut self) {}
}

/// The build loop
pub struct BuildLoop;

impl BuildLoop {
    /// The loop until it ends; `first`: a built commit to ship first while the next item builds on it ("": none)
    pub fn run(w: &mut dyn BuildWorld, first: &str) -> LoopEnd {
        let code = w.code(); // an idle runner starts again when this changes
        let (mut lock, mut bugs) = (LockGate::default(), BugsLook::default());
        let mut run = Run::new(w, first);
        run.w.dev_tree();
        if !first.is_empty() {
            run.w.say(&format!("shipping {} first (the next item builds on it meanwhile)", short(first)));
            run.w.ship(first, "", false);
        }
        loop {
            match run.pass(&mut lock, &mut bugs, &code) {
                Next::End(end) => return end,
                Next::Nap => Nap::of(run.w, BETWEEN),
                Next::Again => {}
            }
        }
    }
}
