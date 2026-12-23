use super::batch::BatchItem;
use super::bugslook::BugsLook;
use super::build::cloud::BuildCloud;
use super::build::git::Git;
use super::build::queue::BuildQueue;
use super::build::sessions::Sessions;
use super::build::ship::BuildShip;
use super::builditem::{OneItem, Rechecker};
use super::endwords::EndWords;
use super::gatewait::GateWait;
use super::nap::Nap;
use super::passworld::{LockGate, LoopEnd, PassWorld, Tries, IDLE_WAIT};
use super::pick::Pick;
use super::plan::PlanBuild;
use super::prompts::On;
use crate::queue::text::title_of_text;
use crate::reader::items::same_title;
use crate::reader::parts::Parts;
use crate::session::End;
use crate::ship::taken::Taken;
use crate::ship::{short, Replayed};
use crate::standing::{Stage, Stop, WaitWhy};

pub const NET_WAIT: u64 = 300;
pub const LONGEST_NET_WAIT: u64 = 3600;
pub const MOST_PARKS: u32 = 2;

struct BatchFlags {
    parts_left: bool,
    seeded: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParkOutcome {
    Parked,
    Gone,
    Failed,
}

pub(super) struct Run<'a> {
    pub pass: &'a mut dyn PassWorld,
    pub git: &'a dyn Git,
    pub cloud: &'a dyn BuildCloud,
    pub queue: &'a dyn BuildQueue,
    pub ship: &'a dyn BuildShip,
    pub sessions: &'a dyn Sessions,
    pub built: Tries,
    pub net_wait: u64,
    pub base: String,
    pub start: String,
    parks: u32,
    pub shipping: bool,
    pub shipping_title: String,
    batch: BatchFlags,
    newest: String,
    clone_waits: Option<String>,
    pub keep_item: String,
    pub held: bool,
}

impl<'a> Run<'a> {
    pub fn new(
        pass: &'a mut dyn PassWorld,
        git: &'a dyn Git,
        cloud: &'a dyn BuildCloud,
        queue: &'a dyn BuildQueue,
        ship: &'a dyn BuildShip,
        sessions: &'a dyn Sessions,
        first: &str,
    ) -> Run<'a> {
        let mut run = Run {
            pass,
            git,
            cloud,
            queue,
            ship,
            sessions,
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
            clone_waits: None,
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
            self.queue.first_item(first)
        };
        if item.is_empty() {
            return;
        }
        let text = self.queue.item_text(&item);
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
        let path = self.queue.part_path(item, Parts::hand(text));
        if path.is_empty() {
            String::new()
        } else {
            self.git.read(&path)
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

    fn still_queued(&mut self, item: &str) -> bool {
        self.queue.listed(item).unwrap_or_else(|| {
            self.pass.say(&format!(
                "  the queue could not be read for \"{item}\": taken as still queued"
            ));
            true
        })
    }

    fn drop_next(&mut self, built: &str, item: &str, text: &str, why: &str) {
        if !built.is_empty() {
            self.pass.say(&format!("  {} dropped: {why}", short(built)));
        }
        self.queue.drop_part(item, Parts::hand(text));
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
        self.pass.standing_stop(Stop::Error);
        self.pass.say("stopping: two items parked in a row");
        false
    }

    pub fn finish(&mut self, on_it: bool) -> bool {
        if !self.shipping {
            return true;
        }
        self.pass.standing_stage(Stage::Idle, "");
        let shipped = self.ship.shipped();
        self.shipping = false;
        self.batch.parts_left = false;
        self.newest.clear();
        self.shipping_title.clear();
        match shipped.as_str() {
            "shipped" => {
                self.parks = 0;
                if let Some(line) = self.cloud.cloud_compare() {
                    self.pass.say(&line);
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
                self.pass.standing_stop(Stop::Error);
                self.pass.say(&format!("stopping: {why}"));
                return false;
            }
        }
        true
    }

    fn park_unbuilt(&mut self, why: &str, item: &str, cannot: &str) -> ParkOutcome {
        if self.ship.park("-", why, item) {
            self.base.clear();
            self.keep_item.clear();
            return ParkOutcome::Parked;
        }
        let line = match self.queue.listed(item) {
            Some(true) => {
                self.pass.standing_stop(Stop::Error);
                self.pass.say(cannot);
                return ParkOutcome::Failed;
            }
            Some(false) => {
                format!("  \"{item}\" is already done and left the queue: not a failure")
            }
            None => format!(
                "  \"{item}\" cannot be found in the queue, a file there cannot be read: not parked"
            ),
        };
        self.pass.say(&line);
        self.base.clear();
        self.keep_item.clear();
        ParkOutcome::Gone
    }

    pub fn park_it(&mut self, sha: &str, why: &str, item: &str, cannot: &str) -> bool {
        if sha == "-" {
            return match self.park_unbuilt(why, item, cannot) {
                ParkOutcome::Parked => self.parked(),
                ParkOutcome::Gone => true,
                ParkOutcome::Failed => false,
            };
        }
        if !self.ship.park(sha, why, item) {
            self.pass.standing_stop(Stop::Error);
            self.pass.say(cannot);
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
        let made = self.git.subjects(from, to);
        let none: Vec<&BatchItem> = batch
            .iter()
            .filter(|item| !made.iter().any(|subject| same_title(subject, &item.title)))
            .collect();
        if !none.is_empty() && !self.finish(true) {
            return false;
        }
        for item in none {
            self.ship
                .retry_alone(&item.title, "its batch build made no commit for it");
        }
        true
    }

    fn rebase_waits(
        &mut self,
        built: &str,
        item: &str,
        text: &str,
        same: bool,
        shipped: String,
    ) -> bool {
        if same {
            self.drop_next(
                built,
                item,
                text,
                "its rebase session cannot start now, built again",
            );
            self.base = shipped;
            self.start.clear();
            return true;
        }
        self.ship.keep_build(item, built, &self.base);
        self.pass.say(&format!(
            "  the rebase session of {} for \"{item}\" cannot start now: kept for the next pass",
            short(built)
        ));
        self.built.again();
        self.base.clear();
        self.keep_item.clear();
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
        if same && !self.still_queued(item) {
            self.held = false;
            self.forget_next(built, item, text, "its item is no longer queued");
            return true;
        }
        if self.held {
            self.held = false;
            let kept = if lifted {
                built.to_string()
            } else {
                self.ship.follow(built, &before, item)
            };
            if kept.is_empty() {
                self.pass.say(&format!(
                    "  {} dropped: it does not rebase onto the held item, built again",
                    short(built)
                ));
                return true;
            }
            self.pass.say(&format!(
                "  {} kept, not shipped: the item before it waits for the App bugs queue",
                short(built)
            ));
            return true;
        }
        let mut sha = built.to_string();
        let shipped = self.ship.last_shipped();
        if !self.base.is_empty() && shipped != self.base {
            let moved = match self.git.replay(&sha, &shipped, &self.base.clone()) {
                Replayed::WaitsForSource => {
                    return self.rebase_waits(built, item, text, same, shipped);
                }
                answer => answer.sha(),
            };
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
        self.ship.ship(&sha, item, lifted);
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
        if let Some(end) = self.stop_came() {
            return Err(end);
        }
        self.take_main();
        if let Some(count) = self.sessions.over() {
            return Err(if self.finish(false) {
                self.sessions.leave();
                self.pass.standing_stop(Stop::Done);
                self.pass.say(&format!(
                    "stopped: the lane's workers went down to {count}; this one ends"
                ));
                Next::End(LoopEnd::Stopped)
            } else {
                STOPPING
            });
        }
        if self.pass.code() != code {
            if !self.finish(false) {
                return Err(STOPPING);
            }
            if Nap::new_code(self.pass, code) {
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
        let mut lifted = self.queue.first_lifted();
        if self.shipping
            && lifted.as_ref().is_some_and(|v| {
                self.shipping_title.is_empty() && self.has_parts_left(&v.title, &v.text)
            })
        {
            if !self.wait_for_parts() {
                return Err(STOPPING);
            }
            lifted = self.queue.first_lifted();
        }
        let off = match lifted.as_ref().filter(|p| !p.size.is_empty()) {
            Some(p) => self.sessions.off_subscription_for(&p.size),
            None => self.sessions.off_subscription(),
        };
        let shut = GateWait::shut(self.pass, lifted.as_ref(), off);
        if shut && self.shipping && !self.finish(false) {
            return Err(STOPPING);
        }
        if !lock.take(self.pass) {
            return Err(self.wait(|pass| lock.wait(pass)));
        }
        if self.queue.lane().is_empty() {
            let waits = if lifted.is_some() {
                self.ship.mark_bugs(0);
                false
            } else {
                bugs.look(self.pass, self.ship)
            };
            self.held = false;
            if waits {
                let queue = self.queue;
                return Err(self.wait(|pass| {
                    pass.standing_wait(Some(WaitWhy::Hold), None);
                    Nap::stop(pass, IDLE_WAIT, &mut |_| queue.first_lifted().is_some());
                    pass.standing_wait(None, None);
                }));
            }
        }
        self.git.fetch();
        if self.shipping && lifted.is_none() && self.ship.held_behind() && !self.finish(false) {
            return Err(STOPPING);
        }
        if !self.shipping && lifted.is_none() {
            if let Some((sha, title)) = self
                .ship
                .resumable()
                .filter(|(_, title)| self.queue.claim(title))
            {
                let text = self.queue.item_text(&title);
                let more = self.has_parts_left(&title, &text);
                self.pass.say(&format!(
                    "shipping {} again, checked and waiting for its push",
                    short(&sha)
                ));
                self.ship.ship(&sha, &title, false);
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
            return Err(self.wait(|pass| GateWait::run(pass)));
        }
        if !self.base.is_empty() && self.start.is_empty() && self.git.on_main(&self.base.clone()) {
            self.base.clear();
        }
        let from = [std::mem::take(&mut self.start), self.base.clone()]
            .into_iter()
            .find(|sha| !sha.is_empty())
            .unwrap_or_else(|| self.git.main_head());
        let added = self.queue.new_items();
        self.queue.groom(&added);
        let mut work = self.queue.work_at(&from);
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
            return Err(self.idle(&from, code));
        }
        self.pass.set_idle(false);
        Ok((lifted, work, from))
    }

    fn take_main(&mut self) {
        let waits = match self.git.take_main() {
            Taken::Busy => return,
            Taken::Live => None,
            Taken::Waits { why, .. } => Some(why),
        };
        if waits != self.clone_waits {
            if let Some(why) = &waits {
                self.pass.say(&Taken::later(why));
            }
        }
        self.clone_waits = waits;
    }

    fn stop_came(&mut self) -> Option<Next> {
        if !self.pass.came() {
            return None;
        }
        if !self.finish(false) {
            return Some(STOPPING);
        }
        if self.pass.came() {
            return Some(Next::End(LoopEnd::stopped(
                self.pass,
                "stopped (STOP file)",
            )));
        }
        self.pass.say("the stop was taken back: the lane goes on");
        None
    }

    fn idle(&mut self, from: &str, code: &str) -> Next {
        let (lane, queue) = (self.queue.lane(), self.queue);
        let mut stir =
            |_: &mut _| !queue.work_at(from).is_empty() || queue.first_lifted().is_some();
        if Nap::idle(self.pass, On::idle_words(&lane), code, &mut stir) {
            Next::End(LoopEnd::Stopped)
        } else {
            Next::Again
        }
    }

    fn wait(&mut self, wait: impl FnOnce(&mut dyn PassWorld)) -> Next {
        if !self.finish(false) {
            return STOPPING;
        }
        wait(self.pass);
        Next::Again
    }

    fn wait_ready(&mut self, from: String) -> Option<Next> {
        match self.sessions.ready() {
            crate::session::waits::Ready::Go { waited: false } => None,
            crate::session::waits::Ready::Go { waited: true } => Some(Next::Again),
            crate::session::waits::Ready::Ended | crate::session::waits::Ready::HolderGoesOn => {
                Some(self.again_on(from))
            }
        }
    }

    fn again_on(&mut self, from: String) -> Next {
        self.start = from;
        Next::Again
    }

    fn resume_parked(&mut self, pick: &Pick, from: &mut String, lifted: bool) -> Option<Next> {
        if self.shipping && same_title(&self.shipping_title, &pick.title) {
            return None;
        }
        let parked = self.ship.parked_build(&pick.title)?;
        if self.git.on_main(&parked) {
            self.ship.drop_parked(&pick.title);
            return None;
        }
        if self.shipping {
            if !self.finish(false) {
                return Some(STOPPING);
            }
            *from = self.git.main_head();
        }
        self.git.keep();
        self.git.dev_tree();
        let fork = self.ship.parked_from(&parked);
        let moved = match self.git.replay(&parked, from, &fork) {
            Replayed::On(moved) => moved,
            Replayed::WaitsForSource => {
                self.built.again();
                self.pass.say(&format!(
                    "  the rebase session of parked build {} for \"{}\" cannot start now: kept for the next pass",
                    short(&parked),
                    pick.title
                ));
                return Some(Next::Nap);
            }
            Replayed::Failed | Replayed::Clashes => {
                self.pass.say(&format!(
                    "  parked build {} for \"{}\" does not rebase onto main, building again from its plan",
                    short(&parked),
                    pick.title
                ));
                return None;
            }
        };
        self.pass.say(&format!(
            "start: {} (from its parked build {})",
            pick.title,
            short(&parked)
        ));
        self.pass.standing_stage(Stage::Build, &pick.title);
        self.queue.turn(&pick.title);
        if !self.ship_ready(&moved, &pick.title, &pick.text, lifted) {
            return Some(STOPPING);
        }
        Some(Next::Nap)
    }

    pub fn pass(&mut self, lock: &mut LockGate, bugs: &mut BugsLook, code: &str) -> Next {
        let (lifted, work, mut from) = match self.pick(lock, bugs, code) {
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
            self.pass.standing_stop(Stop::NoProgress);
            self.pass.say(&format!(
                "no progress on \"{}\" twice: stopping",
                pick.title
            ));
            return STOPPING;
        }
        if Nap::pause_here(self.pass, &pick) {
            self.built.again();
            return self.again_on(from);
        }
        if let Some(next) = self.wait_ready(from.clone()) {
            return next;
        }
        if self.queue.first_lifted().map(|now| now.name) != lifted.as_ref().map(|p| p.name.clone())
        {
            return self.again_on(from);
        }
        if !self.queue.claim(&pick.title) {
            if same_title(&pick.title, &self.keep_item) {
                self.keep_item.clear();
            }
            self.built.again();
            return self.again_on(from);
        }
        if !self.queue.picture_ready(&pick) {
            if same_title(&pick.title, &self.keep_item) {
                self.keep_item.clear();
            }
            self.built.again();
            return self.again_on(from);
        }
        if let Some(next) = self.resume_parked(&pick, &mut from, lifted.is_some()) {
            return next;
        }
        let picked = if self.queue.lane() == "testfix" && lifted.is_none() {
            BatchItem::pick(&work)
        } else {
            vec![]
        };
        let (count, head) = (picked.len(), self.git.main_head());
        let batch = BatchItem::recheck(
            &mut Rechecker {
                pass: self.pass,
                queue: self.queue,
                ship: self.ship,
            },
            picked,
            &head,
        );
        if batch.len() < count || (count > 0 && self.pass.came()) {
            self.built.again();
            return if self.finish(false) {
                Next::Again
            } else {
                STOPPING
            };
        }
        self.git.keep();
        self.ship.sweep("stamp");
        self.pass.say(&format!(
            "start: {}{}",
            pick.title,
            if self.shipping {
                " (while the item before is tested)"
            } else {
                ""
            }
        ));
        self.pass.standing_stage(Stage::Build, &pick.title);
        self.queue.turn(&pick.title);
        let Some(end) = PlanBuild::run(&mut OneItem {
            pass: self.pass,
            git: self.git,
            cloud: self.cloud,
            queue: self.queue,
            ship: self.ship,
            sessions: self.sessions,
            pick: &pick,
            base: &from,
            batch: &batch,
        }) else {
            self.pass.standing_stage(Stage::Idle, "");
            return Next::Again;
        };
        self.pass.standing_stage(Stage::Idle, "");
        self.ship.sweep("used");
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
        let lane = self.queue.lane();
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
            if !self.git.is_commit(sha) {
                self.pass.say(&format!(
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
            if !self.finish(false)
                || self.park_unbuilt(
                    &format!("waits for the maintainer: {why}"),
                    item,
                    &could_not,
                ) == ParkOutcome::Failed
            {
                return STOPPING;
            }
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
            self.pass.say(&format!(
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
            self.queue
                .drop_item(item, &format!("already green at base: {}", end.result));
            self.base.clear();
            self.keep_item.clear();
        } else if EndWords(&end.result).already_built() {
            if !self.finish(false) || !self.park_built(&end.result, item, &could_not) {
                return STOPPING;
            }
        } else {
            return self.end_failed(end, item, batch, &could_not);
        }
        Next::Nap
    }

    fn end_failed(&mut self, end: &End, item: &str, batch: &[BatchItem], could_not: &str) -> Next {
        let lane = self.queue.lane();
        if lane == "refactor"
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
            if !self.finish(false) || !self.park_it("-", &why, item, could_not) {
                return STOPPING;
            }
            return Next::Nap;
        }
        if self.shipping {
            if !self.finish(false) {
                self.keep_item.clear();
                return STOPPING;
            }
            self.built.again();
            self.pass.say(&format!(
                "  \"{item}\" did not finish on the untested base: trying again on main"
            ));
            return Next::Again;
        }
        if self.finish(false) {
            self.pass.standing_stop(Stop::Error);
            self.pass.say("stopping: the build session did not finish");
        }
        self.keep_item.clear();
        STOPPING
    }

    fn park_built(&mut self, why: &str, item: &str, cannot: &str) -> bool {
        if self.still_queued(item) {
            return self.park_it("-", why, item, cannot);
        }
        self.pass.say(&format!(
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
        let queued = self.still_queued(item);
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
        self.pass.say(&format!(
            "  \"{item}\" was parked while its next part built: that part is dropped"
        ));
        Some(Next::Nap)
    }

    fn no_flake(&mut self, item: &str, from: &str, proof: &str) {
        let why = format!("no flake: {}", proof.trim());
        let queued = self.queue.work_at(from);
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
        self.queue.later_item(item, &why);
        for title in &same {
            self.queue.later_item(title, &why);
        }
        self.pass.say(&format!(
            "  \"{item}\": {why}; {} more of its run to Later",
            same.len()
        ));
    }

    fn cut_off(&mut self, end: &End, from: String) -> Next {
        if !end.stopped {
            self.pass.say(&if end.limited {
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
        self.git.set_aside(&from);
        self.start = from;
        self.built.again();
        if !end.stopped {
            let why = if end.limited {
                WaitWhy::Room
            } else if end.cutoff.credit {
                WaitWhy::CreditUsedUp
            } else if end.cutoff.login {
                WaitWhy::Login
            } else {
                WaitWhy::Network
            };
            self.pass.standing_wait(Some(why), None);
            Nap::of(
                self.pass,
                if end.limited {
                    end.limit_wait.seconds
                } else if end.cutoff.login {
                    0
                } else {
                    self.net_wait
                },
            );
            self.pass.standing_wait(None, None);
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
