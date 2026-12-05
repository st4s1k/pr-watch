use super::cargo::{Cargo, Checks};
use super::checked::Checked;
use super::covered::Covered;
use super::each::Each;
use super::flight::Flight;
use super::held::Held;
use super::lane::Lane;
use super::macwait::{Hold, MacWait};
use super::park::Park;
use super::push::{Broke, Push};
use super::queueby::QueueBy;
use super::sessionend::SessionEnd;
use super::shipped::Shipped;
use super::world::Real;
use super::wrong::Wrong;
use super::{short, Replayed, ShipWorld, MAIN};
use crate::loops::prompts::On;
use std::collections::HashMap;
use std::path::Path;

pub const CUT_WAIT: u64 = 1800;
const USAGE: &str = "usage: prw-dev run ship <sha> [answer file] [title]";

pub struct Shipping;

impl Shipping {
    pub fn ship(w: &mut dyn ShipWorld, lane: &Lane, sha: &str, given: &str) -> Shipped {
        let folder = lane.folder.as_str();
        if !w.is_commit(sha) {
            w.say(&format!("  {sha} is not a commit: nothing shipped"));
            Flight::forget(w, folder, sha);
            return Shipped::Held;
        }
        Flight::settle_left(w, folder);
        let title = Flight::title_for(w, folder, sha, given);
        if !title.is_empty() && w.item_done(&title, sha) {
            w.say(&format!(
                "  {} not checked: its item is done with this commit",
                short(sha)
            ));
            return Shipped::Shipped;
        }
        let seen = Flight::item_seen(w, &title);
        let skip = Flight::is_checked(w, folder, sha);
        let seen = Flight::note_ship(w, folder, sha, &title, seen);
        let how = if seen.is_none() && Self::parked_during_build(w, sha, &title) {
            Shipped::Parked
        } else {
            Self::ship_checked(w, lane, sha, &title, seen.as_deref(), skip)
        };
        if how == Shipped::Parked {
            w.set_flight(folder, None);
        }
        how
    }

    fn parked_during_build(w: &mut dyn ShipWorld, sha: &str, title: &str) -> bool {
        let Some(slug) = Some(title)
            .filter(|t| !t.is_empty())
            .and_then(|t| w.parked_slug(t))
        else {
            return false;
        };
        w.mark_parked(&slug, sha);
        w.say(&format!("  {} not pushed: its item was parked during the build; its build is refs/parked/{slug}", short(sha)));
        true
    }

    fn checked(w: &mut dyn ShipWorld, lane: &Lane, sha: &str) -> Result<Option<Wrong>, Shipped> {
        let check = Checked::of(w, sha);
        if !check.timed_out.is_empty() {
            w.say(&format!(
                "  the parse check timed out on {}: stopping",
                check.timed_out
            ));
            return Err(Shipped::Stopping);
        }
        if !check.bad.is_empty() {
            return Ok(Some(Wrong::not_parsing(sha, &check.bad, &check.log)));
        }
        let (bad, log) = Cargo::check(w, sha).ok_or(Shipped::Stopping)?;
        if !bad.is_empty() {
            let checks = Checks::of(&w.changed(sha));
            return Ok(Some(Wrong::cargo_failing(sha, &bad, &log, &checks)));
        }
        let missing = Covered::check(w, &lane.env, sha);
        Ok(match missing.is_empty() {
            true => None,
            false if lane.env.is_empty() => Some(Wrong::uncovered(sha, &missing)),
            false => Some(Wrong::page_tested(sha, &missing)),
        })
    }

    fn replayed_over_main(w: &mut dyn ShipWorld, sha: &str) -> Option<String> {
        w.fetch();
        if w.is_ancestor(MAIN, sha) {
            return None;
        }
        let build = short(sha);
        let held = Held::take(
            w,
            &format!("replay of {build}"),
            &format!("replays {build}"),
        );
        let moved = match held.0.replay(sha) {
            Replayed::On(moved) => moved,
            Replayed::WaitsForSource => {
                held.0
                    .say("  the replay over main waits for a source: the fix session goes on");
                return None;
            }
            Replayed::Failed => {
                held.0.say(&format!(
                    "  {build} did not replay over main: the fix session goes on"
                ));
                return None;
            }
        };
        held.0
            .say(&format!("  {build} replayed over main: {}", short(&moved)));
        Some(moved)
    }

    fn mended(
        w: &mut dyn ShipWorld,
        lane: &Lane,
        wrong: &Wrong,
        retry: bool,
        item: (&str, &str, Option<&str>),
    ) -> (SessionEnd, bool) {
        let (sha, title, seen) = item;
        let prompt = wrong.fix_prompt(&On::shown(&lane.fix), &On::shown(&lane.dev), None);
        w.fix_tree(sha);
        let end = w.fix_session(&prompt, retry, sha, title, seen);
        let cut = end.cut_off();
        if retry || end.model.to_lowercase().contains("opus") {
            return (end, true);
        }
        if cut || end.stopped || end.result.starts_with("READY") {
            return (end, false);
        }
        w.say("  the fix session did not finish: one more, on Opus, high");
        let dropped = end
            .result
            .starts_with("FAILED fix")
            .then_some(end.result.as_str());
        let prompt = wrong.fix_prompt(&On::shown(&lane.fix), &On::shown(&lane.dev), dropped);
        w.fix_tree(sha);
        (w.fix_session(&prompt, true, sha, title, seen), true)
    }

    fn ship_checked(
        w: &mut dyn ShipWorld,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<&str>,
        mut skip: bool,
    ) -> Shipped {
        let mut sha = sha.to_string();
        let mut seen = seen.map(str::to_string);
        let mut fixed: HashMap<&'static str, bool> = HashMap::new();
        let mut replayed = false;
        loop {
            MacWait::hold_while(w, &mut Hold::default());
            let checked = if std::mem::take(&mut skip) {
                Ok(None)
            } else {
                Self::checked(w, lane, &sha)
            };
            let from_check = matches!(checked, Ok(Some(_)));
            let mut joined = None;
            let wrong = match checked {
                Ok(Some(wrong)) => wrong,
                Ok(None) => {
                    if let Some(text) = Self::new_part(w, title) {
                        let wrong = Wrong::joined(&sha, title, &text);
                        joined = Some(text);
                        wrong
                    } else {
                        let landed = Self::landing(w, lane, &sha, title, seen.as_deref());
                        w.open_joins(title);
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
            if from_check && wrong.check == "cargo" && !std::mem::replace(&mut replayed, true) {
                if let Some(moved) = Self::replayed_over_main(w, &sha) {
                    sha = moved;
                    continue;
                }
            }
            let tried = fixed.get(wrong.check).copied();
            if tried == Some(true) {
                if Park::run(w, &sha, &wrong.still, title) {
                    return Shipped::Parked;
                }
                w.say("  still failing after a fix session: stopping");
                return Shipped::Stopping;
            }
            let (end, last) = Self::mended(
                w,
                lane,
                &wrong,
                tried == Some(false),
                (&sha, title, seen.as_deref()),
            );
            let ended = if end.stopped {
                Flight::item_ended(w, &sha, title, seen.as_deref())
            } else {
                None
            };
            if let Some(ended) = ended {
                let how = if ended == Shipped::Shipped {
                    "already shipped"
                } else {
                    "not shipped: its item was parked or dropped"
                };
                w.say(&format!(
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
                    seen = Flight::item_seen(w, title);
                    if w.joined(title) == Some(text) {
                        w.drop_joined(title);
                    }
                    fixed.remove(wrong.check);
                }
                continue;
            }
            if end.limited || end.auth.login || end.auth.credit {
                w.say(&if end.limited {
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
                    w.sleep(if end.limited {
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
            return if Park::run(w, &sha, &why, title) {
                Shipped::Parked
            } else {
                Shipped::Stopping
            };
        }
    }

    fn new_part(w: &mut dyn ShipWorld, title: &str) -> Option<String> {
        let text = Some(title)
            .filter(|t| !t.is_empty())
            .and_then(|t| w.close_joins(t))?;
        w.say(&format!(
            "  new part joins {title} in its check: a build session on its branch, then the check again"
        ));
        Some(text)
    }

    fn landing(
        w: &mut dyn ShipWorld,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> Result<Shipped, Broke> {
        if Flight::item_changed(w, sha, title, seen) || Flight::later_changed(w, &lane.folder, sha)
        {
            w.set_flight(&lane.folder, None);
            return Ok(Shipped::Held);
        }
        let each = Each::of(w, &lane.env, sha);
        if !each.sha.is_empty() {
            let bugs = if lane.env.is_empty() {
                w.bugs_queued()
            } else {
                0
            };
            if bugs > 0 {
                w.say(&format!(
                    "  {} not pushed: {bugs} bugs queued",
                    short(&each.sha)
                ));
                Flight::note_held(w, &lane.folder, &each.sha);
                return Ok(Shipped::Held);
            }
            let landed = match Push::land(w, &lane.env, &each.sha, Some(&lane.folder)) {
                Ok(landed) => landed,
                Err(Some(broke)) => return Err(broke),
                Err(None) => return Ok(Shipped::Unpushed),
            };
            let own = if title.is_empty() {
                w.subject(&landed)
            } else {
                title.to_string()
            };
            let recorded =
                || Flight::record_of(w, &lane.folder, &landed).map(|record| record.titles);
            let titles: Vec<String> = each
                .shipped
                .or_else(recorded)
                .unwrap_or_else(|| vec![own])
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect();
            Flight::mark_shipped(w, &lane.folder, &titles, &landed);
        }
        for p in &each.parks {
            if !Park::run(w, &p.sha, &p.why, &p.title) {
                return Ok(Shipped::Stopping);
            }
        }
        Ok(if each.sha.is_empty() {
            Shipped::Parked
        } else {
            Shipped::Shipped
        })
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        if !(1..=3).contains(&args.len()) {
            eprintln!("{USAGE}");
            return 2;
        }
        let word = |i: usize| args.get(i).map_or("", String::as_str);
        QueueBy::by_runner();
        let mut w = Real::at(tools, "");
        w.answer = word(1).to_string();
        w.say_disk_waits();
        let lane = w.lane.clone();
        let how = Self::ship(&mut w, &lane, word(0), word(2));
        if !word(1).is_empty() {
            let _ = std::fs::write(word(1), format!("{}\n", how.word()));
        }
        how.exit()
    }
}
