// An item out of the queue (twin of `park` in runner/ts/park.ts): its file moves to dev/queue/parked/<lane>/ with the why, its
// build is kept at refs/parked/<slug>, and the queue goes on. The last shipped sha is main's head, so the next item moves onto
// it. Its move is made under the ship lock, which is let go on every way out.
use super::world::Real;
use super::{short, Held, World};
use std::path::Path;

const USAGE: &str = "usage: run-queue.sh park <sha|-> <why> [title] [app|bugs|tests|tools]";

/// `sha` (or "-": no build) parked with `why`. Its item: the one `title` names (the title its build started with, as the
/// "start:" line said it), else the one `sha`'s subject names (a build may rename its item). False when no queued item has
/// either name (said in queue.log; 2026-10-07: the bug runner stopped for 12 h on an item its build had renamed)
pub fn park(w: &mut dyn World, sha: &str, why: &str, title: &str) -> bool {
    let build = short(sha);
    let held = Held::take(w, &format!("park of {build}"), &format!("pushes the park of {build}")); // first: the wait for it can be long
    park_held(&mut *held.0, sha, why, title)
}

/// The park, the ship lock held: the newest main fetched only now
fn park_held(w: &mut dyn World, sha: &str, why: &str, title: &str) -> bool {
    w.fetch();
    let built = sha != "-";
    let subject = if built { w.subject(sha) } else { String::new() };
    let names: Vec<String> = [title.to_string(), subject].into_iter().filter(|n| !n.is_empty()).collect(); // none: it would name the first item
    let parked = if names.is_empty() { None } else { w.queue_parked(&names, why, &short(sha)) };
    let Some((name, slug)) = parked else {
        let first: String = names.first().map(|n| n.chars().take(70).collect()).unwrap_or_default();
        w.say(&format!("  park: no queue item matches \"{first}\""));
        return false;
    };
    if built {
        w.mark_parked(&slug, sha);
    }
    let head = w.main_head();
    w.shipped(&head);
    w.say(&format!("  parked \"{name}\": {why} (dev/queue/parked; the queue goes on)"));
    true
}

/// The words after `park` on the real world: whether it parked and what it said, or none for a wrong call (2 to 4 words)
fn run(tools: &Path, args: &[String], loud: bool) -> Option<(bool, String)> {
    if !(2..=4).contains(&args.len()) {
        return None;
    }
    let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let mut w = Real::at(tools, word(3));
    w.loud = loud;
    let parked = park(&mut w, word(0), word(1), word(2));
    Some((parked, w.said.join("\n")))
}

/// `prw-dev run park <sha|-> <why> [title] [lane]`: 0 parked, 1 no item, 2 a wrong call. The lane is the queue folder of the
/// board's row
pub fn main(tools: &Path, args: &[String]) -> i32 {
    match run(tools, args, true) {
        Some((parked, _)) => i32::from(!parked),
        None => {
            eprintln!("{USAGE}");
            2
        }
    }
}

/// A Park press of the devboard, in the window's own process: what it said, as the error when nothing was parked
pub fn press(tools: &Path, args: &[String]) -> Result<String, String> {
    match run(tools, args, false) {
        Some((true, said)) => Ok(said.trim().to_string()),
        Some((false, said)) => Err(said.trim().to_string()),
        None => Err(USAGE.to_string()),
    }
}
