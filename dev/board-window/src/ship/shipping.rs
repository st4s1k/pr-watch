use super::bugshold::BugsHold;
use super::cargo::{Cargo, Checks};
use super::checked::Checked;
use super::cicheck::{CiCheck, CiOutcome};
use super::clock::Clock;
use super::covered::Covered;
use super::each::Each;
use super::flight::{Flight, ItemChange};
use super::git::Git;
use super::lane::Lane;
use super::macwait::{Hold, MacWait};
use super::onmain::OnMain;
use super::park::Park;
use super::push::{Broke, Push, Who};
use super::queue::ShipQueue;
use super::queueby::QueueBy;
use super::release::ShipRelease;
use super::sessionend::SessionEnd;
use super::shipenv::ShipEnv;
use super::shipped::Shipped;
use super::train::{MergeTrain, TrainCar, TrainResult, TrainWorld};
use super::trainworld::TrainReal;
use super::world::Real;
use super::wrong::Wrong;
use super::{short, Replayed, ShipJoins, ShipWorld, MAIN};
use crate::cmds::targetsweep::Worktrees;
use crate::loops::prompts::On;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;
use tracing::field::Empty;

pub const CUT_WAIT: u64 = 1800;
const USAGE: &str = "usage: prw-dev run ship <sha> [answer file] [title]";

pub struct Shipping<'a> {
    w: &'a dyn ShipWorld,
    clock: &'a dyn Clock,
    git: &'a dyn Git,
    queue: &'a dyn ShipQueue,
    release: &'a dyn ShipRelease,
    joins: &'a dyn ShipJoins,
    no_ci: Cell<bool>,
}

struct ItemCheck {
    change: ItemChange,
    current: Option<String>,
    later: Option<Vec<(String, String)>>,
}

struct JoinedPart {
    text: String,
    seen: Option<String>,
    later: Option<Vec<(String, String)>>,
}

impl JoinedPart {
    fn of(text: String, item: ItemCheck, fallback: Option<&str>) -> Self {
        Self {
            text,
            seen: item.current.or_else(|| fallback.map(str::to_string)),
            later: item.later,
        }
    }
}

impl<'a> Shipping<'a> {
    pub fn new(
        w: &'a dyn ShipWorld,
        clock: &'a dyn Clock,
        git: &'a dyn Git,
        queue: &'a dyn ShipQueue,
        release: &'a dyn ShipRelease,
        joins: &'a dyn ShipJoins,
    ) -> Self {
        Self {
            w,
            clock,
            git,
            queue,
            release,
            joins,
            no_ci: Cell::new(false),
        }
    }

    pub fn ship(&self, lane: &Lane, sha: &str, given: &str) -> Shipped {
        Self::in_ship_span(lane, sha, given, || self.walk(lane, sha, given))
    }

    fn in_ship_span(
        lane: &Lane,
        sha: &str,
        given: &str,
        work: impl FnOnce() -> Shipped,
    ) -> Shipped {
        let span = tracing::info_span!(
            "ship",
            lane = if lane.is_hand() {
                lane.env.as_str()
            } else {
                lane.folder.as_str()
            },
            item = Empty,
            sha,
            result = Empty
        );
        if !given.is_empty() {
            span.record("item", given);
        }
        let how = span.in_scope(work);
        span.record("result", how.word());
        how
    }

    fn refused(&self, lane: &Lane, sha: &str) -> bool {
        if !self.w.is_commit(sha) {
            self.release
                .say(&format!("  {sha} is not a commit: nothing shipped"));
            Flight::forget(self.release, &lane.folder, sha);
            return true;
        }
        let words = lane
            .is_hand()
            .then(|| OnMain::refusal(self.git, sha))
            .flatten();
        if let Some(words) = &words {
            self.release.say(&format!("  {words}"));
        }
        words.is_some()
    }

    fn walk(&self, lane: &Lane, sha: &str, given: &str) -> Shipped {
        let folder = lane.folder.as_str();
        if self.refused(lane, sha) {
            return Shipped::Held;
        }
        Flight::settle_left(self.git, self.queue, self.release, folder);
        let title = Flight::title_for(self.git, self.release, folder, sha, given);
        if !title.is_empty() && self.w.item_done(&title, sha) {
            self.release.say(&format!(
                "  {} not checked: its item is done with this commit",
                short(sha)
            ));
            return Shipped::Shipped;
        }
        let read = Flight::item_read(self.w, &title);
        let (gone, seen) = (read.is_gone(), read.text());
        let skip = Flight::is_checked(self.release, folder, sha);
        let seen = Flight::note_ship(self.git, self.release, folder, sha, &title, seen);
        let how = if seen.is_none() && self.parked_during_build(sha, &title) {
            Shipped::Parked
        } else if self.left_queue(lane, folder, sha, &title, seen.as_deref(), gone) {
            return Shipped::Held;
        } else {
            self.ship_checked_with(lane, sha, &title, seen.as_deref(), skip, None)
        };
        if how == Shipped::Parked {
            self.release.set_flight(folder, None);
        }
        how
    }

    fn left_queue(
        &self,
        lane: &Lane,
        folder: &str,
        sha: &str,
        title: &str,
        seen: Option<&str>,
        gone: bool,
    ) -> bool {
        if lane.is_hand() || title.is_empty() || seen.is_some() || !gone {
            return false;
        }
        self.release.say(&format!(
            "  {} not pushed: its item already left the queue",
            short(sha)
        ));
        self.release.set_flight(folder, None);
        true
    }

    pub fn ship_with_train(
        &self,
        train: &dyn TrainWorld,
        lane: &Lane,
        sha: &str,
        given: &str,
    ) -> Shipped {
        Self::in_ship_span(lane, sha, given, || {
            self.walk_with_train(train, lane, sha, given)
        })
    }

    fn walk_with_train(
        &self,
        train: &dyn TrainWorld,
        lane: &Lane,
        sha: &str,
        given: &str,
    ) -> Shipped {
        let folder = lane.folder.as_str();
        if self.refused(lane, sha) {
            return Shipped::Held;
        }
        Flight::settle_left(self.git, self.queue, self.release, folder);
        let title = Flight::title_for(self.git, self.release, folder, sha, given);
        if !title.is_empty() && self.w.item_done(&title, sha) {
            self.release.say(&format!(
                "  {} not checked: its item is done with this commit",
                short(sha)
            ));
            return Shipped::Shipped;
        }
        let read = Flight::item_read(self.w, &title);
        let (gone, seen) = (read.is_gone(), read.text());
        let skip = Flight::is_checked(self.release, folder, sha);
        let seen = Flight::note_ship(self.git, self.release, folder, sha, &title, seen);
        if seen.is_none() && self.parked_during_build(sha, &title) {
            self.release.set_flight(folder, None);
            return Shipped::Parked;
        }
        if self.left_queue(lane, folder, sha, &title, seen.as_deref(), gone) {
            return Shipped::Held;
        }
        if skip
            || (!title.is_empty() && self.joins.joined(&title).is_some())
            || self.checks_of(sha).is_empty()
        {
            return self.finish_ship_checked(lane, sha, &title, seen.as_deref(), skip, None);
        }
        MacWait::hold_while(self.clock, self.release, &mut Hold::default());
        let pre = match self.parse_and_undoes(sha) {
            Ok(Some(wrong)) => Some(wrong),
            Ok(None) => self.covered_wrong(lane, sha),
            Err(stopped) => return stopped,
        };
        if let Some(wrong) = pre {
            return self.finish_ship_checked(
                lane,
                sha,
                &title,
                seen.as_deref(),
                false,
                Some(wrong),
            );
        }
        let checked = self.check_item_change(folder, sha, &title, seen.as_deref());
        match checked.change {
            ItemChange::Gone => {
                self.release.set_flight(folder, None);
                return Shipped::Held;
            }
            ItemChange::Lines(ref diff) => {
                if !title.is_empty() {
                    self.joins.add_joined(&title, diff);
                }
                return self.finish_ship_joined(lane, sha, &title, seen, checked);
            }
            ItemChange::Same | ItemChange::IdsOnly => {}
        }
        let each = Each::of(self.w, &lane.env, sha);
        if each.sha.is_empty() {
            for p in &each.parks {
                if !Park::run(self.git, self.queue, self.release, &p.sha, &p.why, &p.title) {
                    return Shipped::Stopping;
                }
            }
            self.release.set_flight(folder, None);
            return Shipped::Parked;
        }
        if self.bugs_hold(lane, &each.sha) {
            Flight::note_held_unchecked(self.git, self.release, folder, &each.sha);
            return Shipped::Held;
        }
        if !title.is_empty() && self.joins.close_joins(&title).is_some() {
            return self.finish_ship_checked(lane, sha, &title, seen.as_deref(), false, None);
        }
        let titles = Each::titles_of(&each, self.git, self.release, folder, &each.sha, &title);
        let car = TrainCar {
            id: format!("{folder}-{}-{}", std::process::id(), short(&each.sha)),
            lane: lane.env.clone(),
            folder: folder.to_string(),
            sha: each.sha.clone(),
            title: title.clone(),
            titles,
            branch: String::new(),
            queued_at: self.clock.seconds(),
            pid: std::process::id(),
            marks: lane.marks.clone(),
            base: String::new(),
        };
        self.join_train(train, lane, sha, &title, seen.as_deref(), &car)
    }

    fn join_train(
        &self,
        train: &dyn TrainWorld,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<&str>,
        car: &TrainCar,
    ) -> Shipped {
        let joined = MergeTrain::join(train, car);
        if !title.is_empty() {
            self.joins.open_joins(title);
        }
        match joined {
            TrainResult::Shipped { sha } => {
                self.release.shipped(&sha);
                Shipped::Shipped
            }
            TrainResult::Stopping => Shipped::Stopping,
            TrainResult::Failed {
                sha,
                bad,
                log,
                failing,
            } => {
                let wrong = Wrong::failing(&sha, &bad, &log, &failing);
                self.finish_ship_checked(lane, &sha, title, seen, false, Some(wrong))
            }
            TrainResult::Conflict { tip, .. } => {
                let sha = tip.as_deref().unwrap_or(sha);
                self.finish_ship_checked(lane, sha, title, seen, false, None)
            }
            TrainResult::NoCi => {
                self.no_ci.set(true);
                self.finish_ship_checked(lane, sha, title, seen, false, None)
            }
        }
    }

    fn finish_ship_checked(
        &self,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<&str>,
        skip: bool,
        wrong: Option<Wrong>,
    ) -> Shipped {
        let initial = wrong.map(|w| (w, None));
        let how = self.ship_checked_with(lane, sha, title, seen, skip, initial);
        if how == Shipped::Parked {
            self.release.set_flight(&lane.folder, None);
        }
        how
    }

    fn finish_ship_joined(
        &self,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<String>,
        checked: ItemCheck,
    ) -> Shipped {
        let next_seen = checked.current.or(seen);
        let how = if let Some(text) = self.new_part(title) {
            let wrong = Wrong::joined(sha, title, &text);
            let seen_ref = next_seen.clone();
            let part = JoinedPart {
                text,
                seen: next_seen,
                later: checked.later,
            };
            self.ship_checked_with(
                lane,
                sha,
                title,
                seen_ref.as_deref(),
                false,
                Some((wrong, Some(part))),
            )
        } else {
            self.ship_checked_with(lane, sha, title, next_seen.as_deref(), true, None)
        };
        if how == Shipped::Parked {
            self.release.set_flight(&lane.folder, None);
        }
        how
    }

    fn checks_of(&self, sha: &str) -> Checks {
        let changed = self.w.changed(sha);
        if changed.is_none() {
            self.release.say(&format!(
                "  git could not list the files {} changed: every check runs",
                short(sha)
            ));
        }
        Checks::of_changed(changed.as_deref())
    }

    fn parked_during_build(&self, sha: &str, title: &str) -> bool {
        let Some(slug) = Some(title)
            .filter(|t| !t.is_empty())
            .and_then(|t| self.w.parked_slug(t))
        else {
            return false;
        };
        self.queue.mark_parked(&slug, sha);
        self.release.say(&format!("  {} not pushed: its item was parked during the build; its build is refs/parked/{slug}", short(sha)));
        true
    }

    fn checked(&self, lane: &Lane, sha: &str, cloud: bool) -> Result<Option<Wrong>, Shipped> {
        crate::standing::update_current(|s, now| {
            s.set_check(crate::standing::CheckKind::Parse, now);
        });
        if let Some(wrong) = self.parse_and_undoes(sha)? {
            return Ok(Some(wrong));
        }
        if cloud {
            self.release.say(&format!(
                "  {} passed its full check in the cloud: no cargo tests here",
                short(sha)
            ));
        } else {
            let checks = self.checks_of(sha);
            if !checks.is_empty() {
                let outcome = if self.no_ci.take() {
                    CiOutcome::Unavailable(String::new())
                } else {
                    CiCheck::settled(self.git.ci_check(sha, &|| false))
                };
                match outcome {
                    CiOutcome::Green { .. } => {
                        self.release.say(&format!(
                            "  {} passed Linux CI: no cargo tests here",
                            short(sha)
                        ));
                    }
                    CiOutcome::Red { bad, log } => {
                        return Ok(Some(Wrong::cargo_failing(sha, &bad, &log, &checks)));
                    }
                    CiOutcome::Unavailable(_) => {
                        crate::standing::update_current(|s, now| {
                            s.set_check(crate::standing::CheckKind::Cargo, now);
                        });
                        let (bad, log) = Cargo::check(self.w, self.clock, self.release, sha)
                            .ok_or(Shipped::Stopping)?;
                        if !bad.is_empty() {
                            return Ok(Some(Wrong::cargo_failing(sha, &bad, &log, &checks)));
                        }
                    }
                }
            }
        }
        match Push::dev_checked(self.git, self.release, sha) {
            Ok(()) => Ok(self.covered_wrong(lane, sha)),
            Err(Some(broke)) => Ok(Some(Wrong::of(&broke))),
            Err(None) => Err(Shipped::Stopping),
        }
    }

    fn parse_and_undoes(&self, sha: &str) -> Result<Option<Wrong>, Shipped> {
        let check = Checked::of(self.w, self.release, sha);
        if !check.timed_out.is_empty() {
            self.release.say(&format!(
                "  the parse check timed out on {}: stopping",
                check.timed_out
            ));
            return Err(Shipped::Stopping);
        }
        if !check.bad.is_empty() {
            return Ok(Some(Wrong::not_parsing(sha, &check.bad, &check.log)));
        }
        Ok(self.check_undoes(sha))
    }

    fn covered_wrong(&self, lane: &Lane, sha: &str) -> Option<Wrong> {
        let missing = Covered::check(self.w, self.release, &lane.env, sha);
        match missing.is_empty() {
            true => None,
            false if lane.env.is_empty() => Some(Wrong::uncovered(sha, &missing)),
            false => Some(Wrong::page_tested(sha, &missing)),
        }
    }

    fn check_undoes(&self, sha: &str) -> Option<Wrong> {
        let hit = self.git.undoes_main(sha);
        if hit.is_empty() {
            return None;
        }
        let log = self.w.log_of("undoes", sha);
        self.w.write(&log, &hit.report());
        self.release.say(&format!("  {}", hit.line()));
        Some(Wrong::undoes_main(sha, &hit, &log))
    }

    fn onto_main(&self, sha: &str) -> Result<Option<String>, Shipped> {
        self.git.fetch();
        if self.git.is_ancestor(MAIN, sha) {
            return Ok(None);
        }
        let build = short(sha);
        let moved = match self.git.replay(sha) {
            Replayed::On(moved) => moved,
            Replayed::Clashes => return Err(Shipped::Held),
            Replayed::WaitsForSource => {
                self.release
                    .say("  the rebase session cannot start now: checked as it is");
                return Ok(None);
            }
            Replayed::Failed => {
                self.release.say(&format!(
                    "  {build} did not rebase onto main: checked as it is"
                ));
                return Ok(None);
            }
        };
        self.release
            .say(&format!("  {build} rebased onto main: {}", short(&moved)));
        Ok(Some(moved))
    }

    fn back_to_builder(&self, wrong: &Wrong) -> Shipped {
        let said: Vec<&str> = wrong.said.split_whitespace().collect();
        self.release
            .say(&format!("  back to its builder: {}", said.join(" ")));
        Shipped::Held
    }

    fn mended(
        &self,
        lane: &Lane,
        wrong: &Wrong,
        retry: bool,
        item: (&str, &str, Option<&str>),
    ) -> (SessionEnd, bool) {
        let (sha, title, seen) = item;
        crate::standing::update_current(|s, now| {
            s.set_stage(crate::standing::Stage::Fix, title, now);
        });
        let prompt = wrong.fix_prompt(&On::shown(&lane.fix), &On::shown(&lane.dev), None);
        self.w.fix_tree(sha);
        let end = self.w.fix_session(&prompt, retry, sha, title, seen);
        let cut = end.cut_off();
        if retry || end.model.to_lowercase().contains("opus") {
            return (end, true);
        }
        if cut || end.stopped || end.result.starts_with("READY") {
            return (end, false);
        }
        self.release
            .say("  the fix session did not finish: one more, on Opus, high");
        let dropped = end
            .result
            .starts_with("FAILED fix")
            .then_some(end.result.as_str());
        let prompt = wrong.fix_prompt(&On::shown(&lane.fix), &On::shown(&lane.dev), dropped);
        self.w.fix_tree(sha);
        (self.w.fix_session(&prompt, true, sha, title, seen), true)
    }

    fn ship_checked_with(
        &self,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<&str>,
        mut skip: bool,
        mut initial: Option<(Wrong, Option<JoinedPart>)>,
    ) -> Shipped {
        let mut sha = sha.to_string();
        let mut seen = seen.map(str::to_string);
        let mut fixed: HashMap<&'static str, bool> = HashMap::new();
        let mut cloud = !skip && self.git.cloud_checked(&sha);
        loop {
            MacWait::hold_while(self.clock, self.release, &mut Hold::default());
            let mut joined = None;
            let checked = if let Some((wrong, init_joined)) = initial.take() {
                joined = init_joined;
                Ok(Some(wrong))
            } else if std::mem::take(&mut skip) {
                Ok(None)
            } else {
                let mut cloud = std::mem::take(&mut cloud);
                if !cloud {
                    match self.onto_main(&sha) {
                        Ok(Some(moved)) => {
                            sha = moved;
                            cloud = self.git.cloud_checked(&sha);
                        }
                        Ok(None) => {}
                        Err(stopped) => return stopped,
                    }
                }
                self.checked(lane, &sha, cloud)
            };
            let wrong = match checked {
                Ok(Some(wrong)) => wrong,
                Ok(None) => {
                    let item = self.check_item_change(&lane.folder, &sha, title, seen.as_deref());
                    match item.change {
                        ItemChange::Gone => {
                            self.release.set_flight(&lane.folder, None);
                            return Shipped::Held;
                        }
                        ItemChange::Lines(ref diff) if !title.is_empty() => {
                            self.joins.add_joined(title, diff);
                        }
                        ItemChange::Lines(_) | ItemChange::Same | ItemChange::IdsOnly => {}
                    }
                    if let Some(text) = self.new_part(title) {
                        let wrong = Wrong::joined(&sha, title, &text);
                        joined = Some(JoinedPart::of(text, item, seen.as_deref()));
                        wrong
                    } else {
                        let landed = self.landing(lane, &sha, title);
                        self.joins.open_joins(title);
                        match landed {
                            Ok(how) => return how,
                            Err(broke) => {
                                sha.clone_from(&broke.sha);
                                Wrong::of(&broke)
                            }
                        }
                    }
                }
                Err(stopped) => return stopped,
            };
            if lane.is_hand() {
                if joined.is_some() {
                    self.joins.drop_joined(title);
                }
                return self.back_to_builder(&wrong);
            }
            let tried = fixed.get(wrong.check).copied();
            if tried == Some(true) {
                if Park::run(
                    self.git,
                    self.queue,
                    self.release,
                    &sha,
                    &wrong.still,
                    title,
                ) {
                    return Shipped::Parked;
                }
                self.release
                    .say("  still failing after a fix session: stopping");
                return Shipped::Stopping;
            }
            let (end, last) = self.mended(
                lane,
                &wrong,
                tried == Some(false),
                (&sha, title, seen.as_deref()),
            );
            let ended = if end.stopped {
                Flight::item_ended(self.w, &sha, title, seen.as_deref())
            } else {
                None
            };
            if let Some(ended) = ended {
                let how = if ended == Shipped::Shipped {
                    "already shipped"
                } else {
                    "not shipped: its item was parked or dropped"
                };
                self.release.say(&format!(
                    "  {} {how} while it waited for a fix session",
                    short(&sha)
                ));
                return ended;
            }
            fixed.insert(wrong.check, last);
            if end.result.starts_with("READY") {
                sha = end
                    .result
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or(&sha)
                    .to_string();
                if let Some(part) = joined {
                    seen = self.settle_joined(&lane.folder, &sha, title, part);
                    fixed.remove(wrong.check);
                    fixed.remove("cargo");
                    fixed.remove("dev");
                }
                continue;
            }
            if end.limited || end.auth.login || end.auth.credit {
                self.wait_limit(&end);
                fixed.remove(wrong.check);
                continue;
            }
            return self.unfinished(&lane.folder, &wrong, &end.result, &sha, title);
        }
    }

    fn unfinished(
        &self,
        folder: &str,
        wrong: &Wrong,
        result: &str,
        sha: &str,
        title: &str,
    ) -> Shipped {
        let result = if result.is_empty() {
            "no result line"
        } else {
            result
        };
        let log = Some(&wrong.log)
            .filter(|log| !log.is_empty())
            .map_or(String::new(), |log| format!("; log {log}"));
        let why = format!("the fix session did not finish ({result}){log}");
        if Park::run(self.git, self.queue, self.release, sha, &why, title) {
            Shipped::Parked
        } else if !title.is_empty() && self.w.item_text(title).is_gone() {
            self.release.say(&format!(
                "  {} not parked: its item already left the queue",
                short(sha)
            ));
            self.release.set_flight(folder, None);
            Shipped::Held
        } else {
            Shipped::Stopping
        }
    }

    fn settle_joined(
        &self,
        folder: &str,
        sha: &str,
        title: &str,
        part: JoinedPart,
    ) -> Option<String> {
        Flight::note_seen(
            self.git,
            self.release,
            folder,
            sha,
            part.seen.as_deref(),
            part.later,
        );
        if self.joins.joined(title) == Some(part.text) {
            self.joins.drop_joined(title);
        }
        part.seen
    }

    fn wait_limit(&self, end: &SessionEnd) {
        self.release.say(&if end.limited {
            format!(
                "  the usage limit stopped the fix session: the check {}",
                end.limit_again
            )
        } else if end.auth.login {
            "  the fix session was cut off (the login): the check again once it works".to_string()
        } else {
            "  the fix session was cut off (the API credit): the check again in 30 min".to_string()
        });
        if end.auth.login {
            crate::standing::update_current(|s, now| {
                s.set_wait(crate::standing::WaitWhy::Login, None, now);
            });
        } else {
            let why = if end.limited {
                crate::standing::WaitWhy::Room
            } else {
                crate::standing::WaitWhy::CreditUsedUp
            };
            crate::standing::update_current(|s, now| s.set_wait(why, None, now));
            self.clock.sleep(if end.limited {
                end.limit_seconds
            } else {
                CUT_WAIT
            });
            crate::standing::update_current(crate::standing::Standing::clear_wait);
        }
    }

    fn check_item_change(
        &self,
        folder: &str,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> ItemCheck {
        let joined_now = (!title.is_empty())
            .then(|| self.joins.joined(title))
            .flatten();
        let (change, current) = Flight::item_changed_with(
            self.w,
            self.release,
            sha,
            title,
            seen,
            joined_now.as_deref(),
        );
        match change {
            ItemChange::Same | ItemChange::IdsOnly => {
                let (later_change, later) =
                    Flight::later_changed_with(self.w, self.release, folder, sha);
                let next_later = matches!(later_change, ItemChange::Lines(_)).then_some(later);
                ItemCheck {
                    change: later_change,
                    current,
                    later: next_later,
                }
            }
            other => ItemCheck {
                change: other,
                current,
                later: None,
            },
        }
    }

    fn new_part(&self, title: &str) -> Option<String> {
        let text = Some(title)
            .filter(|t| !t.is_empty())
            .and_then(|t| self.joins.close_joins(t))?;
        self.release.say(&format!(
            "  new part joins {title} in its check: a build session on its branch, then the check again"
        ));
        Some(text)
    }

    fn bugs_hold(&self, lane: &Lane, sha: &str) -> bool {
        if !lane.env.is_empty() {
            return false;
        }
        let Some(why) = BugsHold::of(self.w.bugs_queued()) else {
            return false;
        };
        self.release
            .say(&format!("  {} not pushed: {why}", short(sha)));
        true
    }

    fn landing(&self, lane: &Lane, sha: &str, title: &str) -> Result<Shipped, Broke> {
        let each = Each::of(self.w, &lane.env, sha);
        if !each.sha.is_empty() {
            if self.bugs_hold(lane, &each.sha) {
                Flight::note_held(self.git, self.release, &lane.folder, &each.sha);
                return Ok(Shipped::Held);
            }
            let who = Who {
                lane: &lane.env,
                noted: Some(&lane.folder),
                unchecked: false,
            };
            let landed = match Push::land(
                self.clock,
                self.git,
                self.queue,
                self.release,
                &who,
                &each.sha,
            ) {
                Ok(landed) => landed,
                Err(Some(broke)) => return Err(broke),
                Err(None) => return Ok(Shipped::Unpushed),
            };
            let titles =
                Each::titles_of(&each, self.git, self.release, &lane.folder, &landed, title);
            Flight::mark_shipped(
                self.git,
                self.queue,
                self.release,
                &lane.folder,
                &titles,
                &landed,
            );
        }
        for p in &each.parks {
            if !Park::run(self.git, self.queue, self.release, &p.sha, &p.why, &p.title) {
                return Ok(Shipped::Stopping);
            }
        }
        Ok(if each.sha.is_empty() {
            Shipped::Parked
        } else {
            Shipped::Shipped
        })
    }
}

impl Shipping<'_> {
    pub fn handoff(tools: &Path, args: &[String], err: &mut impl std::io::Write) -> Option<i32> {
        if tools.parent().is_none_or(|top| !top.join(".git").is_file()) {
            return None;
        }
        let env_set = |name: &str| std::env::var_os(name).is_some_and(|val| !val.is_empty());
        if env_set("PR_WATCH_TOOLS") || env_set("PRW_DEV_TOOLS") {
            return None;
        }
        let main = crate::program::Program::main_checkout(tools)?;
        let program = crate::program::Program::of(&main.join("dev"));
        if !program.is_file() {
            let _ = writeln!(
                err,
                "ship: main checkout program missing at {}; build it with: prw-dev run setup board",
                program.display()
            );
            return Some(1);
        }
        let _ = writeln!(
            err,
            "ship: worktree tools {}; handing off to {}",
            tools.display(),
            program.display()
        );
        let code = match std::process::Command::new(&program)
            .args(["run", "ship"])
            .args(args)
            .status()
        {
            Ok(status) => status.code().unwrap_or(1),
            Err(why) => {
                let _ = writeln!(err, "ship: could not start {}: {why}", program.display());
                1
            }
        };
        Some(code)
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        Self::run(tools, args, &ShipEnv::from_process())
    }

    pub fn run(tools: &Path, args: &[String], env: &ShipEnv) -> i32 {
        if let Some(code) = Self::handoff(tools, args, &mut std::io::stderr()) {
            return code;
        }
        if !(1..=3).contains(&args.len()) {
            eprintln!("{USAGE}");
            return 2;
        }
        let word = |i: usize| args.get(i).map_or("", String::as_str);
        QueueBy::by_runner();
        let mut real = Real::at_with(tools, "", env);
        real.answer = word(1).to_string();
        if env.lane.is_empty() {
            real.lane = Lane::by_hand(word(0));
        }
        real.say_seeds();
        let lane = real.lane.clone();
        let _ship_standing = (!lane.is_hand()).then(|| {
            let worker =
                crate::standing::Standing::worker_for(Lane::state_of(&lane.env), lane.worker);
            let path = crate::cmds::devhome::DevHome::of(tools)
                .join("state")
                .join(crate::standing::Standing::ship_file(&worker));
            let mut s = crate::standing::Standing::new(
                Lane::state_of(&lane.env),
                &worker,
                crate::standing::Stage::Check,
                crate::standing::now_seconds(),
            );
            s.item = word(2).to_string();
            let _ = s.write(&path);
            let guard = crate::standing::scope(path.clone(), true);
            crate::standing::set_process_env(&path);
            guard
        });
        let how = Shipping::new(&real, &real, &real, &real, &real, &real).ship_with_train(
            &TrainReal::of(&real),
            &lane,
            word(0),
            word(2),
        );
        let mut answer = how.word().to_string();
        if lane.is_hand() && how != Shipped::Shipped {
            let said = real.said.borrow();
            answer = format!("{answer}: {}", said.last().map_or("", |line| line.trim()));
        }
        if !word(1).is_empty() {
            let _ = std::fs::write(word(1), format!("{answer}\n"));
        }
        if lane.is_hand() {
            Worktrees::drop_hand(tools, &real.q.branch.repo, &real.fix());
        }
        how.exit()
    }
}
