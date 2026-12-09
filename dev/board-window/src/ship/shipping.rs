use super::cargo::{Cargo, Checks};
use super::checked::Checked;
use super::clock::Clock;
use super::covered::Covered;
use super::each::Each;
use super::flight::Flight;
use super::git::Git;
use super::held::Held;
use super::lane::Lane;
use super::macwait::{Hold, MacWait};
use super::park::Park;
use super::push::{Broke, Push};
use super::queue::ShipQueue;
use super::queueby::QueueBy;
use super::release::ShipRelease;
use super::sessionend::SessionEnd;
use super::shipped::Shipped;
use super::world::Real;
use super::wrong::Wrong;
use super::{short, Replayed, ShipJoins, ShipWorld, MAIN};
use crate::loops::prompts::On;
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
        }
    }

    pub fn ship(&self, lane: &Lane, sha: &str, given: &str) -> Shipped {
        let span = tracing::info_span!(
            "ship",
            lane = lane.folder.as_str(),
            item = Empty,
            sha,
            result = Empty
        );
        if !given.is_empty() {
            span.record("item", given);
        }
        let how = span.in_scope(|| self.walk(lane, sha, given));
        span.record("result", how.word());
        how
    }

    fn walk(&self, lane: &Lane, sha: &str, given: &str) -> Shipped {
        let folder = lane.folder.as_str();
        if !self.w.is_commit(sha) {
            self.release
                .say(&format!("  {sha} is not a commit: nothing shipped"));
            Flight::forget(self.release, folder, sha);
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
        let seen = Flight::item_seen(self.w, &title);
        let skip = Flight::is_checked(self.release, folder, sha);
        let seen = Flight::note_ship(self.git, self.release, folder, sha, &title, seen);
        let how = if seen.is_none() && self.parked_during_build(sha, &title) {
            Shipped::Parked
        } else {
            self.ship_checked(lane, sha, &title, seen.as_deref(), skip)
        };
        if how == Shipped::Parked {
            self.release.set_flight(folder, None);
        }
        how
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
        if cloud && self.cloud_covers(sha) {
            self.release.say(&format!(
                "  {} passed its full check in the cloud: no cargo tests here",
                short(sha)
            ));
            if let Some(wrong) = self.short_check(sha)? {
                return Ok(Some(wrong));
            }
        } else {
            let (bad, log) =
                Cargo::check(self.w, self.clock, self.release, sha).ok_or(Shipped::Stopping)?;
            if !bad.is_empty() {
                let checks = Checks::of(&self.w.changed(sha));
                return Ok(Some(Wrong::cargo_failing(sha, &bad, &log, &checks)));
            }
        }
        let missing = Covered::check(self.w, self.release, &lane.env, sha);
        Ok(match missing.is_empty() {
            true => None,
            false if lane.env.is_empty() => Some(Wrong::uncovered(sha, &missing)),
            false => Some(Wrong::page_tested(sha, &missing)),
        })
    }

    fn cloud_covers(&self, sha: &str) -> bool {
        Cargo::cloud_covers(&Checks::of(&self.w.changed(sha)))
    }

    fn short_check(&self, sha: &str) -> Result<Option<Wrong>, Shipped> {
        let checks = Checks::of(&self.w.changed(sha));
        let build = short(sha);
        let _held = Held::take(
            self.release,
            &format!("short check of {build}"),
            &format!("checks {build}"),
        );
        self.git.fetch();
        if !checks.frees() || !self.git.is_ancestor(MAIN, sha) {
            return Ok(None);
        }
        if !self.git.ship_at(sha) {
            self.release.say(&format!(
                "  the ship folder could not be put at {build} for cargo: stopping"
            ));
            return Err(Shipped::Stopping);
        }
        match Push::free_checked(self.clock, self.release, sha, checks) {
            Ok(()) => Ok(None),
            Err(Some(broke)) => Ok(Some(Wrong::cargo_failing(
                &broke.sha,
                &broke.bad,
                &broke.log,
                &broke.checks,
            ))),
            Err(None) => Err(Shipped::Stopping),
        }
    }

    fn onto_main(&self, sha: &str) -> Option<String> {
        self.git.fetch();
        if self.git.is_ancestor(MAIN, sha) {
            return None;
        }
        let build = short(sha);
        let _held = Held::take(
            self.release,
            &format!("replay of {build}"),
            &format!("replays {build}"),
        );
        let moved = match self.git.replay(sha) {
            Replayed::On(moved) => moved,
            Replayed::WaitsForSource => {
                self.release
                    .say("  the rebase onto main waits for a source: checked as it is");
                return None;
            }
            Replayed::Failed => {
                self.release.say(&format!(
                    "  {build} did not rebase onto main: checked as it is"
                ));
                return None;
            }
        };
        self.release
            .say(&format!("  {build} rebased onto main: {}", short(&moved)));
        Some(moved)
    }

    fn mended(
        &self,
        lane: &Lane,
        wrong: &Wrong,
        retry: bool,
        item: (&str, &str, Option<&str>),
    ) -> (SessionEnd, bool) {
        let (sha, title, seen) = item;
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

    fn ship_checked(
        &self,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<&str>,
        mut skip: bool,
    ) -> Shipped {
        let mut sha = sha.to_string();
        let mut seen = seen.map(str::to_string);
        let mut fixed: HashMap<&'static str, bool> = HashMap::new();
        let mut cloud = !skip
            && matches!(Lane::state_of(&lane.env), "bugs" | "refactor")
            && self.git.cloud_checked(&sha);
        loop {
            MacWait::hold_while(self.clock, self.release, &mut Hold::default());
            let checked = if std::mem::take(&mut skip) {
                Ok(None)
            } else {
                let cloud = std::mem::take(&mut cloud);
                if let Some(moved) = (!cloud).then(|| self.onto_main(&sha)).flatten() {
                    sha = moved;
                }
                self.checked(lane, &sha, cloud)
            };
            let mut joined = None;
            let wrong = match checked {
                Ok(Some(wrong)) => wrong,
                Ok(None) => {
                    if let Some(text) = self.new_part(title) {
                        let wrong = Wrong::joined(&sha, title, &text);
                        joined = Some(text);
                        wrong
                    } else {
                        let landed = self.landing(lane, &sha, title, seen.as_deref());
                        self.joins.open_joins(title);
                        match landed {
                            Ok(how) => return how,
                            Err(broke) => {
                                sha = broke.sha;
                                Wrong::cargo_failing(&sha, &broke.bad, &broke.log, &broke.checks)
                            }
                        }
                    }
                }
                Err(stopped) => return stopped,
            };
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
                if let Some(text) = joined {
                    seen = Flight::item_seen(self.w, title);
                    if self.joins.joined(title) == Some(text) {
                        self.joins.drop_joined(title);
                    }
                    fixed.remove(wrong.check);
                    fixed.remove("cargo");
                }
                continue;
            }
            if end.limited || end.auth.login || end.auth.credit {
                self.release.say(&if end.limited {
                    format!(
                        "  the usage limit stopped the fix session: the check {}",
                        end.limit_again
                    )
                } else if end.auth.login {
                    "  the fix session was cut off (the login): the check again once it works"
                        .to_string()
                } else {
                    "  the fix session was cut off (the API credit): the check again in 30 min"
                        .to_string()
                });
                if !end.auth.login {
                    self.clock.sleep(if end.limited {
                        end.limit_seconds
                    } else {
                        CUT_WAIT
                    });
                }
                fixed.remove(wrong.check);
                continue;
            }
            let result = if end.result.is_empty() {
                "no result line"
            } else {
                &end.result
            };
            let log = Some(&wrong.log)
                .filter(|log| !log.is_empty())
                .map_or(String::new(), |log| format!("; log {log}"));
            let why = format!("the fix session did not finish ({result}){log}");
            return if Park::run(self.git, self.queue, self.release, &sha, &why, title) {
                Shipped::Parked
            } else {
                Shipped::Stopping
            };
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

    fn landing(
        &self,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> Result<Shipped, Broke> {
        if Flight::item_changed(self.w, self.release, sha, title, seen)
            || Flight::later_changed(self.w, self.release, &lane.folder, sha)
        {
            self.release.set_flight(&lane.folder, None);
            return Ok(Shipped::Held);
        }
        let each = Each::of(self.w, &lane.env, sha);
        if !each.sha.is_empty() {
            let bugs = if lane.env.is_empty() {
                self.w.bugs_queued()
            } else {
                0
            };
            if bugs > 0 {
                self.release.say(&format!(
                    "  {} not pushed: {bugs} bugs queued",
                    short(&each.sha)
                ));
                Flight::note_held(self.git, self.release, &lane.folder, &each.sha);
                return Ok(Shipped::Held);
            }
            let landed = match Push::land(
                self.clock,
                self.git,
                self.queue,
                self.release,
                &lane.env,
                &each.sha,
                Some(&lane.folder),
            ) {
                Ok(landed) => landed,
                Err(Some(broke)) => return Err(broke),
                Err(None) => return Ok(Shipped::Unpushed),
            };
            let own = if title.is_empty() {
                self.git.subject(&landed)
            } else {
                title.to_string()
            };
            let recorded = || {
                Flight::record_of(self.git, self.release, &lane.folder, &landed)
                    .map(|record| record.titles)
            };
            let titles: Vec<String> = each
                .shipped
                .or_else(recorded)
                .unwrap_or_else(|| vec![own])
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect();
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
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        if !(1..=3).contains(&args.len()) {
            eprintln!("{USAGE}");
            return 2;
        }
        let word = |i: usize| args.get(i).map_or("", String::as_str);
        QueueBy::by_runner();
        let mut real = Real::at(tools, "");
        real.answer = word(1).to_string();
        real.say_disk_waits();
        let lane = real.lane.clone();
        let how =
            Shipping::new(&real, &real, &real, &real, &real, &real).ship(&lane, word(0), word(2));
        if !word(1).is_empty() {
            let _ = std::fs::write(word(1), format!("{}\n", how.word()));
        }
        how.exit()
    }
}
