// `run-queue.sh queuedir <verb> ...`, the verbs that move an item between the queue folder's folders (the twin of the same verbs
// of runner/ts/queuedir.mjs; the verbs that make an item from text stay in node until the second slice): one commit on branch
// `queue`, pushed at once, one lock for the whole call (state/queue-folder.lock.d, the one node takes too). Exit 0 when the change
// is on origin; 1 with one line on stderr for a refusal or a wrong call; 1 with no line when the push failed (queue.log says why).
use super::files::with_lock;
use crate::queue::Queue;
use std::path::Path;

/// The verbs this runs; any other is node's
pub const MOVES: [&str; 11] = ["ensure", "done", "drop", "remove", "park", "unpark", "retry", "pin", "later", "move", "queue-it"];

/// The wrong-call text, as queuedir.mjs says it
pub const USAGE: &str = "queuedir: the queue as a folder of item files (dev/queue/<lane>/<id>.json and dev/queue/items/<id>.md)
  run-queue.sh queuedir ensure                        the worktree there
  run-queue.sh queuedir done <lane> <name> <sha>      the item to done/<lane>/ with its sha
                                                      then it leaves the disk (git keeps it) and frees the items that waited for it
  run-queue.sh queuedir drop <lane> <name> <why>      the item to later/<lane>/ when it has a Valuable line, else deleted
                                                      (git keeps it); one that shipped, is done, passes on main, merged or
                                                      was replaced leaves outright
  run-queue.sh queuedir remove <lane> <name> <word>   parked: the item deleted (queued, later or parked); another
                                                      word cuts a queued one as drop does; <word> starts the commit's line
  run-queue.sh queuedir park <lane> <name> <why>      the item to parked/<lane>/ with its time and why
  run-queue.sh queuedir retry <lane> <name> <why>      the item stays queued, pinned first, marked 'Retry alone: <why>'
  run-queue.sh queuedir pin <lane> <name> <why>        the queued item first in its lane, pinned (refused while it builds)
  run-queue.sh queuedir unpark <lane> <name>          a parked item back in the lane, parked and cut off, its queued time new
  run-queue.sh queuedir later <lane> <name> <why>     the item (queued or parked) to later/<lane>/ with 'Valuable: <why>'
  run-queue.sh queuedir move <lane> <name> <to lane>  the item to another lane, queued time, needs, confirmed and pins kept
  run-queue.sh queuedir queue-it <lane> <name>        a later item back in the lane, its queued time new
<lane>: app, bugs, tests, tools, refactor";

/// How a call ended
enum Went {
    Pushed,
    NotPushed,
    Refused(String),
}

/// Where a verb looks for its item, in this order
fn states(how: &str) -> &'static [&'static str] {
    match how {
        "unpark" => &["parked"],
        "move" | "remove" => &["queued", "later", "parked"],
        "later" => &["queued", "parked"],
        "queue-it" => &["later"],
        _ => &["queued"],
    }
}

/// A move's result saved: a refused move is said for the board's Errors too, nothing is committed
fn saved(q: &Queue, moved: Result<(), String>, message: &str) -> Went {
    match moved {
        Ok(()) if q.save(message) => Went::Pushed,
        Ok(()) => Went::NotPushed,
        Err(why) => {
            q.not_queued(&format!("queue move: {why}"));
            Went::Refused(why)
        }
    }
}

fn go(q: &Queue, args: &[String]) -> Option<Went> {
    let how = args.first().map(String::as_str).filter(|h| MOVES.contains(h))?;
    if !q.ensure() {
        return Some(Went::NotPushed);
    }
    let wanted = if how == "ensure" { 1 } else if matches!(how, "unpark" | "queue-it") { 3 } else { 4 };
    if args.len() != wanted || (how != "ensure" && !crate::reader::items::lanes().any(|(l, _)| l == args[1])) {
        return Some(Went::Refused(USAGE.to_string()));
    }
    if how == "ensure" {
        return Some(Went::Pushed);
    }
    let (lane, start, last) = (args[1].as_str(), args[2].as_str(), args.get(3).map(String::as_str).unwrap_or(""));
    let lock = q.tools.join("state/queue-folder.lock.d");
    Some(with_lock(&lock, || change(q, how, lane, start, last)).unwrap_or_else(Went::Refused))
}

/// One verb with the lock held: find the item, move it, commit and push
fn change(q: &Queue, how: &str, lane: &str, start: &str, last: &str) -> Went {
    let seek = |exact_only: bool| states(how).iter().find_map(|s| q.find(lane, start, s, exact_only).map(|n| (*s, n)));
    let Some((state, name)) = seek(true).or_else(|| seek(false)) else { // a whole name or title in any folder beats a start of one
        return Went::Refused(format!("queuedir {how}: no {lane} item '{start}'"));
    };
    let title = q.title_in(lane, &name, state);
    let ok = |r: Result<String, String>| r.map(|_| ());
    match how {
        "unpark" => saved(q, ok(q.unpark(lane, &name, "unparked")), &format!("unparked: {title}")),
        "done" => {
            let first = saved(q, ok(q.done(lane, &name, last)), &format!("done: {title} ({last})")); // two commits: the done file first
            if !matches!(first, Went::Pushed) {
                return first; // a done commit that did not go: the files stay
            }
            let back = q.shipped(lane, &name, &title); // then gone from the disk, the waiting freed
            let freed = if back.is_empty() { String::new() } else { format!(" · {} back in the queue", back.len()) };
            if q.save(&format!("shipped: {title}{freed}")) { Went::Pushed } else { Went::NotPushed }
        }
        "park" => saved(q, ok(q.park(lane, &name, last)), &format!("parked: {title}")),
        "retry" => saved(q, ok(q.retry(lane, &name, last)), &format!("retry alone: {title}")),
        "pin" if q.is_building(lane, &title) => Went::Refused(format!("queuedir pin: '{title}' is building now")),
        "pin" => saved(q, ok(q.pin(lane, &name, last)), &format!("pinned: {title}")),
        "later" => saved(q, ok(q.later(lane, &name, last)), &format!("later: {title}")),
        "move" => saved(q, ok(q.move_lane(lane, &name, last, state)), &format!("moved: {title} ({lane} to {last})")),
        "queue-it" => saved(q, ok(q.queue_it(lane, &name)), &format!("queued again: {title}")),
        "drop" => saved(q, q.drop(lane, &name, last), &format!("cut: {title}")),
        _ => {
            let gone = if last == "parked" || state != "queued" { q.remove(lane, &name) } else { q.drop(lane, &name, last) };
            saved(q, gone, &format!("{last}: {title}"))
        }
    }
}

/// The board's press: none for a verb that is node's
pub fn run(tools: &Path, args: &[String]) -> Option<Result<String, String>> {
    run_on(&Queue::at(tools), args)
}

/// The same on a queue whose fields the caller filled (the tests set no environment)
pub fn run_on(q: &Queue, args: &[String]) -> Option<Result<String, String>> {
    Some(match go(q, args)? {
        Went::Pushed => Ok(String::new()),
        Went::NotPushed => Err("queuedir: committed here, not on origin: queue.log says why".to_string()),
        Went::Refused(why) => Err(why),
    })
}

/// `prw-dev run queuedir <verb> ...` for a verb in MOVES: 0 when the change is on origin, else 1
pub fn main(tools: &Path, args: &[String]) -> i32 {
    match go(&Queue::at(tools), args) {
        Some(Went::Pushed) => 0,
        Some(Went::Refused(why)) => {
            eprintln!("{why}");
            1
        }
        _ => 1,
    }
}
