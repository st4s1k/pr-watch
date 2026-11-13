// A built item shipped (it was runner/ts/ship.ts; `prw-dev run ship <sha> [answer file] [title]`): the parse check
// (syntax.rs), the cargo check of a commit under crates/ (cargo.rs: this Mac's; the three systems run once a day on main's
// head) and, for a feature or a bug, the coverage check (covered.rs), one fix session for each check that fails, then the push
// (none when its item was parked, dropped or edited meanwhile: held) under the ship lock (push.rs); the push keeps its bump for the
// hourly cut, which runs the full suite (release.rs). Shipping never waits for the full suite. A check that timed
// out twice on a file, or a fix folder
// that could not be checked out, stops the ship with no fix session: the runner stops, the watchdog's doctor looks. A fix
// session that does not finish or leaves the check failing gets one more, on Opus, high (none when it ran on Opus). Still
// failing after those, or a fix session that did not finish: the item is parked (park.rs, found by the title its build started
// with) and the queue goes on. A fix session stopped by the account's usage limit is tried again once the limit resets, never
// parked. A ticket session that waits for the Mac holds each check (macwait.rs). The docs check and the changed files' tests
// are not ported: tests/run.sh left with the Python app, so both passed without running a test.
use super::cargo::cargo_check;
use super::covered::covered_check;
use super::each::ship_each;
use super::macwait::{hold_while, Hold};
use super::park::park;
use super::push::{land, Broke};
use super::syntax::syntax_check;
use super::world::Real;
use super::{mark, short, Lane, SessionEnd, ShipWorld};
use std::collections::HashMap;
use std::path::Path;

const NAMED: usize = 3; // the files a park names, at most
/// Seconds before the check again after the API credit cut a fix session
pub const CUT_WAIT: u64 = 1800;
const USAGE: &str = "usage: prw-dev run ship <sha> [answer file] [title]";

/// How a ship ended: on main, parked (the queue goes on), held (Bugs are queued, or its item changed: the branch
/// is kept, the item is neither shipped nor parked), or the runner stops: unpushed (main moved and the item does not replay
/// over it) or stopping (anything else)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shipped {
    Shipped,
    Parked,
    Held,
    Unpushed,
    Stopping,
}

impl Shipped {
    /// The word in the answer file
    pub fn word(self) -> &'static str {
        match self {
            Shipped::Shipped => "shipped",
            Shipped::Parked => "parked",
            Shipped::Held => "held",
            Shipped::Unpushed => "unpushed",
            Shipped::Stopping => "stopping",
        }
    }

    /// The command's exit status: 0 shipped, 2 parked, 1 held back, not pushed or stopping
    pub fn exit(self) -> i32 {
        match self {
            Shipped::Shipped => 0,
            Shipped::Parked => 2,
            _ => 1,
        }
    }
}

/// What a check found wrong: which check, what the fix session is told and asked to do, the park's words after it, and the log
pub struct Wrong {
    pub check: &'static str,
    pub said: String,
    pub todo: String,
    pub still: String,
    pub log: String,
}

fn first(names: &[String]) -> String {
    names.iter().take(NAMED).cloned().collect::<Vec<_>>().join(" ")
}

/// The parse check's
pub fn not_parsing(sha: &str, bad: &[String], log: &str) -> Wrong {
    Wrong {
        check: "parse",
        said: format!("Scripts of commit {sha} do not parse (log: {log})."),
        todo: "fix the syntax there and amend the commit there; run no tests (the tests job tests each release)".to_string(),
        still: format!("it still does not parse after a fix session ({}; log {log})", first(bad)),
        log: log.to_string(),
    }
}

/// The cargo check's: a commit under crates/ that cargo fmt, clippy, nextest or the doctests refuses
pub fn cargo_failing(sha: &str, bad: &[String], log: &str) -> Wrong {
    let bad = bad.join(" ");
    Wrong {
        check: "cargo",
        said: format!("Cargo fails on commit {sha} ({bad}; log: {log})."),
        todo: "fix the code or the test there and amend the commit there; at the root run `$HOME/.cargo/bin/cargo fmt --check`, \
               and `$HOME/.cargo/bin/cargo clippy --all-targets -- -D warnings` there; of the tests only the failing ones by name \
               (`$HOME/.cargo/bin/cargo nextest run <name>`, a doctest `$HOME/.cargo/bin/cargo test --doc <name>`), never the whole suite: the check runs it again after you"
            .to_string(),
        still: format!("its cargo check still fails after a fix session ({bad}; log {log})"),
        log: log.to_string(),
    }
}

/// The coverage check's: a bug commit that adds or changes a page test
pub fn page_tested(sha: &str, missing: &[String]) -> Wrong {
    Wrong {
        check: "pagetest",
        said: format!("Commit {sha} adds or changes a page test ({}).", first(missing)),
        todo: format!(
            "a bug or tools commit has no page test (WORK.md's Tests): take the browser:: tests out of these files, and move \
             any plain test that must stay into a file without browser::; amend the commit there: {}",
            missing.join(" ")
        ),
        still: format!("it still adds or changes a page test after a fix session ({})", first(missing)),
        log: String::new(),
    }
}

/// The coverage check's: a feature commit whose own tests leave code untested
pub fn uncovered(sha: &str, missing: &[String]) -> Wrong {
    Wrong {
        check: "covered",
        said: format!("Commit {sha} is not fully covered by its own tests ({}{}).", first(missing), if missing.len() > NAMED { " ..." } else { "" }),
        todo: format!(
            "a feature ships fully covered by its own tests: add Rust tests (crates/*/tests/ or dev/board-window/tests/) that \
             fail without the change, for these: {} (a dashboard/ui component is covered when a changed test \
             names it by its file name); amend the commit there; run only the tests you added or changed there (the tests job \
             tests each release)",
            missing.join(" ")
        ),
        still: format!("its tests still leave code untested after a fix session ({})", first(missing)),
        log: String::new(),
    }
}

/// The fix session's task; `fix` and `dev`: the folders as the session names them (../pr-watch-work/<name>; the session's
/// start puts the real work folder there)
pub fn fix_prompt(wrong: &Wrong, fix: &str, dev: &str) -> String {
    format!(
        "{} You are a fresh pr-watch session started by the queue runner; nobody is watching. Read WORK.md's Rules for building. \
         The commit is checked out in {fix}: {}. Do not touch {dev}: the next item is being built in it, nor ../pr-watch-work/dev or \
         ../pr-watch-work/bugs (the two runners build there). Never end your reply while something of yours runs. End with \
         exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>.",
        wrong.said, wrong.todo
    )
}

/// A work folder as a session names it
pub(super) fn shown(name: &str) -> String {
    format!("../pr-watch-work/{name}")
}

/// `sha` checked, fixed once for each check that fails, pushed by the runner of `lane`; `given`: its item's title
/// as its build started ("": by its subject)
pub fn ship(w: &mut dyn ShipWorld, lane: &Lane, sha: &str, given: &str) -> Shipped {
    let folder = lane.folder.as_str();
    mark::settle_left(w, folder); // an item an earlier ship put on main but did not mark
    let title = mark::title_for(w, folder, sha, given); // a restart has none: the recorded one
    if !title.is_empty() && w.item_done(&title, sha) {
        w.say(&format!("  {} not checked: its item is done with this commit", short(sha))); // shipped by another ship meanwhile
        return Shipped::Shipped;
    }
    let seen = mark::item_seen(w, &title);
    let skip = mark::is_checked(w, folder, sha); // a held commit: checked already
    let seen = mark::note_ship(w, folder, sha, &title, seen);
    let how = if seen.is_none() && parked_during_build(w, sha, &title) { Shipped::Parked } else { ship_checked(w, lane, sha, &title, seen.as_deref(), skip) };
    if how == Shipped::Parked {
        w.set_flight(folder, None);
    }
    how
}

/// Its item was parked while it was being built (`item_changed` sees only a park during the ship; 2026-11-02 the docs sweep,
/// parked mid-build, would have shipped): no check, no push, its build kept at refs/parked/<slug> for the unpark
fn parked_during_build(w: &mut dyn ShipWorld, sha: &str, title: &str) -> bool {
    let Some(slug) = Some(title).filter(|t| !t.is_empty()).and_then(|t| w.parked_slug(t)) else { return false };
    w.mark_parked(&slug, sha);
    w.say(&format!("  {} not pushed: its item was parked during the build; its build is refs/parked/{slug}", short(sha)));
    true
}

/// What the checks find wrong with `sha`, the first only (each runs only when the ones before it passed): nothing wrong, or
/// stopping when a check could not run
fn checked(w: &mut dyn ShipWorld, lane: &Lane, sha: &str) -> Result<Option<Wrong>, Shipped> {
    let check = syntax_check(w, sha);
    if !check.timed_out.is_empty() {
        w.say(&format!("  the parse check timed out on {}: stopping", check.timed_out)); // no syntax error: no fix session
        return Err(Shipped::Stopping);
    }
    if !check.bad.is_empty() {
        return Ok(Some(not_parsing(sha, &check.bad, &check.log)));
    }
    let (bad, log) = cargo_check(w, sha).ok_or(Shipped::Stopping)?;
    if !bad.is_empty() {
        return Ok(Some(cargo_failing(sha, &bad, &log)));
    }
    let missing = covered_check(w, &lane.env, sha);
    Ok(match missing.is_empty() {
        true => None,
        false if lane.env.is_empty() => Some(uncovered(sha, &missing)),
        false => Some(page_tested(sha, &missing)),
    })
}

/// The fix sessions of one failing check: the first, and one more on Opus, high, when it did not finish and nothing cut it
/// off. The end of the last, and whether no session is left to try (it ran on Opus, or it was the Opus retry)
fn mended(w: &mut dyn ShipWorld, lane: &Lane, wrong: &Wrong, retry: bool, item: (&str, &str, Option<&str>)) -> (SessionEnd, bool) {
    let (sha, title, seen) = item;
    let prompt = fix_prompt(wrong, &shown(&lane.fix), &shown(&lane.dev));
    w.fix_tree(sha);
    let end = w.fix_session(&prompt, retry, sha, title, seen);
    let cut = end.limited || end.offline || end.login || end.credit;
    if retry || end.model.to_lowercase().contains("opus") {
        return (end, true);
    }
    if cut || end.result.starts_with("READY") {
        return (end, false);
    }
    w.say("  the fix session did not finish: one more, on Opus, high");
    w.fix_tree(sha);
    (w.fix_session(&prompt, true, sha, title, seen), true)
}

fn ship_checked(w: &mut dyn ShipWorld, lane: &Lane, sha: &str, title: &str, seen: Option<&str>, mut skip: bool) -> Shipped {
    let mut sha = sha.to_string();
    let mut fixed: HashMap<&'static str, bool> = HashMap::new(); // the checks a fix session was started for: true when none is left to try
    loop {
        hold_while(w, &mut Hold::default()); // a ticket session waits for the Mac: no check starts, a re-check too
        let wrong = match if std::mem::take(&mut skip) { Ok(None) } else { checked(w, lane, &sha) } {
            Ok(Some(wrong)) => wrong,
            Ok(None) => match landing(w, lane, &sha, title, seen) {
                Ok(how) => return how,
                Err(broke) => {
                    sha = broke.sha; // main moved: the replayed commit fails cargo, a fix session on it, then the push again
                    cargo_failing(&sha, &broke.bad, &broke.log)
                }
            },
            Err(stopped) => return stopped,
        };
        let tried = fixed.get(wrong.check).copied();
        if tried == Some(true) {
            if park(w, &sha, &wrong.still, title) {
                return Shipped::Parked;
            }
            w.say("  still failing after a fix session: stopping");
            return Shipped::Stopping;
        }
        let (end, last) = mended(w, lane, &wrong, tried == Some(false), (&sha, title, seen)); // false: the first fix did not make it pass
        let ended = if end.stopped { mark::item_ended(w, &sha, title, seen) } else { None }; // its wait for the session ended with the item
        if let Some(ended) = ended {
            let how = if ended == Shipped::Shipped { "already shipped" } else { "not shipped: its item was parked or dropped" };
            w.say(&format!("  {} {how} while it waited for a fix session", short(&sha)));
            return ended;
        }
        fixed.insert(wrong.check, last);
        if end.result.starts_with("READY") {
            sha = end.result.split_whitespace().nth(1).unwrap_or(&sha).to_string();
            continue;
        }
        if end.limited || end.login || end.credit {
            w.say(&if end.limited {
                format!("  the usage limit stopped the fix session: the check {}", end.limit_again)
            } else if end.login {
                "  the fix session was cut off (the login): the check again once it works".to_string() // the login wait holds its start
            } else {
                "  the fix session was cut off (the API credit): the check again in 30 min".to_string()
            });
            if !end.login {
                w.sleep(if end.limited { end.limit_seconds } else { CUT_WAIT });
            }
            fixed.remove(wrong.check); // it gets a fix session of its own again
            continue;
        }
        let result = if end.result.is_empty() { "no result line" } else { &end.result };
        let why = format!("the fix session did not finish ({result}); log {}", wrong.log);
        return if park(w, &sha, &why, title) { Shipped::Parked } else { Shipped::Stopping };
    }
}

/// The checked `sha` pushed, its item marked shipped. A replay over main that fails cargo is `Err`: it goes to a fix session
fn landing(w: &mut dyn ShipWorld, lane: &Lane, sha: &str, title: &str, seen: Option<&str>) -> Result<Shipped, Broke> {
    if mark::item_changed(w, sha, title, seen) || mark::later_changed(w, &lane.folder, sha) {
        w.set_flight(&lane.folder, None); // an edited item is built again
        return Ok(Shipped::Held); // the branch stays; the item is neither shipped nor parked
    }
    let each = ship_each(w, &lane.env, sha); // the tests runner's batch
    if !each.sha.is_empty() {
        let bugs = if lane.env.is_empty() { w.bugs_queued() } else { 0 }; // the feature runner: no push, no release while a bug waits
        if bugs > 0 {
            w.say(&format!("  {} not pushed: {bugs} bugs queued", short(&each.sha)));
            mark::note_held(w, &lane.folder, &each.sha); // shipped again from its record once Bugs are empty
            return Ok(Shipped::Held);
        }
        let landed = match land(w, &lane.env, &each.sha, Some(&lane.folder)) {
            Ok(landed) => landed,
            Err(Some(broke)) => return Err(broke),
            Err(None) => return Ok(Shipped::Unpushed),
        };
        let own = if title.is_empty() { w.subject(&landed) } else { title.to_string() };
        let recorded = || mark::record_of(w, &lane.folder, &landed).map(|record| record.titles); // a commit that followed a held one: both items
        let titles: Vec<String> = each.shipped.or_else(recorded).unwrap_or_else(|| vec![own]).into_iter().filter(|t| !t.is_empty()).collect();
        mark::mark_shipped(w, &lane.folder, &titles, &landed);
    }
    for p in &each.parks {
        if !park(w, &p.sha, &p.why, &p.title) {
            return Ok(Shipped::Stopping);
        }
    }
    Ok(if each.sha.is_empty() { Shipped::Parked } else { Shipped::Shipped })
}

/// `prw-dev run ship <sha> [answer file] [title]`: 0 shipped, 2 parked or a wrong call, 1 held back, not pushed or stopping.
/// The answer file gets the word (the ship beside the next build reads it)
pub fn main(tools: &Path, args: &[String]) -> i32 {
    if !(1..=3).contains(&args.len()) {
        eprintln!("{USAGE}");
        return 2;
    }
    let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    super::world::by_runner();
    let mut w = Real::at(tools, "");
    w.answer = word(1).to_string();
    let lane = w.lane.clone();
    let how = ship(&mut w, &lane, word(0), word(2));
    if !word(1).is_empty() {
        let _ = std::fs::write(word(1), format!("{}\n", how.word()));
    }
    how.exit()
}
