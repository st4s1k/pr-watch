// A built item shipped (it was runner/ts/ship.ts; `prw-dev run ship <sha> [answer file] [title]`): the parse check
// (checked.rs), the cargo check of a commit under crates/ (cargo.rs: this Mac's; the three systems run after each release on main's
// head) and, for a feature or a bug, the coverage check (covered.rs), one fix session for each check that fails, then the push
// (none when its item was parked, dropped or edited meanwhile: held) under the ship lock (push.rs); the push keeps its bump for the
// next cut, which runs the full suite (release.rs). Shipping never waits for the full suite. A check that timed
// out twice on a file, or a fix folder
// that could not be checked out, stops the ship with no fix session: the runner stops, the watchdog's doctor looks. A fix
// session that does not finish or leaves the check failing gets one more, on Opus, high (none when it ran on Opus). Still
// failing after those, or a fix session that did not finish: the item is parked (park.rs, found by the title its build started
// with) and the queue goes on. A fix session stopped by the account's usage limit is tried again once the limit resets, never
// parked. A ticket session that waits for the Mac holds each check (macwait.rs). The docs check and the changed files' tests
// are not ported: tests/run.sh left with the Python app, so both passed without running a test.
use super::cargo::{Cargo, Checks};
use super::checked::Checked;
use super::covered::Covered;
use super::each::Each;
use super::flight::Flight;
use super::lane::Lane;
use super::macwait::{Hold, MacWait};
use super::park::Park;
use super::push::{Broke, Push};
use super::queueby::QueueBy;
use super::sessionend::SessionEnd;
use super::shipped::Shipped;
use super::world::Real;
use super::wrong::Wrong;
use super::{short, ShipWorld};
use crate::loops::prompts::On;
use std::collections::HashMap;
use std::path::Path;

/// Seconds before the check again after the API credit cut a fix session
pub const CUT_WAIT: u64 = 1800;
const USAGE: &str = "usage: prw-dev run ship <sha> [answer file] [title]";

/// The ship of a built commit
pub struct Shipping;

impl Shipping {
    /// `sha` checked, fixed once for each check that fails, pushed by the runner of `lane`; `given`: its item's title
    /// as its build started ("": by its subject)
    pub fn ship(w: &mut dyn ShipWorld, lane: &Lane, sha: &str, given: &str) -> Shipped {
        let folder = lane.folder.as_str();
        if !w.is_commit(sha) {
            w.say(&format!("  {sha} is not a commit: nothing shipped"));
            Flight::forget(w, folder, sha);
            return Shipped::Held;
        }
        Flight::settle_left(w, folder); // an item an earlier ship put on main but did not mark
        let title = Flight::title_for(w, folder, sha, given); // a restart has none: the recorded one
        if !title.is_empty() && w.item_done(&title, sha) {
            w.say(&format!(
                "  {} not checked: its item is done with this commit",
                short(sha)
            )); // shipped by another ship meanwhile
            return Shipped::Shipped;
        }
        let seen = Flight::item_seen(w, &title);
        let skip = Flight::is_checked(w, folder, sha); // a held commit: checked already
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

    /// Its item was parked while it was being built (`item_changed` sees only a park during the ship; 2026-11-02 the docs sweep,
    /// parked mid-build, would have shipped): no check, no push, its build kept at refs/parked/<slug> for the unpark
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

    /// What the checks find wrong with `sha`, the first only (each runs only when the ones before it passed): nothing wrong, or
    /// stopping when a check could not run
    fn checked(w: &mut dyn ShipWorld, lane: &Lane, sha: &str) -> Result<Option<Wrong>, Shipped> {
        let check = Checked::of(w, sha);
        if !check.timed_out.is_empty() {
            w.say(&format!(
                "  the parse check timed out on {}: stopping",
                check.timed_out
            )); // no syntax error: no fix session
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

    /// The fix sessions of one failing check: the first, and one more on Opus, high, when it did not finish and nothing cut it
    /// off. The end of the last, and whether no session is left to try (it ran on Opus, or it was the Opus retry)
    fn mended(
        w: &mut dyn ShipWorld,
        lane: &Lane,
        wrong: &Wrong,
        retry: bool,
        item: (&str, &str, Option<&str>),
    ) -> (SessionEnd, bool) {
        let (sha, title, seen) = item;
        let prompt = wrong.fix_prompt(&On::shown(&lane.fix), &On::shown(&lane.dev));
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
        let mut fixed: HashMap<&'static str, bool> = HashMap::new(); // the checks a fix session was started for: true when none is left to try
        loop {
            MacWait::hold_while(w, &mut Hold::default()); // a ticket session waits for the Mac: no check starts, a re-check too
            let wrong = match if std::mem::take(&mut skip) {
                Ok(None)
            } else {
                Self::checked(w, lane, &sha)
            } {
                Ok(Some(wrong)) => wrong,
                Ok(None) => match Self::landing(w, lane, &sha, title, seen) {
                    Ok(how) => return how,
                    Err(broke) => {
                        sha = broke.sha; // main moved: the replayed commit fails cargo, a fix session on it, then the push again
                        Wrong::cargo_failing(&sha, &broke.bad, &broke.log, &broke.checks)
                    }
                },
                Err(stopped) => return stopped,
            };
            let tried = fixed.get(wrong.check).copied();
            if tried == Some(true) {
                if Park::run(w, &sha, &wrong.still, title) {
                    return Shipped::Parked;
                }
                w.say("  still failing after a fix session: stopping");
                return Shipped::Stopping;
            }
            let (end, last) =
                Self::mended(w, lane, &wrong, tried == Some(false), (&sha, title, seen)); // false: the first fix did not make it pass
            let ended = if end.stopped {
                Flight::item_ended(w, &sha, title, seen)
            } else {
                None
            }; // its wait for the session ended with the item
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
                continue;
            }
            if end.limited || end.login || end.credit {
                w.say(&if end.limited {
                    format!(
                        "  the usage limit stopped the fix session: the check {}",
                        end.limit_again
                    )
                } else if end.login {
                    "  the fix session was cut off (the login): the check again once it works"
                        .to_string() // the login wait holds its start
                } else {
                    "  the fix session was cut off (the API credit): the check again in 30 min"
                        .to_string()
                });
                if !end.login {
                    w.sleep(if end.limited {
                        end.limit_seconds
                    } else {
                        CUT_WAIT
                    });
                }
                fixed.remove(wrong.check); // it gets a fix session of its own again
                continue;
            }
            let result = if end.result.is_empty() {
                "no result line"
            } else {
                &end.result
            };
            let why = format!(
                "the fix session did not finish ({result}); log {}",
                wrong.log
            );
            return if Park::run(w, &sha, &why, title) {
                Shipped::Parked
            } else {
                Shipped::Stopping
            };
        }
    }

    /// The checked `sha` pushed, its item marked shipped. A replay over main that fails cargo is `Err`: it goes to a fix session
    fn landing(
        w: &mut dyn ShipWorld,
        lane: &Lane,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> Result<Shipped, Broke> {
        if Flight::item_changed(w, sha, title, seen) || Flight::later_changed(w, &lane.folder, sha)
        {
            w.set_flight(&lane.folder, None); // an edited item is built again
            return Ok(Shipped::Held); // the branch stays; the item is neither shipped nor parked
        }
        let each = Each::of(w, &lane.env, sha); // the tests runner's batch
        if !each.sha.is_empty() {
            let bugs = if lane.env.is_empty() {
                w.bugs_queued()
            } else {
                0
            }; // the feature runner: no push, no release while a bug waits
            if bugs > 0 {
                w.say(&format!(
                    "  {} not pushed: {bugs} bugs queued",
                    short(&each.sha)
                ));
                Flight::note_held(w, &lane.folder, &each.sha); // shipped again from its record once Bugs are empty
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
                || Flight::record_of(w, &lane.folder, &landed).map(|record| record.titles); // a commit that followed a held one: both items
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

    /// `prw-dev run ship <sha> [answer file] [title]`: 0 shipped, 2 parked or a wrong call, 1 held back, not pushed or stopping.
    /// The answer file gets the word (the ship beside the next build reads it)
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        if !(1..=3).contains(&args.len()) {
            eprintln!("{USAGE}");
            return 2;
        }
        let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        QueueBy::by_runner();
        let mut w = Real::at(tools, "");
        w.answer = word(1).to_string();
        let lane = w.lane.clone();
        let how = Self::ship(&mut w, &lane, word(0), word(2));
        if !word(1).is_empty() {
            let _ = std::fs::write(word(1), format!("{}\n", how.word()));
        }
        how.exit()
    }
}
