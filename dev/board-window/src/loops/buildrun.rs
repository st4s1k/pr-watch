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

pub const NET_WAIT: u64 = 300;
pub const LONGEST_NET_WAIT: u64 = 3600;
pub const MOST_PARKS: u32 = 2;

struct BatchFlags {
    parts_left: bool,
    seeded: bool,
}

pub(super) struct Run<'a> {
    pub w: &'a mut dyn BuildWorld,
    pub built: Tries,
    pub net_wait: u64,
    pub base: String,
    pub start: String,
    parks: u32,
    pub shipping: bool,
    pub shipping_title: String,
    batch: BatchFlags,
    newest: String,
    pub keep_item: String,
    pub held: bool,
}

impl<'a> Run<'a> {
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
            batch: BatchFlags {
                parts_left: false,
                seeded: false,
            },
            newest: String::new(),
            keep_item: String::new(),
            held: false,
        };
        run.first_item(first);
        run
    }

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
        self.shipping_title.clone_from(&item);
        self.batch.parts_left = more;
        self.newest = newest;
        self.keep(&item, more);
    }

    fn keep(&mut self, item: &str, more: bool) {
        if more {
            self.keep_item = item.to_string();
        } else if same_title(&self.keep_item, item) {
            self.keep_item.clear();
        }
    }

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

    fn parked(&mut self) -> bool {
        self.parks += 1;
        if self.parks < MOST_PARKS {
            return true;
        }
        self.w.say("stopping: two items parked in a row");
        false
    }

    pub fn finish(&mut self, on_it: bool) -> bool {
        if !self.shipping {
            return true;
        }
        let shipped = self.w.shipped();
        self.shipping = false;
        self.batch.parts_left = false;
        self.newest.clear();
        self.shipping_title.clear();
        match shipped.as_str() {
            "shipped" => {
                self.parks = 0;
                if let Some(line) = self.w.cloud_compare() {
                    self.w.say(&line);
                }
                if !on_it {
                    self.base.clear();
                    self.start.clear();
                }
            }
            "held" => {
                self.held = true;
                self.built.again();
                self.base.clear();
                self.start.clear();
                self.keep_item.clear();
            }
            "parked" => {
                if !on_it {
                    self.base.clear();
                    self.start.clear();
                }
                self.keep_item.clear();
                return self.parked();
            }
            "retried" => {}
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

    pub fn ship_ready(&mut self, built: &str, item: &str, text: &str, lifted: bool) -> bool {
        let before = self.base.clone();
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
            self.held = false;
            let kept = if lifted {
                built.to_string()
            } else {
                self.w.follow(built, &before, item)
            };
            if kept.is_empty() {
                self.w.say(&format!(
                    "  {} dropped: it does not rebase onto the held item, built again",
                    short(built)
                ));
                return true;
            }
            self.w.say(&format!(
                "  {} kept, not shipped: the item before it waits for the App bugs queue",
                short(built)
            ));
            return true;
        }
        let mut sha = built.to_string();
        let shipped = self.w.last_shipped();
        if !self.base.is_empty() && shipped != self.base {
            let moved = self.w.replay(&sha, &shipped, &self.base.clone());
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
        self.w.ship(&sha, item, lifted);
        self.shipping = true;
        self.shipping_title = item.to_string();
        self.batch.parts_left = more;
        self.newest = newest;
        self.keep(item, more);
        self.base = sha;
        self.net_wait = NET_WAIT;
        true
    }

    fn pick(
        &mut self,
        lock: &mut LockGate,
        bugs: &mut BugsLook,
        code: &str,
    ) -> Result<(Option<Pick>, Vec<Pick>, String), Next> {
        let off = self.w.off_subscription();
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
                    "stopped: the lane's workers went down to {count}; this one ends"
                ));
                Next::End(LoopEnd::Stopped)
            } else {
                STOPPING
            });
        }
        if self.w.code() != code {
            if !self.finish(false) {
                return Err(STOPPING);
            }
            if Nap::new_code(self.w, code) {
                return Err(Next::End(LoopEnd::Stopped));
            }
        }
        if self.shipping
            && self.batch.parts_left
            && self.newest.is_empty()
            && !self.wait_for_parts()
        {
            return Err(STOPPING);
        }
        let mut lifted = self.w.first_lifted();
        if self.shipping
            && lifted.as_ref().is_some_and(|v| {
                self.shipping_title.is_empty() && self.has_parts_left(&v.title, &v.text)
            })
        {
            if !self.wait_for_parts() {
                return Err(STOPPING);
            }
            lifted = self.w.first_lifted();
        }
        let shut = !off && GateWait::shut(self.w, lifted.as_ref());
        if shut && self.shipping && !self.finish(false) {
            return Err(STOPPING);
        }
        if !lock.take(self.w) {
            return Err(self.wait(|w| lock.wait(w)));
        }
        if self.w.lane().is_empty() {
            let queued = if lifted.is_some() {
                self.w.mark_bugs(0);
                0
            } else {
                bugs.look(self.w)
            };
            self.held = false;
            if queued > 0 {
                return Err(
                    self.wait(|w| Nap::stop(w, IDLE_WAIT, &mut |w| w.first_lifted().is_some()))
                );
            }
        }
        self.w.fetch();
        if self.shipping && lifted.is_none() && self.w.held_behind() && !self.finish(false) {
            return Err(STOPPING);
        }
        if !self.shipping && lifted.is_none() {
            if let Some((sha, title)) = self.w.resumable().filter(|(_, title)| self.w.claim(title))
            {
                let text = self.w.item_text(&title);
                let more = self.has_parts_left(&title, &text);
                self.w.say(&format!(
                    "shipping {} again, checked and waiting for its push",
                    short(&sha)
                ));
                self.w.ship(&sha, &title, false);
                (self.shipping, self.shipping_title, self.base) = (true, title.clone(), sha);
                self.batch.parts_left = more;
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
            return Err(self.wait(|w| GateWait::run(w)));
        }
        if !self.base.is_empty() && self.start.is_empty() && self.w.on_main(&self.base.clone()) {
            self.base.clear();
        }
        let from = [std::mem::take(&mut self.start), self.base.clone()]
            .into_iter()
            .find(|sha| !sha.is_empty())
            .unwrap_or_else(|| self.w.main_head());
        let added = self.w.new_items();
        self.w.groom(&added);
        let mut work = self.w.work_at(&from);
        if self.shipping && !self.newest.is_empty() {
            let (title, newest) = (self.shipping_title.clone(), self.newest.clone());
            for pick in lifted
                .iter_mut()
                .chain(work.iter_mut())
                .filter(|p| same_title(&p.title, &title))
            {
                pick.text.clone_from(&newest);
            }
        }
        if !std::mem::replace(&mut self.batch.seeded, true)
            && self.keep_item.is_empty()
            && lifted.is_none()
        {
            self.keep_item = work
                .iter()
                .find(|p| Parts::half_built(&p.text))
                .map_or(String::new(), |p| p.title.clone());
        }
        if lifted.is_none() && work.is_empty() {
            if !self.finish(false) {
                return Err(STOPPING);
            }
            self.base.clear();
            let lane = self.w.lane();
            return Err(if Nap::idle(self.w, On::idle_words(&lane), code) {
                Next::End(LoopEnd::Stopped)
            } else {
                Next::Again
            });
        }
        self.w.set_idle(false);
        Ok((lifted, work, from))
    }

    fn wait(&mut self, wait: impl FnOnce(&mut dyn BuildWorld)) -> Next {
        if !self.finish(false) {
            return STOPPING;
        }
        wait(self.w);
        Next::Again
    }

    fn again_on(&mut self, from: String) -> Next {
        self.start = from;
        Next::Again
    }

    pub fn pass(&mut self, lock: &mut LockGate, bugs: &mut BugsLook, code: &str) -> Next {
        let (lifted, work, from) = match self.pick(lock, bugs, code) {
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
        if lifted.is_none() && kept.is_none() {
            self.keep_item.clear();
        }
        let ahead = match (lifted.clone(), kept) {
            (Some(lifted), Some(kept)) if kept.level >= lifted.level => Some(kept),
            (lifted, kept) => lifted.or(kept),
        };
        let Some(pick) = ahead.or_else(|| work.first().cloned()) else {
            return Next::Again;
        };
        if lifted.is_none() && self.built.stuck(&pick.text) {
            if !self.finish(false) {
                return STOPPING;
            }
            if self.held {
                return Next::Again;
            }
            self.w.say(&format!(
                "no progress on \"{}\" twice: stopping",
                pick.title
            ));
            return STOPPING;
        }
        self.w.pull();
        if Nap::pause_here(self.w, &pick) {
            self.built.again();
            return self.again_on(from);
        }
        if !self.w.ready() {
            return self.again_on(from);
        }
        if self.w.first_lifted().map(|now| now.name) != lifted.as_ref().map(|p| p.name.clone()) {
            return self.again_on(from);
        }
        if !self.w.claim(&pick.title) {
            if same_title(&pick.title, &self.keep_item) {
                self.keep_item.clear();
            }
            self.built.again();
            return self.again_on(from);
        }
        if !self.w.picture_ready(&pick) {
            if same_title(&pick.title, &self.keep_item) {
                self.keep_item.clear();
            }
            self.built.again();
            return self.again_on(from);
        }
        let picked = if self.w.lane() == "testfix" && lifted.is_none() {
            BatchItem::pick(&work)
        } else {
            vec![]
        };
        let (count, head) = (picked.len(), self.w.main_head());
        let batch = BatchItem::recheck(&mut Rechecker(self.w), picked, &head);
        if batch.len() < count || (count > 0 && self.w.came()) {
            self.built.again();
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
        let Some(end) = PlanBuild::run(&mut OneItem {
            w: self.w,
            pick: &pick,
            base: &from,
            batch: &batch,
        }) else {
            return Next::Again;
        };
        self.w.sweep("used");
        self.ended(&end, &pick, from, &batch, lifted.is_some())
    }

    fn ended(
        &mut self,
        end: &End,
        pick: &Pick,
        from: String,
        batch: &[BatchItem],
        lifted: bool,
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
        if end.stopped || end.cut_off() {
            if end.stopped {
                self.keep_item.clear();
            }
            return self.cut_off(end, from);
        }
        if end.result.starts_with("READY") {
            if !self.w.is_commit(sha) {
                self.w.say(&format!(
                    "  \"{item}\": the READY word {sha} is not a commit: nothing shipped, built again"
                ));
                return self.again_on(from);
            }
            if (batch.len() > 1 && !self.retry_unbuilt(batch, &from, sha))
                || !self.ship_ready(sha, item, &pick.text, lifted)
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
                self.w.say(&could_not);
                return STOPPING;
            }
            self.base.clear();
            self.keep_item.clear();
        } else if !cannot.is_empty() {
            if !self.finish(false) || !self.park_it("-", &cannot, item, &could_not) {
                return STOPPING;
            }
        } else if !cycle.is_empty() {
            if !self.finish(false) || !self.park_it("-", &cycle, item, &could_not) {
                return STOPPING;
            }
        } else if !EndWords(&end.result).wrong_plan().is_empty() {
            let why = format!("plan wrong: {}", EndWords(&end.result).wrong_plan());
            if !self.finish(false) || !self.park_it("-", &why, item, &could_not) {
                return STOPPING;
            }
        } else if !EndWords(&end.result).no_flake().is_empty() {
            if !self.finish(false) {
                return STOPPING;
            }
            self.no_flake(item, &from, &EndWords(&end.result).no_flake());
            self.base.clear();
            self.keep_item.clear();
        } else if EndWords(&end.result).already_built() && self.shipping {
            self.w.say(&format!(
                "  \"{item}\" is already in the base: not a failure"
            ));
            self.newest.clear();
            self.start = from;
            if !(self.batch.parts_left && same_title(&self.shipping_title, item)) {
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
            if !self.finish(false) || !self.park_built(&end.result, item, &could_not) {
                return STOPPING;
            }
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
                why = format!("{why}; log {}", end.answer);
            }
            if !self.finish(false) || !self.park_it("-", &why, item, &could_not) {
                return STOPPING;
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

    fn park_built(&mut self, why: &str, item: &str, cannot: &str) -> bool {
        if !self.w.item_text(item).is_empty() {
            return self.park_it("-", why, item, cannot);
        }
        self.w.say(&format!(
            "  \"{item}\" is already done and left the queue: not a failure"
        ));
        self.base.clear();
        self.keep_item.clear();
        true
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
        let cut = end.stopped || end.cut_off();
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

    fn cut_off(&mut self, end: &End, from: String) -> Next {
        if !end.stopped {
            self.w.say(&if end.limited {
                format!(
                    "  the account's usage limit: the same item {}",
                    end.limit_wait.again
                )
            } else if end.cutoff.credit {
                "  the API credit ran out: the same item again".to_string()
            } else if end.cutoff.login {
                "  the login failed: the same item again once it works".to_string()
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
                } else if end.cutoff.login {
                    0
                } else {
                    self.net_wait
                },
            );
            if !end.limited && !end.cutoff.login {
                self.net_wait = (self.net_wait * 2).min(LONGEST_NET_WAIT);
            }
        }
        Next::Again
    }
}

pub(super) enum Next {
    Again,
    Nap,
    End(LoopEnd),
}

const STOPPING: Next = Next::End(LoopEnd::Stopping);
