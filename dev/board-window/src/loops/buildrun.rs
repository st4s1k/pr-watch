// What the build loop (build.rs) keeps from pass to pass, and what a pass does: the pass up to its item, the item built, what its
// build's end means, the item being shipped waited for, the parks in a row, the replay of a built commit onto a fixed item
// before it, the ship beside the next build.
use super::batch::BatchItem;
use super::bugslook::BugsLook;
use super::build::BuildWorld;
use super::builditem::{OneItem, Rechecker};
use super::endwords::EndWords;
use super::gatewait::GateWait;
use super::nap::Nap;
use super::passworld::{LockGate, LoopEnd, Tries, IDLE_WAIT};
use super::pick::Pick;
use super::plan::PlanBuild;
use super::prompts::On;
use crate::queue::text::title_of_text;
use crate::reader::items::same_title;
use crate::reader::parts::Parts;
use crate::session::End;
use crate::ship::short;

pub const NET_WAIT: u64 = 300; // seconds before the same item again after the network dropped, doubled
pub const LONGEST_NET_WAIT: u64 = 3600; // each time up to an hour
pub const MOST_PARKS: u32 = 2; // items parked in a row before the runner stops

/// One run of the loop: its world and what it keeps from pass to pass
pub(super) struct Run<'a> {
    pub w: &'a mut dyn BuildWorld,
    pub built: Tries,
    pub net_wait: u64,
    pub base: String,  // the item being shipped: the next one builds on it
    pub start: String, // a base not built on yet: the next pass starts on it
    parks: u32,
    pub shipping: bool, // a ship runs beside
    pub shipping_title: String,
    pub parts_left: bool,
    newest: String,
    pub keep_item: String,
    seeded: bool, // the item kept was read once from the queue text (a restart forgets it)
    pub held: bool, // the item shipped last was held for Bugs (its branch is kept)
}

impl<'a> Run<'a> {
    /// A run on that world; `first`: a built commit that ships first ("": none)
    pub fn new(w: &'a mut dyn BuildWorld, first: &str) -> Run<'a> {
        let mut run = Run {
            w,
            built: Tries::default(),
            net_wait: NET_WAIT,
            base: first.to_string(),
            start: String::new(),
            parks: 0,
            shipping: !first.is_empty(),
            shipping_title: String::new(),
            parts_left: false,
            newest: String::new(),
            keep_item: String::new(),
            seeded: false,
            held: false,
        };
        run.first_item(first);
        run
    }

    /// The commit shipped first belongs to an item: its record says which, and whether parts are left
    fn first_item(&mut self, first: &str) {
        let item = if first.is_empty() {
            String::new()
        } else {
            self.w.first_item(first)
        };
        if item.is_empty() {
            return;
        }
        let text = self.w.item_text(&item);
        let (more, newest) = self.parts_of_ship(&item, &text);
        self.shipping_title = item.clone();
        self.parts_left = more;
        self.newest = newest;
        self.keep(&item, more);
    }

    /// `item` is the one kept for the next pass while it has parts left; another item's end leaves the kept one alone
    fn keep(&mut self, item: &str, more: bool) {
        if more {
            self.keep_item = item.to_string();
        } else if same_title(&self.keep_item, item) {
            self.keep_item.clear();
        }
    }

    /// The ship of an item with parts left waited for, before anything is built; nothing is built on it, so a held one is no base
    fn wait_for_parts(&mut self) -> bool {
        let went = self.finish(false);
        self.held = false;
        went
    }

    fn part_text(&mut self, item: &str, text: &str) -> String {
        let path = self.w.part_path(item, Parts::hand(text));
        if path.is_empty() {
            String::new()
        } else {
            self.w.read(&path)
        }
    }

    fn has_parts_left(&mut self, item: &str, text: &str) -> bool {
        Parts::left_by(&self.part_text(item, text), text)
    }

    fn parts_of_ship(&mut self, item: &str, text: &str) -> (bool, String) {
        let part = self.part_text(item, text);
        let newest =
            if same_title(&title_of_text(&part), item) && Parts::hand(&part) > Parts::hand(text) {
                part.clone()
            } else {
                String::new()
            };
        (Parts::left_by(&part, text), newest)
    }

    fn drop_next(&mut self, built: &str, item: &str, text: &str, why: &str) {
        if !built.is_empty() {
            self.w.say(&format!("  {} dropped: {why}", short(built)));
        }
        self.w.drop_part(item, Parts::hand(text));
        self.built.again();
    }

    fn forget_next(&mut self, built: &str, item: &str, text: &str, why: &str) {
        self.drop_next(built, item, text, why);
        self.base.clear();
        self.start.clear();
        self.keep_item.clear();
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
        self.parts_left = false;
        self.newest.clear();
        self.shipping_title.clear();
        match shipped.as_str() {
            "shipped" => {
                self.parks = 0;
                if !on_it {
                    self.base.clear();
                    self.start.clear();
                }
            }
            "held" => {
                self.held = true; // not pushed, not parked: no count; shipped again from its record once Bugs are empty
                self.built.again();
                self.base.clear();
                self.start.clear(); // a base with the held item in it is no base
                self.keep_item.clear();
            }
            "parked" => {
                if !on_it {
                    self.base.clear(); // its commit is not on main: no base for an item not built yet
                    self.start.clear();
                }
                self.keep_item.clear();
                return self.parked();
            }
            "retried" => {} // back at the top to be built alone: no count toward MOST_PARKS
            other => {
                let why = if other == "unpushed" {
                    "the push could not land"
                } else {
                    "the item being tested failed"
                };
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
        self.keep_item.clear();
        true
    }

    /// A batch item its build made no commit for goes back to the top, built alone next; no count toward MOST_PARKS
    pub fn retry_unbuilt(&mut self, batch: &[BatchItem], from: &str, to: &str) -> bool {
        let made = self.w.subjects(from, to);
        let none: Vec<&BatchItem> = batch
            .iter()
            .filter(|item| !made.iter().any(|subject| same_title(subject, &item.title)))
            .collect();
        if !none.is_empty() && !self.finish(true) {
            return false;
        }
        for item in none {
            self.w
                .retry_alone(&item.title, "its batch build made no commit for it");
        }
        true
    }

    /// A built commit, shipped beside the next build; false: the runner stops
    pub fn ship_ready(&mut self, built: &str, item: &str, text: &str, vip: bool) -> bool {
        let before = self.base.clone(); // the commit this one was built on
        let (same, parks) = (
            self.shipping && same_title(&self.shipping_title, item),
            self.parks,
        );
        if !self.finish(true) {
            return false;
        }
        if same && self.parks > parks {
            self.forget_next(built, item, text, "the part before it was parked");
            return true;
        }
        if self.held {
            if same && self.w.item_text(item).is_empty() {
                self.held = false;
                self.forget_next(built, item, text, "the part before it was parked by hand");
                return true;
            }
            self.held = false; // the item before it waits for Bugs: this one, built on it, waits too
            let kept = if vip {
                built.to_string()
            } else {
                self.w.follow(built, &before, item)
            }; // its record is for it now: shipped once, both items done
            if kept.is_empty() {
                self.w.say(&format!(
                    "  {} dropped: it does not rebase onto the held item, built again",
                    short(built)
                ));
                return true;
            }
            self.w.say(&format!(
                "  {} kept, not shipped: the item before it waits for the Bugs queue",
                short(built)
            ));
            return true;
        }
        let mut sha = built.to_string();
        let shipped = self.w.last_shipped();
        if !self.base.is_empty() && shipped != self.base {
            let moved = self.w.replay(&sha, &shipped, &self.base.clone()); // the item before got a fix, or was replayed over a release
            if moved.is_empty() && same {
                self.drop_next(
                    built,
                    item,
                    text,
                    "it does not replay onto the fixed part, built again",
                );
                self.base = shipped;
                self.start.clear();
                return true;
            }
            if moved.is_empty() {
                let cannot = format!(
                    "stopping: {} does not rebase onto the fixed item before",
                    short(&sha)
                );
                return self.park_it(
                    &sha,
                    "it does not rebase onto main after the item before it was fixed or parked",
                    item,
                    &cannot,
                );
            }
            sha = moved;
        }
        let (more, newest) = self.parts_of_ship(item, text);
        self.w.ship(&sha, item, vip);
        self.shipping = true;
        self.shipping_title = item.to_string();
        self.parts_left = more;
        self.newest = newest;
        self.keep(item, more);
        self.base = sha;
        self.net_wait = NET_WAIT;
        true
    }

    /// The pass up to its item: none when the pass ended before one (said why), else the VIP mark, the list and the base
    fn pick(
        &mut self,
        lock: &mut LockGate,
        bugs: &mut BugsLook,
        code: &str,
    ) -> Result<(Option<Pick>, Vec<Pick>, String), Next> {
        let off = self.w.off_subscription(); // read once a pass
        if self.w.came() {
            return Err(if self.finish(false) {
                Next::End(LoopEnd::stopped(self.w, "stopped (STOP file)"))
            } else {
                STOPPING
            });
        }
        if let Some(count) = self.w.over() {
            return Err(if self.finish(false) {
                self.w.leave();
                self.w.say(&format!(
                    "stopped: the lane's builders went down to {count}; this one ends"
                ));
                Next::End(LoopEnd::Stopped) // the lane's stop is every builder's: no unstop
            } else {
                STOPPING
            });
        }
        if self.w.code() != code {
            if !self.finish(false) {
                return Err(STOPPING); // the item in flight ships first
            }
            if Nap::new_code(self.w, code) {
                return Err(Next::End(LoopEnd::Stopped)); // a busy queue (VIP parts) never reaches the idle look
            }
        }
        if self.shipping && self.parts_left && self.newest.is_empty() && !self.wait_for_parts() {
            return Err(STOPPING);
        }
        let mut vip = self.w.vip_item(); // a VIP mark: past the Bugs wait (your Pause and the usage gate still hold it)
        if self.shipping
            && vip.as_ref().is_some_and(|v| {
                self.shipping_title.is_empty() && self.has_parts_left(&v.title, &v.text)
            })
        {
            if !self.wait_for_parts() {
                return Err(STOPPING);
            }
            vip = self.w.vip_item();
        }
        let shut = !off && !self.w.gate(); // a build off the subscription spends none of the Claude week
        if shut && self.shipping && !self.finish(false) {
            return Err(STOPPING);
        }
        if !lock.take(self.w) {
            return Err(self.wait(|w| lock.wait(w))); // another Mac builds: its queue changes too
        }
        if self.w.lane().is_empty() {
            let queued = if vip.is_some() { 0 } else { bugs.look(self.w) }; // the feature runner: no new item and no push while Bugs wait
            self.held = false;
            if queued > 0 {
                return Err(self.wait(|w| Nap::stop(w, IDLE_WAIT, &mut |w| w.vip_item().is_some())));
            }
        }
        self.w.fetch();
        if self.shipping && vip.is_none() && self.w.held_behind() && !self.finish(false) {
            return Err(STOPPING); // a VIP ship runs over a held commit: it is waited for, then the held one ships
        }
        if !self.shipping && vip.is_none() {
            if let Some((sha, title)) = self.w.resumable().filter(|(_, title)| self.w.claim(title))
            {
                let text = self.w.item_text(&title);
                let more = self.has_parts_left(&title, &text);
                self.w.say(&format!(
                    "shipping {} again, checked and waiting for its push",
                    short(&sha)
                )); // a held commit is never built again
                self.w.ship(&sha, &title, false);
                (self.shipping, self.shipping_title, self.base) = (true, title.clone(), sha);
                self.parts_left = more;
                self.keep(&title, more);
                self.start.clear();
                if more && !shut {
                    if !self.wait_for_parts() {
                        return Err(STOPPING);
                    }
                    return Err(Next::Again);
                }
            }
        }
        if shut {
            return Err(self.wait(|w| GateWait::run(w))); // a shut gate holds only a new start: a held commit shipped above
        }
        if !self.base.is_empty() && self.start.is_empty() && self.w.on_main(&self.base.clone()) {
            self.base.clear(); // its item shipped: main's list is the one to read
        }
        let from = [std::mem::take(&mut self.start), self.base.clone()]
            .into_iter()
            .find(|sha| !sha.is_empty())
            .unwrap_or_else(|| self.w.main_head());
        let added = self.w.new_items();
        self.w.groom(&added); // an item added: the groom looks
        let mut work = self.w.work_at(&from);
        if self.shipping && !self.newest.is_empty() {
            let (title, newest) = (self.shipping_title.clone(), self.newest.clone());
            for pick in vip
                .iter_mut()
                .chain(work.iter_mut())
                .filter(|p| same_title(&p.title, &title))
            {
                pick.text = newest.clone();
            }
        }
        if !std::mem::replace(&mut self.seeded, true) && self.keep_item.is_empty() && vip.is_none()
        {
            self.keep_item = work
                .iter()
                .find(|p| Parts::half_built(&p.text))
                .map_or(String::new(), |p| p.title.clone()); // a restart forgot it: the queue text says
        }
        if vip.is_none() && work.is_empty() {
            if !self.finish(false) {
                return Err(STOPPING);
            }
            self.base.clear(); // nothing waits: look again in 5 min, from main
            let lane = self.w.lane();
            return Err(if Nap::idle(self.w, On::idle_words(&lane), code) {
                Next::End(LoopEnd::Stopped)
            } else {
                Next::Again
            }); // the restart is asked
        }
        self.w.set_idle(false);
        Ok((vip, work, from))
    }

    /// The item being shipped waited for, then `wait`: the next pass, or stopping
    fn wait(&mut self, wait: impl FnOnce(&mut dyn BuildWorld)) -> Next {
        if !self.finish(false) {
            return STOPPING;
        }
        wait(self.w);
        Next::Again
    }

    /// The next pass starts on `from` again
    fn again_on(&mut self, from: String) -> Next {
        self.start = from;
        Next::Again
    }

    /// One pass: the item picked, built, and what its build came to
    pub fn pass(&mut self, lock: &mut LockGate, bugs: &mut BugsLook, code: &str) -> Next {
        let (vip, work, from) = match self.pick(lock, bugs, code) {
            Ok(picked) => picked,
            Err(next) => return next,
        };
        let kept = (!self.keep_item.is_empty())
            .then(|| {
                work.iter()
                    .find(|p| same_title(&p.title, &self.keep_item))
                    .cloned()
            })
            .flatten();
        if vip.is_none() && kept.is_none() {
            self.keep_item.clear();
        }
        let Some(pick) = vip.clone().or(kept).or_else(|| work.first().cloned()) else {
            return Next::Again;
        };
        if vip.is_none() && self.built.stuck(&pick.text) {
            if !self.finish(false) {
                return STOPPING;
            }
            if self.held {
                return Next::Again; // the last item was held: it is built again
            }
            self.w.say(&format!(
                "no progress on \"{}\" twice: stopping",
                pick.title
            )); // by its text: an item built in parts moves
            return STOPPING;
        }
        self.w.pull();
        if Nap::pause_here(self.w, &pick.title) {
            self.built.again(); // its "pause here": it waits there, a look is no build try
            return self.again_on(from);
        }
        if !self.w.ready() {
            return self.again_on(from); // paused, or the health check red: its stop ends it
        }
        if self.w.vip_item().map(|now| now.name) != vip.as_ref().map(|vip| vip.name.clone()) {
            return self.again_on(from); // a mark came (or went) during the wait: pick again, VIPs first
        }
        if !self.w.claim(&pick.title) {
            if same_title(&pick.title, &self.keep_item) {
                self.keep_item.clear();
            }
            self.built.again(); // the other builder has it: the next pass picks another
            return self.again_on(from);
        }
        if !self.w.picture_ready(&pick) {
            if same_title(&pick.title, &self.keep_item) {
                self.keep_item.clear();
            }
            self.built.again(); // a missing picture holds it: the mockup session runs, the next pass takes the next item
            return self.again_on(from);
        }
        let picked = if self.w.lane() == "testfix" && vip.is_none() {
            BatchItem::pick(&work)
        } else {
            vec![]
        };
        let (count, head) = (picked.len(), self.w.main_head());
        let batch = BatchItem::recheck(&mut Rechecker(self.w), picked, &head); // the tests runner: items passing on main leave with no session
        if batch.len() < count || (count > 0 && self.w.came()) {
            self.built.again(); // a pass that drops an item is no build try of the first one
            return if self.finish(false) {
                Next::Again
            } else {
                STOPPING
            };
        }
        self.w.keep();
        self.w.sweep("stamp");
        self.w.say(&format!(
            "start: {}{}",
            pick.title,
            if self.shipping {
                " (while the item before is tested)"
            } else {
                ""
            }
        ));
        self.w.turn(&pick.title);
        let end = PlanBuild::run(&mut OneItem {
            w: self.w,
            pick: &pick,
            base: &from,
            batch: &batch,
        })
        .expect("its build folder is always made clean");
        self.w.sweep("used");
        let cut = end.stopped || end.limited || end.offline || end.login || end.credit;
        let over = end.result.starts_with("WAITING")
            || !EndWords(&end.result).cannot_check().is_empty()
            || !EndWords(&end.result).crate_cycle().is_empty()
            || !cut;
        if vip.is_some() && !end.result.starts_with("READY") && over {
            self.w.vip_done(&pick.name); // a build cut off is the same build again: its mark stays; a READY one's goes with its ship
        }
        self.ended(&end, &pick, from, &batch, vip.is_some())
    }

    /// What the build's end means for its item: shipped beside, parked, built again, or the runner stops
    fn ended(
        &mut self,
        end: &End,
        pick: &Pick,
        from: String,
        batch: &[BatchItem],
        vip: bool,
    ) -> Next {
        let item = pick.title.as_str();
        let (sha, cannot) = (
            end.result.split_whitespace().nth(1).unwrap_or(""),
            EndWords(&end.result).cannot_check(),
        );
        let cycle = EndWords(&end.result).crate_cycle();
        let could_not = format!("stopping: could not park {item}");
        let lane = self.w.lane();
        if let Some(next) = self.end_in_checks(end, pick) {
            return next;
        }
        if end.result.starts_with("READY") {
            if (batch.len() > 1 && !self.retry_unbuilt(batch, &from, sha))
                || !self.ship_ready(sha, item, &pick.text, vip)
            {
                return STOPPING;
            }
        } else if end.result.starts_with("WAITING") {
            let asked = end
                .result
                .split(" · ")
                .skip(1)
                .collect::<Vec<_>>()
                .join(" · ");
            let why = if asked.trim().is_empty() {
                "no question given"
            } else {
                asked.trim()
            };
            if !self.finish(false) {
                return STOPPING;
            }
            if !self
                .w
                .park("-", &format!("waits for the maintainer: {why}"), item)
            {
                self.w.say(&could_not); // the maintainer's question: the item to parked/<lane>/ with it, the lane goes on
                return STOPPING;
            }
            self.base.clear();
            self.keep_item.clear();
        } else if !cannot.is_empty() {
            if !self.finish(false) || !self.park_it("-", &cannot, item, &could_not) {
                return STOPPING; // no commit, no retry: parked with its words, the lane goes on
            }
        } else if !cycle.is_empty() {
            if !self.finish(false) || !self.park_it("-", &cycle, item, &could_not) {
                return STOPPING; // a crate cycle is the maintainer's to answer: parked with its words, no second session
            }
        } else if !EndWords(&end.result).no_flake().is_empty() {
            if !self.finish(false) {
                return STOPPING;
            }
            self.no_flake(item, &from, &EndWords(&end.result).no_flake()); // not a park: no count toward MOST_PARKS
            self.base.clear();
            self.keep_item.clear();
        } else if EndWords(&end.result).already_built() && self.shipping {
            self.w.say(&format!(
                "  \"{item}\" is already in the base: not a failure"
            )); // it is being shipped: the next pass picks again
            self.newest.clear();
            self.start = from;
            if !(self.parts_left && same_title(&self.shipping_title, item)) {
                self.keep_item.clear();
            }
        } else if EndWords(&end.result).already_built() && lane == "tests" {
            if !self.finish(false) {
                return STOPPING;
            }
            self.w
                .drop_item(item, &format!("already green at base: {}", end.result));
            self.base.clear();
            self.keep_item.clear();
        } else if EndWords(&end.result).already_built() {
            if !self.finish(false) || !self.park_it("-", &end.result, item, &could_not) {
                return STOPPING; // no ship of it runs: it would be picked again every round, so it is parked with the build's words
            }
        } else if end.stopped || end.limited || end.offline || end.login || end.credit {
            if end.stopped {
                self.keep_item.clear();
            }
            return self.cut_off(end, from);
        } else if lane == "refactor"
            || (lane == "testfix"
                && batch
                    .first()
                    .is_some_and(|first| BatchItem::retried(&first.text)))
        {
            let whose = if lane == "refactor" {
                "the build"
            } else {
                "built alone too, its build"
            };
            let mut why = format!(
                "{whose} did not finish: {}",
                if end.result.is_empty() {
                    "no result line"
                } else {
                    &end.result
                }
            );
            if lane == "testfix" && !end.answer.is_empty() {
                why = format!("{why}; log {}", end.answer); // the red suite's topic names it
            }
            if !self.finish(false) || !self.park_it("-", &why, item, &could_not) {
                return STOPPING; // refactor: a miss parks it; testfix: built alone too, the second miss parks it
            }
        } else {
            if self.finish(false) {
                self.w.say("stopping: the build session did not finish");
            }
            self.keep_item.clear();
            return STOPPING;
        }
        Next::Nap
    }

    fn end_in_checks(&mut self, end: &End, pick: &Pick) -> Option<Next> {
        let item = pick.title.as_str();
        let words = EndWords(&end.result);
        if end.result.starts_with("READY")
            || words.already_built()
            || !self.shipping
            || !same_title(&self.shipping_title, item)
        {
            return None;
        }
        let cut = end.stopped || end.limited || end.offline || end.login || end.credit;
        let parks = self.parks;
        if !cut && !self.finish(false) {
            return Some(STOPPING);
        }
        let queued = !self.w.item_text(item).is_empty();
        if self.held && !cut && self.parks == parks && queued {
            self.held = false;
            self.forget_next("", item, &pick.text, "");
            return Some(Next::Nap);
        }
        if self.parks == parks && queued {
            return None;
        }
        if cut && !self.finish(false) {
            return Some(STOPPING);
        }
        self.held = false;
        self.forget_next("", item, &pick.text, "");
        self.w.say(&format!(
            "  \"{item}\" was parked while its next part built: that part is dropped"
        ));
        Some(Next::Nap)
    }

    /// A tests build found no flake: the item and every other queued flaky item of its run go to Later with the build's proof
    fn no_flake(&mut self, item: &str, from: &str, proof: &str) {
        let why = format!("no flake: {}", proof.trim());
        let queued = self.w.work_at(from);
        let run = queued
            .iter()
            .find(|pick| same_title(&pick.title, item))
            .map_or("", |pick| BatchItem::run_of(&pick.text))
            .to_string();
        let same: Vec<String> = queued
            .into_iter()
            .filter(|pick| {
                !run.is_empty()
                    && BatchItem::run_of(&pick.text) == run
                    && !same_title(&pick.title, item)
            })
            .map(|pick| pick.title)
            .collect();
        self.w.later_item(item, &why);
        for title in &same {
            self.w.later_item(title, &why);
        }
        self.w.say(&format!(
            "  \"{item}\": {why}; {} more of its run to Later",
            same.len()
        ));
    }

    /// A build cut off: nothing is lost, the same item is built again on the same base (its stop: the next pass ends it)
    fn cut_off(&mut self, end: &End, from: String) -> Next {
        if !end.stopped {
            self.w.say(&if end.limited {
                format!(
                    "  the account's usage limit: the same item {}",
                    end.limit_wait.again
                )
            } else if end.credit {
                "  the API credit ran out: the same item again".to_string()
            } else if end.login {
                "  the login failed: the same item again once it works".to_string()
            // no nap: the login wait holds the start
            } else {
                format!(
                    "  the network or the API is down: the same item again in {} min",
                    self.net_wait / 60
                )
            });
        }
        self.w.set_aside(&from);
        self.start = from;
        self.built.again();
        if !end.stopped {
            Nap::of(
                self.w,
                if end.limited {
                    end.limit_wait.seconds
                } else if end.login {
                    0
                } else {
                    self.net_wait
                },
            );
            if !end.limited && !end.login {
                self.net_wait = (self.net_wait * 2).min(LONGEST_NET_WAIT);
            }
        }
        Next::Again
    }
}

/// What a pass came to: the next one at once, after the nap between two items, or the loop's end
pub(super) enum Next {
    Again,
    Nap,
    End(LoopEnd),
}

const STOPPING: Next = Next::End(LoopEnd::Stopping);
