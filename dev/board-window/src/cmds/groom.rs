// `prw-dev run groom <verb> ...`: the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the queue"). The
// twin of what runner/ts/tools/groom.mjs and groomsort.ts were; the order itself is reader/order.rs, the session groomrun.rs.
//
//   groom turn <folder> <queue|bugs> <title>   a runner started that item: its list's turn moves on past it (not for a pinned, an S docs
//                                          or a 3-day item); the queue folder's items are the list, its name the turn's key
//   groom begin <queues|tools|all>         a groom session starts: that scope's part of state/groom.json afresh, the other scope's kept.
//                                          queues: queue, bugs and refactor; tools: tools; all: every lane (the model sweep's)
//   groom drop <list> <title start> <why>  that session drops an item it proved shipped or there twice: its file on `queue`, to later/
//                                          when it has a Valuable line, else deleted (git keeps it); shipped, done or replaced leaves
//                                          outright; a later or parked item is deleted
//   groom move <list> <title start> <queued|later> <why>
//                                          a later or parked item whose reason is gone back to the queue, or a queued one that disagrees
//                                          with a decision to later
//   groom words <list> <title start> <file>
//                                          that item's words replaced by the file's, no bold title line (a deleted path fixed); its title,
//                                          tag, needs and Confirmed lines stay
//   groom summary <queues|tools|all>       what that scope's session did, in one line for queue.log
//
//   groom sweep                            the model sweep, when groom-check says one is due (the watchdog starts it)
//   groom <queues|tools> [<Queue|Bugs|Refactor|tools> <title>...]
//                                          the groom session for what is wanted, with the titles a runner just added to that list
//                                          (nothing wanted: none)
//
// state/groom.json: {"at": ISO, "dropped": [{list, title, why, to}], "changed": [{list, title, why, to}]}; to of a drop: "later", "deleted"
// or "left"; of a change: "queued", "later" or "reworded". state/queue-turns.json: {"app": 0, "bugs": 0, ...}: each list's next slot of
// the six (S S S M M L).
use super::files::{object, update_record, with_lock};
use super::groomrun::{groom_on, real, sweep_on};
use super::told::{failed, print, said, Told};
use crate::error::Error;
use crate::queue::checks::py_repr;
use crate::queue::pair::pairs_in;
use crate::queue::{iso_now, Queue};
use crate::reader::items::lanes;
use crate::reader::{order, Kept};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

pub const ARGS: &str = "turn <folder> <queue|bugs> <title> | begin <queues|tools|all> | drop <queue|bugs|refactor|tools> <title start> <why> | move <queue|bugs|refactor|tools> <title start> <queued|later> <why> | words <queue|bugs|refactor|tools> <title start> <file> | summary <queues|tools|all> | sweep | <queues|tools> [<Queue|Bugs|Refactor|tools> <title>...]";
pub const HELP: &str = "the queues kept in order by themselves (the maintainer, 2026-10-07: \"you can even groom the queue\"). turn: a runner started that item, its list's turn moves on. begin, <queues|tools>: a groom session starts, or runs (with the titles a runner just added to that list). sweep: the model sweep, when one is due. drop: it drops an item it proved shipped or there twice. move: a later or parked item back to the queue, or a queued one to later. words: an item's text rewritten from a file. summary: what the session did, in one line for state/queue.log.";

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
fn chop(title: &str) -> &str {
    title.trim_end_matches('.')
}

/// The list's turn moved on past `title`, an item a runner started. The key is the folder's own (the tools' and the tests' queues have
/// theirs), else the word given; written under the lane's id once state/.lane-ids is there, the other name gone
fn turn(q: &Queue, folder: &str, word: &str, title: &str) -> Told {
    let folder = Path::new(folder);
    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let items = pairs_in(folder.parent().unwrap_or(folder), name);
    let key = lanes().find(|(f, _)| *f == name).map_or(word, |(_, state)| state);
    let id = lanes().find(|(_, state)| *state == key).map_or(key, |(id, _)| id);
    let state = q.tools.join("state");
    let file = state.join("queue-turns.json");
    let mut err = String::new();
    if fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_none() {
        let fresh = update_record(&file, |r| *r = lanes().map(|(id, _)| (id.to_string(), json!(0))).collect());
        err = fresh.err().map_or("queue turns: no state/queue-turns.json, starting at the first S\n".to_string(), |why| format!("queue turns: {why}\n"));
    }
    let from = order::turn(&mut Kept::default(), &state, id, key);
    if let Some(next) = order::turn_past(&items, from, title, jiff::Timestamp::now()) {
        let to = if state.join(".lane-ids").exists() { id } else { key };
        let wrote = update_record(&file, |r| {
            r.remove(if to == id { key } else { id });
            r.insert(to.to_string(), json!(next));
        });
        if let Err(why) = wrote {
            err.push_str(&format!("queue turns: {why}\n"));
        }
    }
    (0, String::new(), err)
}

fn record_of(q: &Queue) -> std::path::PathBuf {
    q.tools.join("state/groom.json")
}

/// The record afresh for the scope's lists: the other scope's notes stay (its session may be running)
fn begin(q: &Queue, lists: &[&str]) -> Told {
    let done = update_record(&record_of(q), |r| {
        r.insert("at".to_string(), json!(iso_now()));
        for kind in ["dropped", "changed"] {
            let notes = r.get(kind).and_then(Value::as_array).cloned().unwrap_or_default();
            let kept = notes.into_iter().filter(|n| !n["list"].as_str().is_some_and(|l| lists.contains(&l))).collect();
            r.insert(kind.to_string(), Value::Array(kept));
        }
        r.remove("asks"); // a record from before 2026-11-08 held asks; the groom asks nothing now
    });
    done.map_or_else(|why| failed(1, format!("groom begin: {why}")), |()| said(String::new()))
}

/// One note at the end of the record's `kind` list: where the item of `list` went and why
fn note(q: &Queue, kind: &str, list: &str, title: &str, why: &str, to: &str) {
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
struct Hit {
    lane: &'static str,
    name: String,
    state: &'static str,
    title: String,
}

/// The item of `list` whose title starts so. A whole title in any of queued, later and parked beats a start of one (as queuedir's own
/// verbs do), then queued, later, parked
fn seek(q: &Queue, list: &str, start: &str) -> Option<Hit> {
    let lane = lanes().find(|(_, state)| *state == list)?.0;
    [true, false].into_iter().find_map(|exact_only| {
        ["queued", "later", "parked"].into_iter().find_map(|state| {
            let name = q.find(lane, start, state, exact_only)?;
            let title = q.title_in(lane, &name, state);
            Some(Hit { lane, name, state, title })
        })
    })
}

/// `change` run on the item `start` of `list` under the queue's lock, as the groom. A refused change is said, kept in queue.log for the
/// board's Errors, and nothing is noted
fn changing<T>(q: &Queue, verb: &str, list: &str, start: &str, change: impl FnOnce(&Hit) -> Result<T, Error>) -> Result<(Hit, T), Told> {
    if !q.ensure() {
        return Err(failed(1, format!("groom {verb}: the queue folder dev/queue is not there (see queue.log)")));
    }
    let Some(hit) = seek(q, list, start) else { return Err(failed(1, format!("groom {verb}: no item of {list} starts with {}", py_repr(start)))) };
    std::env::set_var("QUEUE_BY", "the groom"); // the move's queue.log line says who
    match with_lock(&q.tools.join("state/queue-folder.lock.d"), || change(&hit)).and_then(|went| went) {
        Ok(went) => Ok((hit, went)),
        Err(why) => {
            q.not_queued(&format!("queue move: {why}"));
            Err(failed(1, format!("groom {verb}: {why}")))
        }
    }
}

/// A queued item goes to later/ when it is valuable, else it is deleted (git keeps it); shipped, done or replaced leaves outright; a
/// later or parked one is deleted
fn dropped(q: &Queue, list: &str, start: &str, why: &str) -> Told {
    let done = changing(q, "drop", list, start, |hit| {
        let to = if hit.state == "queued" { q.drop(hit.lane, &hit.name, why)? } else { q.remove(hit.lane, &hit.name, why).map(|()| "deleted")? };
        q.save(&format!("dropped: {}", hit.title));
        Ok(to)
    });
    done.map_or_else(|told| told, |(hit, to)| {
        note(q, "dropped", list, &hit.title, why, to);
        said(format!("dropped from {list}: {}\n", hit.title))
    })
}

/// A later or parked item back in the queue, or a queued one to later/ with `why` as its Valuable line
fn moved(q: &Queue, list: &str, start: &str, to: &str, why: &str) -> Told {
    if to != "queued" && to != "later" {
        return failed(1, format!("groom move: to queued or later, not {}", py_repr(to)));
    }
    let done = changing(q, "move", list, start, |hit| {
        if hit.state == to {
            return Err(Error::Refused(format!("{} is {to} already", hit.title)));
        }
        match (to, hit.state) {
            ("later", _) => q.later(hit.lane, &hit.name, why),
            (_, "later") => q.queue_it(hit.lane, &hit.name),
            _ => q.unpark(hit.lane, &hit.name, why),
        }?;
        q.save(&format!("groom: {}: {} → {to}", chop(&hit.title), hit.state));
        Ok(())
    });
    done.map_or_else(|told| told, |(hit, ())| {
        note(q, "changed", list, &hit.title, why, to);
        said(format!("moved in {list}: {}: {} → {to}\n", hit.title, hit.state))
    })
}

/// That item's words replaced by the file's, which has no bold title line, so the item keeps its head
fn reworded(q: &Queue, list: &str, start: &str, file: &str) -> Told {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => return failed(1, format!("groom words: {file}: {e}")),
    };
    let done = changing(q, "words", list, start, |hit| {
        q.replace(hit.lane, &hit.name, &text, hit.state)?; // a text that makes no item: nothing committed
        q.save(&format!("groom: words of {}", chop(&hit.title)));
        Ok(())
    });
    done.map_or_else(|told| told, |(hit, ())| {
        note(q, "changed", list, &hit.title, "words rewritten", "reworded");
        said(format!("reworded in {list}: {}\n", hit.title))
    })
}

/// What a scope's groom session did, in one line for queue.log: the cuts and moves that went to later/, those moved to the queue, those
/// deleted (one that left outright counts as deleted), those folded into another (their why starts "folded into"), those cut through an
/// inbox (no `to`), those reworded. The moved-to-queued, folded, cut and reworded parts show only above 0
pub fn summary(record: &Map<String, Value>, lists: &[&str]) -> String {
    let word = |n: &Value, key: &str| n[key].as_str().unwrap_or("").to_string();
    let mine = |kind: &str| -> Vec<Value> {
        let notes = record.get(kind).and_then(Value::as_array).cloned().unwrap_or_default();
        notes.into_iter().filter(|n| n["list"].as_str().is_some_and(|l| lists.contains(&l))).collect()
    };
    let (dropped, changed) = (mine("dropped"), mine("changed"));
    let is_fold = |n: &&Value| word(n, "why").starts_with("folded into");
    let to = |want: &'static str| move |n: &&Value| n["to"] == want;
    let unfolded: Vec<&Value> = dropped.iter().filter(|n| !is_fold(n)).collect();
    let later: Vec<&Value> = unfolded.iter().copied().chain(&changed).filter(to("later")).collect();
    let deleted: Vec<&Value> = unfolded.iter().copied().filter(|n| n["to"] == "deleted" || n["to"] == "left").collect();
    let part = |notes: Vec<&Value>, what: &str, always: bool| -> Option<String> {
        let each: Vec<String> = notes.iter().map(|n| format!("{} ({}: {})", word(n, "title"), word(n, "list"), word(n, "why"))).collect();
        (always || !each.is_empty()).then(|| format!("{} {what}{}{}", each.len(), if each.is_empty() { "" } else { ": " }, each.join("; ")))
    };
    let parts = [
        part(later, "to later", true),
        part(changed.iter().filter(to("queued")).collect(), "to queued", false),
        part(deleted, "deleted", true),
        part(dropped.iter().filter(is_fold).collect(), "folded", false),
        part(dropped.iter().filter(|n| n.get("to").is_none()).collect(), "cut", false), // through an inbox: the runner parks it as cut
        part(changed.iter().filter(to("reworded")).collect(), "reworded", false),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// The words after `groom` on the queue `q`: the exit status (0 done, 1 refused or no such item, 2 a wrong call), stdout, stderr
pub fn run_on(q: &Queue, args: &[String]) -> Told {
    let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let list = LISTS.contains(&word(1));
    match (word(0), args.len(), scope(word(1))) {
        ("turn", 4, _) if lanes().any(|(_, state)| state == word(2)) => turn(q, word(1), word(2), word(3)),
        ("begin", 2, Some(lists)) => begin(q, lists),
        ("drop", 4, _) if list => dropped(q, word(1), word(2), word(3)),
        ("move", 5, _) if list => moved(q, word(1), word(2), word(3), word(4)),
        ("words", 4, _) if list => reworded(q, word(1), word(2), word(3)),
        ("summary", 2, Some(lists)) => said(format!("{}\n", summary(&object(&record_of(q)), lists))),
        _ => failed(2, format!("usage: prw-dev run groom {ARGS}")),
    }
}

/// `prw-dev run groom <verb> ...`: what the call said; its exit status. `sweep` and `<queues|tools>` run a session in this process and
/// say what they do as they go: exit 0
pub fn main(tools: &Path, args: &[String]) -> i32 {
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["sweep"] => {
            sweep_on(&mut real(tools, "all"));
        }
        [scope @ ("queues" | "tools")] => {
            groom_on(&mut real(tools, scope), "", &[]);
        }
        [scope @ ("queues" | "tools"), list @ ("Queue" | "Bugs" | "Refactor" | "tools"), _, ..] => {
            groom_on(&mut real(tools, scope), list, &args[2..]);
        }
        _ => return print(run_on(&Queue::at(tools), args)),
    }
    0
}
