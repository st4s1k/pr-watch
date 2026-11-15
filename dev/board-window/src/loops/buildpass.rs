// One pass of the build loop (build.rs): its stop, the usage gate, the lock on origin, the Bugs wait (the feature runner's), the
// new items and the groom, the first item by the queue rule, "pause here", the waits, then one item from its plan to its
// build (plan.rs) in the lane's build folder. READY ships it beside the next build (buildrun.rs); a session cut off by the
// usage limit or the network is built again on the same base, never parked. The feature runner's look at the Bugs queue is
// here too (it was runner/ts/bugswait.ts; the maintainer, 2026-10-26: "bugs are more important than new features btw", then
// "no release and new feature untill bug queue is empty").
use super::batch::{pick_batch, recheck, retried, BatchItem};
use super::build::BuildWorld;
use super::builditem::{OneItem, Rechecker};
use super::buildrun::{Run, LONGEST_NET_WAIT};
use super::pass::{gate_wait, idle_wait, nap, nap_stop, pause_here, stopped, vip_past_gate, LockGate, LoopEnd, IDLE_WAIT};
use super::plan::{already_built, cannot_check, crate_cycle, plan_and_build};
use super::prompts::idle_words;
use super::tools::Pick;
use crate::session::End;
use crate::ship::short;

/// A look at the Bugs queue each pass: the count, said once when it turns from none to some ("waits: 8 bugs queued"), and once
/// when it goes back to none; the board is told the count each look
#[derive(Default)]
pub struct BugsLook {
    waiting: bool,
    was: usize,
}

impl BugsLook {
    pub fn look(&mut self, w: &mut dyn BuildWorld) -> usize {
        let queued = w.bugs_queued();
        let why = format!("waits: {queued} bugs queued");
        w.mark_bugs(queued);
        if queued > 0 && !self.waiting {
            w.say(&why);
        }
        if queued == 0 && self.waiting {
            w.say("goes on: no bugs queued");
        }
        if queued > 0 || self.was > 0 {
            w.waiting(if queued > 0 { &why } else { "" }); // each look: another wait may have cleared it
        }
        (self.was, self.waiting) = (queued, queued > 0);
        queued
    }
}

/// What a pass came to: the next one at once, after the nap between two items, or the loop's end
pub(super) enum Next {
    Again,
    Nap,
    End(LoopEnd),
}

const STOPPING: Next = Next::End(LoopEnd::Stopping);

impl Run<'_> {
    /// The pass up to its item: none when the pass ended before one (said why), else the VIP mark, the list and the base
    fn pick(&mut self, lock: &mut LockGate, bugs: &mut BugsLook, code: &str) -> Result<(Option<Pick>, Vec<Pick>, String), Next> {
        let agy = self.w.agy_on(); // read once a pass
        if self.w.came() {
            return Err(if self.finish(false) { Next::End(stopped(self.w, "stopped (STOP file)")) } else { STOPPING });
        }
        if let Some(count) = self.w.over() {
            return Err(if self.finish(false) {
                self.w.leave();
                self.w.say(&format!("stopped: the lane's builders went down to {count}; this one ends"));
                Next::End(LoopEnd::Stopped) // the lane's stop is every builder's: no unstop
            } else {
                STOPPING
            });
        }
        let mut vip = self.w.vip_item(); // a VIP mark: past the usage gate and the Bugs wait (your Pause still holds it)
        let shut = !agy && vip.is_none() && !self.w.gate(); // an Antigravity build spends none of the week; a VIP's gate is asked by vip_past_gate
        if shut && self.shipping {
            if !self.finish(false) {
                return Err(STOPPING);
            }
            vip = self.w.vip_item(); // the item shipped hid its own next part: the VIP ask again (2026-11-15, [inflight-stale-3])
        }
        vip_past_gate(self.w, vip.as_ref().map(|vip| vip.title.as_str()), agy);
        if !lock.take(self.w) {
            return Err(self.wait(|w| lock.wait(w))); // another Mac builds: its queue changes too
        }
        if self.w.lane().is_empty() {
            let queued = if vip.is_some() { 0 } else { bugs.look(self.w) }; // the feature runner: no new item and no push while Bugs wait
            self.held = false;
            if queued > 0 {
                return Err(self.wait(|w| nap_stop(w, IDLE_WAIT, &mut |w| w.vip_item().is_some())));
            }
        }
        self.w.fetch();
        if self.shipping && vip.is_none() && self.w.held_behind() && !self.finish(false) {
            return Err(STOPPING); // a VIP ship runs over a held commit: it is waited for, then the held one ships
        }
        if !self.shipping && vip.is_none() {
            if let Some((sha, title)) = self.w.resumable().filter(|(_, title)| self.w.claim(title)) {
                self.w.say(&format!("shipping {} again, checked and waiting for its push", short(&sha))); // a held commit is never built again
                self.w.ship(&sha, &title, false);
                (self.shipping, self.base) = (true, sha);
                self.start.clear();
            }
        }
        if shut && vip.is_none() {
            return Err(self.wait(|w| gate_wait(w, &mut |w| w.vip_item().is_some()))); // a shut gate holds only a new start: a held commit shipped above
        }
        if !self.base.is_empty() && self.start.is_empty() && self.w.on_main(&self.base.clone()) {
            self.base.clear(); // its item shipped: main's list is the one to read
        }
        let from = [std::mem::take(&mut self.start), self.base.clone()].into_iter().find(|sha| !sha.is_empty()).unwrap_or_else(|| self.w.main_head());
        let added = self.w.new_items();
        self.w.groom(&added); // an item added: the groom looks
        let work = self.w.work_at(&from);
        if vip.is_none() && work.is_empty() {
            if !self.finish(false) {
                return Err(STOPPING);
            }
            self.base.clear(); // nothing waits: look again in 5 min, from main
            let lane = self.w.lane();
            return Err(if idle_wait(self.w, idle_words(&lane), code) { Next::End(LoopEnd::Stopped) } else { Next::Again }); // the restart is asked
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
        let Some(pick) = vip.clone().or_else(|| work.first().cloned()) else { return Next::Again };
        if vip.is_none() && self.built.stuck(&pick.text) {
            if !self.finish(false) {
                return STOPPING;
            }
            if self.held {
                return Next::Again; // the last item was held: it is built again
            }
            self.w.say(&format!("no progress on \"{}\" twice: stopping", pick.title)); // by its text: an item built in parts moves
            return STOPPING;
        }
        self.w.pull();
        if pause_here(self.w, &pick.title) {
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
            self.built.again(); // the other builder has it: the next pass picks another
            return self.again_on(from);
        }
        let picked = if self.w.lane() == "testfix" && vip.is_none() { pick_batch(&work) } else { vec![] };
        let (count, head) = (picked.len(), self.w.main_head());
        let batch = recheck(&mut Rechecker(self.w), picked, &head); // the tests runner: items passing on main leave with no session
        if batch.len() < count || (count > 0 && self.w.came()) {
            self.built.again(); // a pass that drops an item is no build try of the first one
            return if self.finish(false) { Next::Again } else { STOPPING };
        }
        self.w.keep();
        self.w.sweep("stamp");
        self.w.say(&format!("start: {}{}", pick.title, if self.shipping { " (while the item before is tested)" } else { "" }));
        self.w.turn(&pick.title);
        let end = plan_and_build(&mut OneItem { w: self.w, pick: &pick, base: &from, batch: &batch }).expect("its build folder is always made clean");
        self.w.sweep("used");
        let cut = end.stopped || end.limited || end.offline || end.login || end.credit;
        let over = end.result.starts_with("WAITING") || !cannot_check(&end.result).is_empty() || !crate_cycle(&end.result).is_empty() || !cut;
        if vip.is_some() && !end.result.starts_with("READY") && over {
            self.w.vip_done(&pick.name); // a build cut off is the same build again: its mark stays; a READY one's goes with its ship
        }
        self.ended(&end, &pick.title, from, &batch, vip.is_some())
    }

    /// What the build's end means for its item: shipped beside, parked, built again, or the runner stops
    fn ended(&mut self, end: &End, item: &str, from: String, batch: &[BatchItem], vip: bool) -> Next {
        let (sha, cannot) = (end.result.split_whitespace().nth(1).unwrap_or(""), cannot_check(&end.result));
        let cycle = crate_cycle(&end.result);
        let could_not = format!("stopping: could not park {item}");
        let lane = self.w.lane();
        if end.result.starts_with("READY") {
            if (batch.len() > 1 && !self.retry_unbuilt(batch, &from, sha)) || !self.ship_ready(sha, item, vip) {
                return STOPPING;
            }
        } else if end.result.starts_with("WAITING") {
            let asked = end.result.split(" · ").skip(1).collect::<Vec<_>>().join(" · ");
            let why = if asked.trim().is_empty() { "no question given" } else { asked.trim() };
            if !self.finish(false) {
                return STOPPING;
            }
            if !self.w.park("-", &format!("waits for the maintainer: {why}"), item) {
                self.w.say(&could_not); // the maintainer's question: the item to parked/<lane>/ with it, the lane goes on
                return STOPPING;
            }
            self.base.clear();
        } else if !cannot.is_empty() {
            if !self.finish(false) || !self.park_it("-", &cannot, item, &could_not) {
                return STOPPING; // no commit, no retry: parked with its words, the lane goes on
            }
        } else if !cycle.is_empty() {
            if !self.finish(false) || !self.park_it("-", &cycle, item, &could_not) {
                return STOPPING; // a crate cycle is the maintainer's to answer: parked with its words, no second session
            }
        } else if already_built(&end.result) && self.shipping {
            self.w.say(&format!("  \"{item}\" is already in the base: not a failure")); // it is being shipped: the next pass picks again
            self.start = from;
        } else if already_built(&end.result) {
            if !self.finish(false) || !self.park_it("-", &end.result, item, &could_not) {
                return STOPPING; // no ship of it runs: it would be picked again every round, so it is parked with the build's words
            }
        } else if end.stopped || end.limited || end.offline || end.login || end.credit {
            return self.cut_off(end, from);
        } else if lane == "refactor" || (lane == "testfix" && batch.first().is_some_and(|first| retried(&first.text))) {
            let whose = if lane == "refactor" { "the build" } else { "built alone too, its build" };
            let mut why = format!("{whose} did not finish: {}", if end.result.is_empty() { "no result line" } else { &end.result });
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
            return STOPPING;
        }
        Next::Nap
    }

    /// A build cut off: nothing is lost, the same item is built again on the same base (its stop: the next pass ends it)
    fn cut_off(&mut self, end: &End, from: String) -> Next {
        if !end.stopped {
            self.w.say(&if end.limited {
                format!("  the account's usage limit: the same item {}", end.limit_wait.again)
            } else if end.credit {
                "  the API credit ran out: the same item again".to_string()
            } else if end.login {
                "  the login failed: the same item again once it works".to_string() // no nap: the login wait holds the start
            } else {
                format!("  the network or the API is down: the same item again in {} min", self.net_wait / 60)
            });
        }
        self.w.set_aside(&from);
        self.start = from;
        self.built.again();
        if !end.stopped {
            nap(self.w, if end.limited { end.limit_wait.seconds } else if end.login { 0 } else { self.net_wait });
            if !end.limited && !end.login {
                self.net_wait = (self.net_wait * 2).min(LONGEST_NET_WAIT);
            }
        }
        Next::Again
    }
}
