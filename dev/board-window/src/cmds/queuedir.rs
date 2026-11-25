// `prw-dev run queuedir <verb> ...`, the queue folder by hand and for the runner (the twin of runner/ts/queuedir.mjs's `run`): the verbs that
// move an item between the folder's folders, the verbs that make an item from text (replace, replace-part, drop-part, fold) and
// sync. One commit on branch `queue`, pushed at once, one lock for the whole call (state/queue-folder.lock.d, the one every writer of the folder takes).
// Exit 0 when the change is on origin; 1 with one line on stderr for a refusal or a wrong call; 1 with no line when the push failed
// (queue.log says why).
use super::files::with_lock;
use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::queue::pictures::Waits;
use crate::queue::specs::Specs;
use crate::queue::Queue;
use crate::Error;
use std::path::Path;

/// The verbs this runs
pub const VERBS: [&str; 16] = [
    "ensure",
    "sync",
    "done",
    "fold",
    "drop",
    "remove",
    "replace",
    "replace-part",
    "drop-part",
    "park",
    "retry",
    "unpark",
    "later",
    "move",
    "queue-it",
    "picture-yes",
];

/// The wrong-call text, as queuedir.mjs said it
pub const USAGE: &str = "queuedir: the queue as a folder of item files (~/.pr-watch-dev/queue/<lane>/<id>.json and ~/.pr-watch-dev/queue/items/<id>.md)
  prw-dev run queuedir ensure                        the worktree there
  prw-dev run queuedir sync                          files written by hand committed, branch pulled and pushed
  prw-dev run queuedir done <lane> <name> <sha>      the item to done/<lane>/ with its sha
                                                      then it leaves the disk (git keeps it), frees the items that waited for it and deletes its
                                                      spec files (dev/specs/) that no other item and no file names, in a commit on main
  prw-dev run queuedir fold <lane> <size> <title> <id> <id>...  queued items folded into one: their texts in order, the earliest time,
                                                      the needs on a part now on the fold (refused on one being built)
  prw-dev run queuedir drop <lane> <name> <why>      the item to later/<lane>/ when it has a Valuable line, else deleted
                                                      (git keeps it); one that shipped, is done, passes on main, merged or
                                                      was replaced leaves outright
  prw-dev run queuedir remove <lane> <name> <word>   parked: the item deleted (queued, later or parked); another
                                                      word cuts a queued one as drop does; <word> starts the commit's line
  prw-dev run queuedir replace <lane> <name> <file> [sha]  the item's whole text replaced by <file>'s (a part built; queued, later, parked or done)
  prw-dev run queuedir replace-part <lane> <name> <part> <file>  one part's text replaced by <file>'s (queued, later, parked or done)
  prw-dev run queuedir drop-part <lane> <name> <part> <why>  one part out of a fold, its file removed; the last part is refused
                                                      (replace, replace-part and drop-part are refused on an item being built)
  prw-dev run queuedir park <lane> <name> <why>      the item to parked/<lane>/ with its time and why
  prw-dev run queuedir retry <lane> <name> <why>      the item stays queued, marked VIP and 'Retry alone: <why>'
  prw-dev run queuedir unpark <lane> <name>          a parked item back in the lane, parked and cut off, its queued time new
  prw-dev run queuedir later <lane> <name> <why>     the item (queued or parked) to later/<lane>/ with 'Valuable: <why>'
  prw-dev run queuedir move <lane> <name> <to lane>  the item to another lane, queued time, needs and confirmed kept
  prw-dev run queuedir queue-it <lane> <name>        a later item back in the lane, its queued time new
  prw-dev run queuedir picture-yes <lane> <name>     the redrawn picture confirmed, its wait record dropped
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
        "replace" | "replace-part" => &["queued", "later", "parked", "done"],
        "drop-part" => &["queued", "later", "parked"],
        _ => &["queued"],
    }
}

/// A move's result saved: a refused move is said for the board's Errors too, nothing is committed
fn saved(q: &Queue, moved: Result<(), Error>, message: &str) -> Went {
    match moved {
        Ok(()) if q.branch.save(message) => Went::Pushed,
        Ok(()) => Went::NotPushed,
        Err(why) => {
            q.not_queued(&format!("queue move: {why}"));
            Went::Refused(why.to_string())
        }
    }
}

/// An edit's result saved: a refusal is said on stderr only, nothing is committed
fn edited(q: &Queue, done: Result<(), Error>, message: &str) -> Went {
    match done {
        Ok(()) if q.branch.save(message) => Went::Pushed,
        Ok(()) => Went::NotPushed,
        Err(why) => Went::Refused(why.to_string()),
    }
}

/// How many words a verb takes, the verb itself counted
fn wanted(how: &str, count: usize) -> bool {
    match how {
        "ensure" | "sync" => count == 1,
        "unpark" | "queue-it" | "picture-yes" => count == 3,
        "fold" => count >= 6,
        "replace" => count == 4 || count == 5, // replace may name its commit
        "replace-part" | "drop-part" => count == 5,
        _ => count == 4,
    }
}

fn go(q: &Queue, args: &[String]) -> Went {
    let Some(how) = args
        .first()
        .map(String::as_str)
        .filter(|h| VERBS.contains(h))
    else {
        return Went::Refused(USAGE.to_string());
    };
    if !q.branch.ensure() {
        return Went::NotPushed;
    }
    let lane_ok = matches!(how, "ensure" | "sync")
        || args
            .get(1)
            .is_some_and(|l| crate::reader::items::lanes().any(|(k, _)| k == l));
    if !wanted(how, args.len()) || !lane_ok {
        return Went::Refused(USAGE.to_string());
    }
    if how == "ensure" {
        return Went::Pushed;
    }
    let lock = DevHome::of(&q.tools).join("state/queue-folder.lock.d");
    let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    with_lock(&lock, || match how {
        "sync" if q.sync() => Went::Pushed,
        "sync" => Went::NotPushed,
        "fold" => fold(q, word(1), word(2), word(3), &args[4..]),
        _ => change(q, how, word(1), word(2), word(3), word(4)),
    })
    .unwrap_or_else(|why| Went::Refused(why.to_string()))
}

/// `fold <lane> <size> <title> <id> <id>...` with the lock held
fn fold(q: &Queue, lane: &str, size: &str, title: &str, asked: &[String]) -> Went {
    let mut ids = vec![];
    for a in asked {
        match q.find(lane, a, "queued", true) {
            Some(id) => ids.push(id),
            None => return Went::Refused(format!("queuedir fold: no {lane} item '{a}'")),
        }
    }
    let names: Vec<&str> = ids.iter().map(String::as_str).collect();
    edited(
        q,
        q.fold(lane, size, title, &names).map(|_| ()),
        &format!("fold: {title} ({} parts)", ids.len()),
    )
}

/// One verb with the lock held: find the item, change it, commit and push. `last` and `more` are the words after the item's name
fn change(q: &Queue, how: &str, lane: &str, start: &str, last: &str, more: &str) -> Went {
    let seek = |exact_only: bool| {
        states(how)
            .iter()
            .find_map(|s| q.find(lane, start, s, exact_only).map(|n| (*s, n)))
    };
    let Some((state, name)) = seek(true).or_else(|| seek(false)) else {
        // a whole name or title in any folder beats a start of one
        return Went::Refused(format!("queuedir {how}: no {lane} item '{start}'"));
    };
    let title = q.title_in(lane, &name, state);
    let text = matches!(how, "replace" | "replace-part" | "drop-part");
    let by_runner = std::env::var("QUEUE_BY").is_ok_and(|v| !v.is_empty()); // the runner's own replace (it marks a part built) goes
    if text && state == "queued" && !by_runner && q.is_building(lane, &title) {
        return Went::Refused(format!("queuedir {how}: '{title}' is building now (the last start: line of the {lane} lane names it); change it after the build ends"));
    }
    let read = |file: &str| std::fs::read_to_string(file).at(file);
    let base = last.rsplit('/').next().unwrap_or(last);
    let ok = |r: Result<String, Error>| r.map(|_| ());
    match how {
        "replace" => edited(
            q,
            read(last).and_then(|t| q.replace(lane, &name, &t, state)),
            &format!(
                "part: {title}{}",
                if more.is_empty() {
                    String::new()
                } else {
                    format!(" ({more})")
                }
            ),
        ),
        "replace-part" => edited(
            q,
            read(more).and_then(|t| q.replace_part(lane, &name, last, &t, state)),
            &format!("words: {title} ({base})"),
        ),
        "drop-part" => {
            let dropped = q.drop_part(lane, &name, last, state);
            if dropped.is_ok() {
                q.say(&format!(
                    "{lane}: {title}: part {base} dropped ({more}) by {}",
                    crate::queue::Queue::by()
                ));
            }
            edited(
                q,
                dropped,
                &format!("part dropped: {title} ({base}: {more})"),
            )
        }
        "unpark" => saved(
            q,
            ok(q.unpark(lane, &name, "unparked")),
            &format!("unparked: {title}"),
        ),
        "done" => {
            let first = saved(
                q,
                ok(q.done(lane, &name, last)),
                &format!("done: {title} ({last})"),
            ); // two commits: the done file first
            if !matches!(first, Went::Pushed) {
                return first; // a done commit that did not go: the files stay
            }
            let specs = Specs(q).names(&crate::queue::pairs::Pairs::rel_of("done", lane, &name)); // its spec files, named in its text, read before the text leaves
            let back = q.shipped(lane, &name, &title); // then gone from the disk, the waiting freed
            let freed = if back.is_empty() {
                String::new()
            } else {
                format!(" · {} back in the queue", back.len())
            };
            let went = q.branch.save(&format!("shipped: {title}{freed}"));
            if went {
                Specs(q).drop(&specs, &title); // then the spec files no other item and no file names, deleted from main
            }
            if went {
                Went::Pushed
            } else {
                Went::NotPushed
            }
        }
        "park" => saved(
            q,
            ok(q.park(lane, &name, last)),
            &format!("parked: {title}"),
        ),
        "retry" => saved(
            q,
            ok(q.retry(lane, &name, last)),
            &format!("retry alone: {title}"),
        ),
        "later" => saved(
            q,
            ok(q.later(lane, &name, last)),
            &format!("later: {title}"),
        ),
        "move" => saved(
            q,
            ok(q.move_lane(lane, &name, last, state, "")),
            &format!("moved: {title} ({lane} to {last})"),
        ),
        "queue-it" => saved(
            q,
            ok(q.queue_it(lane, &name)),
            &format!("queued again: {title}"),
        ),
        "picture-yes" => {
            let state_dir = DevHome::of(&q.tools).join("state");
            let missing = Waits::read(&state_dir)
                .remove(&name)
                .map(|w| w.missing)
                .unwrap_or_default();
            let now = Queue::now();
            let done = q
                .pairs
                .read(&crate::queue::pairs::Pairs::rel_of(state, lane, &name))
                .and_then(|item| {
                    let mut md = q.pairs.md(&item);
                    if !md.is_empty() && !md.ends_with('\n') {
                        md.push('\n');
                    }
                    for path in &missing {
                        md.push_str(&format!(
                            "Picture: the maintainer, {now}, yes to the redrawn {path}.\n"
                        ));
                    }
                    q.replace(lane, &name, &md, state)?;
                    let _ = Waits::drop(&state_dir, &name);
                    Ok(())
                });
            edited(q, done, &format!("picture: {title}"))
        }
        "drop" => saved(
            q,
            q.drop(lane, &name, last).map(|_| ()),
            &format!("cut: {title}"),
        ),
        _ => {
            let gone = if last == "parked" || state != "queued" {
                q.remove(lane, &name, "removed")
            } else {
                q.drop(lane, &name, last).map(|_| ())
            };
            saved(q, gone, &format!("{last}: {title}"))
        }
    }
}

/// The board's press: the words after `queuedir`; the program's words, or why not
pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
    run_on(&Queue::at(tools), args)
}

/// The same on a queue whose fields the caller filled (the tests set no environment)
pub fn run_on(q: &Queue, args: &[String]) -> Result<String, Error> {
    match go(q, args) {
        Went::Pushed => Ok(String::new()),
        Went::NotPushed => Err(Error::Failed(
            "queuedir: committed here, not on origin: queue.log says why".to_string(),
        )),
        Went::Refused(why) => Err(Error::Refused(why)),
    }
}

/// `prw-dev run queuedir <verb> ...`: 0 when the change is on origin, else 1
pub fn main(tools: &Path, args: &[String]) -> i32 {
    match go(&Queue::at(tools), args) {
        Went::Pushed => 0,
        Went::Refused(why) => {
            eprintln!("{why}");
            1
        }
        Went::NotPushed => 1,
    }
}
