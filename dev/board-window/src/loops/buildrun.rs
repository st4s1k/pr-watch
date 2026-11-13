// What the build loop (build.rs) keeps from pass to pass, and the half of it that ends an item: the item being shipped waited
// for, the parks in a row, the replay of a built commit onto a fixed item before it, the ship beside the next build.
use super::batch::BatchItem;
use super::build::BuildWorld;
use super::pass::Tries;
use crate::reader::items::same_title;
use crate::ship::short;

pub const NET_WAIT: u64 = 300; // seconds before the same item again after the network dropped, doubled
pub const LONGEST_NET_WAIT: u64 = 3600; // each time up to an hour
pub const MOST_PARKS: u32 = 2; // items parked in a row before the runner stops

/// One run of the loop: its world and what it keeps from pass to pass
pub(super) struct Run<'a> {
    pub w: &'a mut dyn BuildWorld,
    pub built: Tries,
    pub net_wait: u64,
    pub base: String,   // the item being shipped: the next one builds on it
    pub start: String,  // a base not built on yet: the next pass starts on it
    parks: u32,
    pub shipping: bool, // a ship runs beside
    pub held: bool,     // the item shipped last was held for Bugs (its branch is kept)
}

impl<'a> Run<'a> {
    /// A run on that world; `first`: a built commit that ships first ("": none)
    pub fn new(w: &'a mut dyn BuildWorld, first: &str) -> Run<'a> {
        Run { w, built: Tries::default(), net_wait: NET_WAIT, base: first.to_string(), start: String::new(), parks: 0, shipping: !first.is_empty(), held: false }
    }

    /// One more park; false when two in a row: something larger is wrong
    fn parked(&mut self) -> bool {
        self.parks += 1;
        if self.parks < MOST_PARKS {
            return true;
        }
        self.w.say("stopping: two items parked in a row");
        false
    }

    /// The item being shipped, waited for; false: the runner stops. `on_it`: the next item is built on it already
    pub fn finish(&mut self, on_it: bool) -> bool {
        if !self.shipping {
            return true;
        }
        let shipped = self.w.shipped();
        self.shipping = false;
        match shipped.as_str() {
            "shipped" => self.parks = 0,
            "held" => {
                self.held = true; // not pushed, not parked: no count; shipped again from its record once Bugs are empty
                self.built.again();
                self.base.clear();
                self.start.clear(); // a base with the held item in it is no base
            }
            "parked" => {
                if !on_it {
                    self.base.clear(); // its commit is not on main: no base for an item not built yet
                    self.start.clear();
                }
                return self.parked();
            }
            "retried" => {} // back at the top to be built alone: no count toward MOST_PARKS
            other => {
                let why = if other == "unpushed" { "the push could not land" } else { "the item being tested failed" };
                self.w.say(&format!("stopping: {why}"));
                return false;
            }
        }
        true
    }

    /// The item parked, counted; false: the runner stops (`cannot`: said when the park failed)
    pub fn park_it(&mut self, sha: &str, why: &str, item: &str, cannot: &str) -> bool {
        if !self.w.park(sha, why, item) {
            self.w.say(cannot);
            return false;
        }
        if !self.parked() {
            return false;
        }
        self.base.clear();
        true
    }

    /// A batch item its build made no commit for goes back to the top, built alone next; no count toward MOST_PARKS
    pub fn retry_unbuilt(&mut self, batch: &[BatchItem], from: &str, to: &str) -> bool {
        let made = self.w.subjects(from, to);
        let none: Vec<&BatchItem> = batch.iter().filter(|item| !made.iter().any(|subject| same_title(subject, &item.title))).collect();
        if !none.is_empty() && !self.finish(false) {
            return false;
        }
        for item in none {
            self.w.retry_alone(&item.title, "its batch build made no commit for it");
        }
        true
    }

    /// A built commit, shipped beside the next build; false: the runner stops
    pub fn ship_ready(&mut self, built: &str, item: &str, vip: bool) -> bool {
        let before = self.base.clone(); // the commit this one was built on
        if !self.finish(true) {
            return false;
        }
        if self.held {
            self.held = false; // the item before it waits for Bugs: this one, built on it, waits too
            let kept = if vip { built.to_string() } else { self.w.follow(built, &before, item) }; // its record is for it now: shipped once, both items done
            if kept.is_empty() {
                self.w.say(&format!("  {} dropped: it does not rebase onto the held item, built again", short(built)));
                return true;
            }
            self.w.say(&format!("  {} kept, not shipped: the item before it waits for the Bugs queue", short(built)));
            return true;
        }
        let mut sha = built.to_string();
        let shipped = self.w.last_shipped();
        if !self.base.is_empty() && shipped != self.base {
            let moved = self.w.replay(&sha, &shipped, &self.base.clone()); // the item before got a fix, or was replayed over a release
            if moved.is_empty() {
                let cannot = format!("stopping: {} does not rebase onto the fixed item before", short(&sha));
                return self.park_it(&sha, "it does not rebase onto main after the item before it was fixed or parked", item, &cannot);
            }
            sha = moved;
        }
        self.w.ship(&sha, item, vip);
        self.shipping = true;
        self.base = sha;
        self.net_wait = NET_WAIT;
        true
    }
}
