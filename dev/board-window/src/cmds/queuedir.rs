use super::files::with_lock;
use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::loops::handholds::HandHolds;
use crate::queue::joined::Joined;
use crate::queue::landing::Landing;
use crate::queue::pictures::Waits;
use crate::queue::priority::Priorities;
use crate::queue::specs::Specs;
use crate::queue::Queue;
use crate::reader::itemcosts;
use crate::Error;
use std::path::Path;

pub const VERBS: [&str; 17] = [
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
    "join",
];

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
  prw-dev run queuedir replace-part <lane> <name> <part> <file>  fold part <part> (a bare Part N line) replaced by <file>'s; an unfolded item's whole text: replace
  prw-dev run queuedir drop-part <lane> <name> <part> <why>  fold part <part> out of a fold; an item with no fold parts is refused
                                                      (replace-part and drop-part are refused on an item being built)
  prw-dev run queuedir park <lane> <name> <why>      the item to parked/<lane>/ with its time and why
  prw-dev run queuedir retry <lane> <name> <why>      the item stays queued, high and with 'Retry alone: <why>'
  prw-dev run queuedir unpark <lane> <name>          a parked item back in the lane, parked and cut off, its queued time new
  prw-dev run queuedir later <lane> <name> <why>     the item (queued or parked) to later/<lane>/ with 'Valuable: <why>'
  prw-dev run queuedir move <lane> <name> <to lane>  the item to another lane, queued time, needs and confirmed kept
  prw-dev run queuedir queue-it <lane> <name>        a later item back in the lane, its queued time new
  prw-dev run queuedir picture-yes <lane> <name>     the redrawn picture confirmed, its wait record dropped
  prw-dev run queuedir join <lane> <name> <file>     a new yes joins the item: <file>'s words added to its text, and built in its
                                                      check; until the item is on main (on main: refused; while it goes
                                                      to main: refused, try again). A part whose first line is already
                                                      joined is refused (use queuedir replace). A replace by hand of a
                                                      queued item is handed on the same way
each command that worked prints one line on stdout: what it did
<lane>: app, bugs, tests, tools, refactor";

enum Went {
    Pushed(String),
    NotPushed,
    Refused(String),
}

fn states(how: &str) -> &'static [&'static str] {
    match how {
        "unpark" => &["parked"],
        "move" | "remove" | "drop-part" => &["queued", "later", "parked"],
        "later" => &["queued", "parked"],
        "queue-it" => &["later"],
        "replace" | "replace-part" | "join" => &["queued", "later", "parked", "done"],
        _ => &["queued"],
    }
}

fn saved(q: &Queue, moved: Result<(), Error>, message: &str) -> Went {
    match moved {
        Ok(()) if q.branch.save(message) => Went::Pushed(message.to_string()),
        Ok(()) => Went::NotPushed,
        Err(why) => {
            q.not_queued(&format!("queue move: {why}"));
            Went::Refused(why.to_string())
        }
    }
}

fn picture_yes(q: &Queue, lane: &str, name: &str, state: &str, title: &str) -> Went {
    let state_dir = DevHome::of(&q.tools).join("state");
    let mut waits = match Waits::read_checked(&state_dir) {
        Ok(waits) => waits,
        Err(why) => {
            return Went::Refused(format!(
                "the redrawn pictures of {title} could not be read: {why}"
            ));
        }
    };
    let Some(wait) = waits.remove(name) else {
        return Went::Refused(format!(
            "the redrawn pictures of {title} could not be read: no wait record"
        ));
    };
    let now = Queue::now();
    let lines = wait
        .missing
        .iter()
        .map(|path| format!("Picture: the maintainer, {now}, yes to the redrawn {path}.\n"))
        .collect::<Vec<_>>()
        .concat();
    let done = appended(q, lane, name, state, &lines).map(|()| {
        let _ = Waits::drop(&state_dir, name);
    });
    edited(q, done, &format!("picture: {title}"))
}

fn edited(q: &Queue, done: Result<(), Error>, message: &str) -> Went {
    match done {
        Ok(()) if q.branch.save(message) => Went::Pushed(message.to_string()),
        Ok(()) => Went::NotPushed,
        Err(why) => Went::Refused(why.to_string()),
    }
}

fn synced(q: &Queue) -> Went {
    if let Err(why) = Priorities::of(q).convert() {
        q.not_queued(&format!("queue check: VIP marks not converted: {why}"));
    }
    if q.sync() {
        Went::Pushed("sync: queue folder synced".to_string())
    } else {
        Went::NotPushed
    }
}

fn wanted(how: &str, count: usize) -> bool {
    match how {
        "ensure" | "sync" => count == 1,
        "unpark" | "queue-it" | "picture-yes" => count == 3,
        "fold" => count >= 6,
        "replace" => count == 4 || count == 5,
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
        return Went::Pushed("ensure: queue branch ready".to_string());
    }
    let lock = DevHome::of(&q.tools).join("state/queue-folder.lock.d");
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    with_lock(&lock, || match how {
        "sync" => synced(q),
        "fold" => fold(q, word(1), word(2), word(3), &args[4..]),
        _ => change(q, how, word(1), word(2), word(3), word(4)),
    })
    .unwrap_or_else(|why| Went::Refused(why.to_string()))
}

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

fn words_of(q: &Queue, lane: &str, name: &str, state: &str) -> Result<String, Error> {
    let item = q
        .pairs
        .read(&crate::queue::pairs::Pairs::rel_of(state, lane, name))?;
    Ok(q.pairs.md(&item))
}

fn appended(q: &Queue, lane: &str, name: &str, state: &str, lines: &str) -> Result<(), Error> {
    let mut md = words_of(q, lane, name, state)?;
    if !md.is_empty() && !md.ends_with('\n') {
        md.push('\n');
    }
    md.push_str(lines);
    q.replace(lane, name, &md, state)
}

fn on_main(title: &str) -> Went {
    Went::Refused(format!(
        "queuedir join: '{title}' is on main: write a follow-up item, with no needs"
    ))
}

fn join(q: &Queue, lane: &str, name: &str, state: &str, file: &str) -> Went {
    let title = q.title_in(lane, name, state);
    if state == "done" {
        return on_main(&title);
    }
    let text = match std::fs::read_to_string(file).at(file) {
        Ok(text) => text,
        Err(why) => return Went::Refused(why.to_string()),
    };
    let md = match words_of(q, lane, name, state) {
        Ok(md) => md,
        Err(why) => return Went::Refused(why.to_string()),
    };
    if Joined::has_part(&md, &text) {
        return Went::Refused(format!(
            "queuedir join: '{title}' already holds that part: use queuedir replace to change its words"
        ));
    }
    let done = appended(q, lane, name, state, &Joined::line(&Queue::now(), &text))
        .and_then(|()| handed(q, lane, &title, &text));
    edited(q, done, &format!("joined: {title}"))
}

fn handed(q: &Queue, lane: &str, title: &str, text: &str) -> Result<(), Error> {
    Joined::add(&DevHome::of(&q.tools).join("state"), title, text)?;
    let building = if q.is_building(lane, title) {
        " while it builds"
    } else {
        ""
    };
    q.say(&format!("{lane}: new part joins {title}{building}"));
    Ok(())
}

fn change(q: &Queue, how: &str, lane: &str, start: &str, last: &str, more: &str) -> Went {
    let seek = |exact_only: bool| {
        states(how)
            .iter()
            .find_map(|s| q.find(lane, start, s, exact_only).map(|n| (*s, n)))
    };
    let Some((state, name)) = seek(true).or_else(|| seek(false)) else {
        if how == "join" && q.was_done(lane, start) {
            return on_main(start);
        }
        return Went::Refused(format!("queuedir {how}: no {lane} item '{start}'"));
    };
    let title = q.title_in(lane, &name, state);
    let text = matches!(how, "replace-part" | "drop-part");
    let by_runner = std::env::var("QUEUE_BY").is_ok_and(|v| !v.is_empty());
    if text && state == "queued" && !by_runner && q.is_building(lane, &title) {
        return Went::Refused(format!("queuedir {how}: '{title}' is building now (the last start: line of the {lane} lane names it); change it after the build ends"));
    }
    let new_yes = how == "join" || (how == "replace" && state == "queued" && !by_runner);
    if new_yes && Joined::closed(&DevHome::of(&q.tools).join("state"), &title) {
        return Went::Refused(format!(
            "queuedir {how}: '{title}' is going to main now: try again in a few minutes"
        ));
    }
    let read = |file: &str| std::fs::read_to_string(file).at(file);
    let base = last.rsplit('/').next().unwrap_or(last);
    let ok = |r: Result<String, Error>| r.map(|_| ());
    if matches!(how, "done" | "park") {
        let state = DevHome::of(&q.tools).join("state");
        HandHolds::drop(&state, name.trim_end_matches(".json"));
    }
    match how {
        "replace" => edited(
            q,
            read(last).and_then(|mut text| {
                if by_runner {
                    text = Joined::kept(&words_of(q, lane, &name, state)?, text);
                }
                q.replace(lane, &name, &text, state)?;
                if !new_yes {
                    return Ok(());
                }
                let whole =
                    format!("the item's whole new text, build what the commit lacks:\n{text}");
                handed(q, lane, &title, &whole)
            }),
            &if more.is_empty() {
                format!("rewritten: {title}")
            } else {
                format!("part: {title} ({more})")
            },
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
                ok(Landing::of(q).done_or_park(lane, &name, last)),
                &format!("done: {title} ({last})"),
            );
            if !matches!(first, Went::Pushed(_)) {
                return first;
            }
            itemcosts::shipped_now(&q.tools, &name);
            let specs = Specs(q).names(&crate::queue::pairs::Pairs::rel_of("done", lane, &name));
            let back = q.shipped(lane, &name, &title);
            let freed = if back.is_empty() {
                String::new()
            } else {
                format!(" · {} back in the queue", back.len())
            };
            let went = q.branch.save(&format!("shipped: {title}{freed}"));
            if went {
                Specs(q).drop(&specs, &title);
            }
            if went {
                Went::Pushed(format!("done: {title} ({last})"))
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
        "picture-yes" => picture_yes(q, lane, &name, state, &title),
        "join" => join(q, lane, &name, state, last),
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

pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
    run_on(&Queue::at(tools), args)
}

pub fn run_on(q: &Queue, args: &[String]) -> Result<String, Error> {
    match go(q, args) {
        Went::Pushed(line) => Ok(line),
        Went::NotPushed => Err(Error::Failed(
            "queuedir: committed here, not on origin: queue.log says why".to_string(),
        )),
        Went::Refused(why) => Err(Error::Refused(why)),
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    match go(&Queue::at(tools), args) {
        Went::Pushed(line) => {
            println!("{line}");
            let by_runner = std::env::var("QUEUE_BY").is_ok_and(|v| !v.is_empty());
            let lane = args.get(1).map_or("", String::as_str);
            if !by_runner
                && args.first().map(String::as_str) == Some("done")
                && matches!(lane, "app" | "bugs" | "refactor")
            {
                let ship = crate::ship::world::Real::at(tools, "");
                crate::ship::release::ReleaseCut::after_hand_done(&ship, lane);
            }
            0
        }
        Went::Refused(why) => {
            eprintln!("{why}");
            1
        }
        Went::NotPushed => 1,
    }
}
