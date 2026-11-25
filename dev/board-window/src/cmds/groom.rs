// `prw-dev run groom <verb> ...`: the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the queue"). The
// twin of what runner/ts/tools/groom.mjs and groomsort.ts were; the order itself is reader/order.rs, the session groomrun.rs.
//
//   groom turn <folder> <queue|bugs> <title>   a runner started that item: its list's turn moves on past it (not for an S docs
//                                          or a 3-day item); the queue folder's items are the list, its name the turn's key
//   groom begin <queues|tools|all>         a groom session starts: that scope's part of state/groom.json afresh, the other scope's kept.
//                                          queues: queue, bugs and refactor; tools: tools; all: every lane (the model sweep's)
//   groom drop <list> <title start> <why>  that session drops an item whose why says it shipped, merged or folded into another (leaves
//                                          outright; a later or parked item is deleted); a real cut is refused (use groom cut)
//   groom cut <list> <title start> <file>  a real cut: parks the item and opens topics/delete-<id>.md from the four lines in <file>
//   groom settle <id> delete|keep|later [<why>]
//                                          carries out the maintainer's pick on topics/delete-<id>.md and marks the topic settled
//   groom move <list> <title start> <queued|later|parked|done|queue|bugs|refactor|tools> <why>
//                                          moves an item between states or lanes, with <why> in queue.log
//   groom words <list> <title start> <file>
//                                          that item's words replaced by the file's, no bold title line (a deleted path fixed); its title,
//                                          tag, needs and Confirmed lines stay
//   groom summary <queues|tools|all>       what that scope's session did, in one line for queue.log
//
//   groom sweep                            the model sweep, when groom-check says one is due (the watchdog starts it); it waits while another groom runs
//   groom <queues|tools> [<Queue|Bugs|Refactor|tools> <title>...]
//                                          the groom session for what is wanted, with the titles a runner just added to that list
//                                          (nothing wanted: none)
//
// state/groom.json: {"at": ISO, "dropped": [{list, title, why, to}], "changed": [{list, title, why, to}]}; to of a drop: "later", "deleted"
// or "left"; of a change: "queued", "later", "parked", "done", a lane word, "reworded" or "topic". state/queue-turns.json:
// {"app": 0, "bugs": 0, ...}: each list's next slot of the six (S S S M M L).
use super::files::{object, update_record, with_lock};
use super::groomcut;
use super::groomrun::{groom_on, real, sweep_then};
use super::told::Told;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::queue::checks::Checks;
use crate::queue::pairs::Pairs;
use crate::queue::Queue;
use crate::reader::items::{is_sha, lanes};
use crate::reader::order::Order;
use crate::reader::Kept;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

pub const ARGS: &str = "turn <folder> <queue|bugs> <title> | begin <queues|tools|all> | drop <queue|bugs|refactor|tools> <title start> <why> | cut <queue|bugs|refactor|tools> <title start> <file> | settle <id> <delete|keep|later> [why] | move <queue|bugs|refactor|tools> <title start> <queued|later|parked|done|queue|bugs|refactor|tools> <why> | words <queue|bugs|refactor|tools> <title start> <file> | summary <queues|tools|all> | sweep | <queues|tools> [<Queue|Bugs|Refactor|tools> <title>...]";
pub const HELP: &str = "the queues kept in order by themselves (the maintainer, 2026-10-07: \"you can even groom the queue\"). turn: a runner started that item, its list's turn moves on. begin, <queues|tools>: a groom session starts, or runs (with the titles a runner just added to that list). sweep: the model sweep when one is due. It waits while another groom runs, then grooms what was added meanwhile. drop: it drops a fold part, a split or a replaced item. cut: parks an item and opens topics/delete-<id>.md. settle: carries out the maintainer's pick on a delete topic. move: moves an item between states or lanes. words: an item's text rewritten from a file. summary: what the session did, in one line for state/queue.log.";

/// The lists a groom session names, by their state names
const LISTS: [&str; 4] = ["queue", "bugs", "refactor", "tools"];

/// The lists one groom session looks at (all: the model sweep's, every lane)
fn scope(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "queues" => Some(&LISTS[..3]),
        "tools" => Some(&LISTS[3..]),
        "all" => Some(&LISTS),
        _ => None,
    }
}

/// A title without the full stops at its end
pub(super) fn chop(title: &str) -> &str {
    title.trim_end_matches('.')
}

/// The list's turn moved on past `title`, an item a runner started. The key is the folder's own (the tools' and the tests' queues have
/// theirs), else the word given; written under the lane's id once state/.lane-ids is there, the other name gone
fn turn(q: &Queue, folder: &str, word: &str, title: &str) -> Told {
    let folder = Path::new(folder);
    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let items = Pairs::at(folder.parent().unwrap_or(folder)).in_dir(name);
    let key = lanes()
        .find(|(f, _)| *f == name)
        .map_or(word, |(_, state)| state);
    let id = lanes()
        .find(|(_, state)| *state == key)
        .map_or(key, |(id, _)| id);
    let state = DevHome::of(&q.tools).join("state");
    let file = state.join("queue-turns.json");
    let mut err = String::new();
    if fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_none()
    {
        let fresh = update_record(&file, |r| {
            *r = lanes().map(|(id, _)| (id.to_string(), json!(0))).collect()
        });
        err = fresh.err().map_or(
            "queue turns: no state/queue-turns.json, starting at the first S\n".to_string(),
            |why| format!("queue turns: {why}\n"),
        );
    }
    let from = Order::saved_turn(&mut Kept::default(), &state, id, key);
    let order = Order {
        items: &items,
        turn: from,
        now: jiff::Timestamp::now(),
    };
    if let Some(next) = order.turn_past(title) {
        let to = if state.join(".lane-ids").exists() {
            id
        } else {
            key
        };
        let wrote = update_record(&file, |r| {
            r.remove(if to == id { key } else { id });
            r.insert(to.to_string(), json!(next));
        });
        if let Err(why) = wrote {
            err.push_str(&format!("queue turns: {why}\n"));
        }
    }
    Told {
        code: 0,
        out: String::new(),
        err,
    }
}

fn record_of(q: &Queue) -> std::path::PathBuf {
    DevHome::of(&q.tools).join("state/groom.json")
}

/// The record afresh for the scope's lists: the other scope's notes stay (its session may be running)
fn begin(q: &Queue, lists: &[&str]) -> Told {
    let done = update_record(&record_of(q), |r| {
        r.insert("at".to_string(), json!(Queue::iso_now()));
        for kind in ["dropped", "changed"] {
            let notes = r
                .get(kind)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let kept = notes
                .into_iter()
                .filter(|n| !n["list"].as_str().is_some_and(|l| lists.contains(&l)))
                .collect();
            r.insert(kind.to_string(), Value::Array(kept));
        }
        r.remove("asks"); // a record from before 2026-11-08 held asks; the groom asks nothing now
    });
    done.map_or_else(
        |why| Told::failed(1, format!("groom begin: {why}")),
        |()| Told::said(String::new()),
    )
}

/// One note at the end of the record's `kind` list: where the item of `list` went and why
pub(super) fn note(q: &Queue, kind: &str, list: &str, title: &str, why: &str, to: &str) {
    let _ = update_record(&record_of(q), |r| {
        r.entry("at").or_insert(json!(""));
        for k in ["dropped", "changed"] {
            r.entry(k).or_insert(json!([]));
        }
        if let Some(notes) = r.get_mut(kind).and_then(Value::as_array_mut) {
            notes.push(json!({"list": list, "title": chop(title), "why": why, "to": to}));
        }
    });
}

/// An item a verb found: its lane's folder, its file name, the state it stands in, its title
pub(super) struct Hit {
    pub(super) lane: &'static str,
    pub(super) name: String,
    pub(super) state: &'static str,
    pub(super) title: String,
}

/// The item of `list` whose title starts so. A whole title in any of queued, later and parked beats a start of one (as queuedir's own
/// verbs do), then queued, later, parked
pub(super) fn seek(q: &Queue, list: &str, start: &str) -> Option<Hit> {
    let lane = lanes().find(|(_, state)| *state == list)?.0;
    [true, false].into_iter().find_map(|exact_only| {
        ["queued", "later", "parked"].into_iter().find_map(|state| {
            let name = q.find(lane, start, state, exact_only)?;
            let title = q.title_in(lane, &name, state);
            Some(Hit {
                lane,
                name,
                state,
                title,
            })
        })
    })
}

/// `change` run on the item `start` of `list` under the queue's lock, as the groom. A refused change is said, kept in queue.log for the
/// board's Errors, and nothing is noted
pub(super) fn changing<T>(
    q: &Queue,
    verb: &str,
    list: &str,
    start: &str,
    change: impl FnOnce(&Hit) -> Result<T, Error>,
) -> Result<(Hit, T), Told> {
    if !q.branch.ensure() {
        return Err(Told::failed(
            1,
            format!(
                "groom {verb}: the queue folder ~/.pr-watch-dev/queue is not there (see queue.log)"
            ),
        ));
    }
    let Some(hit) = seek(q, list, start) else {
        return Err(Told::failed(
            1,
            format!(
                "groom {verb}: no item of {list} starts with {}",
                Checks::py_repr(start)
            ),
        ));
    };
    std::env::set_var("QUEUE_BY", "the groom"); // the move's queue.log line says who
    match with_lock(
        &DevHome::of(&q.tools).join("state/queue-folder.lock.d"),
        || change(&hit),
    )
    .and_then(|went| went)
    {
        Ok(went) => Ok((hit, went)),
        Err(why) => {
            q.not_queued(&format!("queue move: {why}"));
            Err(Told::failed(1, format!("groom {verb}: {why}")))
        }
    }
}

/// Fold parts, splits and shipped items leave as today; a real cut is refused (use `groom cut`)
fn dropped(q: &Queue, list: &str, start: &str, why: &str) -> Told {
    if !Queue::is_replaced(why) {
        return Told::failed(1, "groom drop: a cut, use groom cut".into());
    }
    let done = changing(q, "drop", list, start, |hit| {
        let to = if hit.state == "queued" {
            q.drop(hit.lane, &hit.name, why)?
        } else {
            q.remove(hit.lane, &hit.name, why).map(|()| "deleted")?
        };
        q.branch.save(&format!("dropped: {}", hit.title));
        Ok(to)
    });
    done.map_or_else(
        |told| told,
        |(hit, to)| {
            note(q, "dropped", list, &hit.title, why, to);
            Told::said(format!("dropped from {list}: {}\n", hit.title))
        },
    )
}

/// Moves an item to `queued`, `later`, `parked`, `done`, or another list's lane, with `why` in queue.log
fn moved(q: &Queue, list: &str, start: &str, to: &str, why: &str) -> Told {
    let to_lane = lanes().find(|(_, state)| *state == to).map(|(l, _)| l);
    if !matches!(to, "queued" | "later" | "parked" | "done") && to_lane.is_none() {
        return Told::failed(
            1,
            format!(
                "groom move: to queued, later, parked, done or a list, not {}",
                Checks::py_repr(to)
            ),
        );
    }
    let done = changing(q, "move", list, start, |hit| {
        if matches!(to, "queued" | "later") && hit.state == to {
            return Err(Error::Refused(format!("{} is {to} already", hit.title)));
        }
        match (to, hit.state) {
            ("later", _) => q.later(hit.lane, &hit.name, why),
            ("queued", "later") => q.queue_it(hit.lane, &hit.name),
            ("queued", _) => q.unpark(hit.lane, &hit.name, why),
            ("parked", _) => q.park(hit.lane, &hit.name, why),
            ("done", _) => {
                let mark = why.split_whitespace().next().unwrap_or("");
                if !is_sha(mark) {
                    return Err(Error::Refused(format!(
                        "done needs a commit sha first, not {}",
                        Checks::py_repr(why)
                    )));
                }
                q.done(hit.lane, &hit.name, mark)
            }
            _ => q.move_lane(hit.lane, &hit.name, to_lane.unwrap_or(to), hit.state, why),
        }?;
        q.branch.save(&format!(
            "groom: {}: {} → {to}",
            chop(&hit.title),
            hit.state
        ));
        Ok(())
    });
    done.map_or_else(
        |told| told,
        |(hit, ())| {
            note(q, "changed", list, &hit.title, why, to);
            Told::said(format!(
                "moved in {list}: {}: {} → {to}\n",
                hit.title, hit.state
            ))
        },
    )
}

/// That item's words replaced by the file's, which has no bold title line, so the item keeps its head
fn reworded(q: &Queue, list: &str, start: &str, file: &str) -> Told {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => return Told::failed(1, format!("groom words: {file}: {e}")),
    };
    let done = changing(q, "words", list, start, |hit| {
        q.replace(hit.lane, &hit.name, &text, hit.state)?; // a text that makes no item: nothing committed
        q.branch
            .save(&format!("groom: words of {}", chop(&hit.title)));
        Ok(())
    });
    done.map_or_else(
        |told| told,
        |(hit, ())| {
            note(
                q,
                "changed",
                list,
                &hit.title,
                "words rewritten",
                "reworded",
            );
            Told::said(format!("reworded in {list}: {}\n", hit.title))
        },
    )
}

/// What a scope's groom session did, in one line for queue.log: the cuts and moves that went to later/, those moved to the queue,
/// parked, done or another lane, those deleted (one that left outright counts as deleted), those folded into another (their
/// why starts "folded into"), those cut outright (no `to`), those reworded or sent to a delete topic. Only "to later" and "deleted"
/// show at 0
pub fn summary(record: &Map<String, Value>, lists: &[&str]) -> String {
    let word = |n: &Value, key: &str| n[key].as_str().unwrap_or("").to_string();
    let mine = |kind: &str| -> Vec<Value> {
        let notes = record
            .get(kind)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        notes
            .into_iter()
            .filter(|n| n["list"].as_str().is_some_and(|l| lists.contains(&l)))
            .collect()
    };
    let (dropped, changed) = (mine("dropped"), mine("changed"));
    let is_fold = |n: &&Value| word(n, "why").starts_with("folded into");
    let to = |want: &'static str| move |n: &&Value| n["to"] == want;
    let unfolded: Vec<&Value> = dropped.iter().filter(|n| !is_fold(n)).collect();
    let later: Vec<&Value> = unfolded
        .iter()
        .copied()
        .chain(&changed)
        .filter(to("later"))
        .collect();
    let deleted: Vec<&Value> = unfolded
        .iter()
        .copied()
        .filter(|n| n["to"] == "deleted" || n["to"] == "left")
        .collect();
    let part = |notes: Vec<&Value>, what: &str, always: bool| -> Option<String> {
        let each: Vec<String> = notes
            .iter()
            .map(|n| {
                format!(
                    "{} ({}: {})",
                    word(n, "title"),
                    word(n, "list"),
                    word(n, "why")
                )
            })
            .collect();
        (always || !each.is_empty()).then(|| {
            format!(
                "{} {what}{}{}",
                each.len(),
                if each.is_empty() { "" } else { ": " },
                each.join("; ")
            )
        })
    };
    let parts = [
        part(later, "to later", true),
        part(
            changed.iter().filter(to("queued")).collect(),
            "to queued",
            false,
        ),
        part(
            changed.iter().filter(to("parked")).collect(),
            "parked",
            false,
        ),
        part(changed.iter().filter(to("done")).collect(), "done", false),
        part(
            changed
                .iter()
                .filter(|n| n["to"].as_str().is_some_and(|t| LISTS.contains(&t)))
                .collect(),
            "to another lane",
            false,
        ),
        part(deleted, "deleted", true),
        part(dropped.iter().filter(is_fold).collect(), "folded", false),
        part(
            dropped.iter().filter(|n| n.get("to").is_none()).collect(),
            "cut",
            false,
        ), // no `to`: the runner parks it as cut
        part(
            changed.iter().filter(to("reworded")).collect(),
            "reworded",
            false,
        ),
        part(
            changed.iter().filter(to("topic")).collect(),
            "to a delete topic",
            false,
        ),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// The words after `groom` on the queue `q`: the exit status (0 done, 1 refused or no such item, 2 a wrong call), stdout, stderr
pub fn run_on(q: &Queue, args: &[String]) -> Told {
    let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let list = LISTS.contains(&word(1));
    match (word(0), args.len(), scope(word(1))) {
        ("turn", 4, _) if lanes().any(|(_, state)| state == word(2)) => {
            turn(q, word(1), word(2), word(3))
        }
        ("begin", 2, Some(lists)) => begin(q, lists),
        ("drop", 4, _) if list => dropped(q, word(1), word(2), word(3)),
        ("cut", 4, _) if list => groomcut::cut(q, word(1), word(2), word(3)),
        ("settle", 3 | 4, _) if matches!(word(2), "delete" | "keep" | "later") => {
            groomcut::settle(q, word(1), word(2), word(3))
        }
        ("move", 5, _) if list => moved(q, word(1), word(2), word(3), word(4)),
        ("words", 4, _) if list => reworded(q, word(1), word(2), word(3)),
        ("summary", 2, Some(lists)) => {
            Told::said(format!("{}\n", summary(&object(&record_of(q)), lists)))
        }
        _ => Told::failed(2, format!("usage: prw-dev run groom {ARGS}")),
    }
}

/// `prw-dev run groom <verb> ...`: what the call said; its exit status. `sweep` and `<queues|tools>` run a session in this process and
/// say what they do as they go: exit 0
pub fn main(tools: &Path, args: &[String]) -> i32 {
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["sweep"] => {
            sweep_then(
                &mut real(tools, "all"),
                &mut [&mut real(tools, "queues"), &mut real(tools, "tools")],
            );
        }
        [scope @ ("queues" | "tools")] => {
            groom_on(&mut real(tools, scope), "", &[]);
        }
        [scope @ ("queues" | "tools"), list @ ("Queue" | "Bugs" | "Refactor" | "tools"), _, ..] => {
            groom_on(&mut real(tools, scope), list, &args[2..]);
        }
        _ => return run_on(&Queue::at(tools), args).print(),
    }
    0
}
