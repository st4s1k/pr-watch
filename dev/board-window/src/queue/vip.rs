// VIP (the maintainer, 2026-10-27: "let it be a beautiful color [VIP] and [VIP] items ignore pause lines", "you can mark more
// than one this way"): any number of queue items marked to build first. `vip <lane> <item name or title start>` adds the item to
// state/vip-<lane>.json (a list in mark order: the item's file, title, who, when) and writes one queue.log line; `unvip` takes it
// off. The loops build the marked items first and drop the mark of one that left the queue: the tools loop with `live` and
// `done` here (loops/toolsworld.rs), node's build loop with runner/ts/vip.ts until its slice. All write the file with no lock.
use super::moves::Found;
use super::text::no_dots;
use super::Queue;
use crate::cmds::files;
use crate::cmds::told::{self, Told};
use crate::control::{refused, tag_of};
use crate::reader::doctors::{LANES, RUNNERS};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

/// A lane with a build loop: its id (its queue folder), its state name, who runs it ("the bug runner")
type Lane = (&'static str, &'static str, &'static str);

/// The lane a word names: its state name (queue, bugs, testfix, tools, refactor), else its id (app, tests); "features" is app
pub fn lane_of(word: &str) -> Option<Lane> {
    let rows = &LANES[..RUNNERS];
    let word = if word == "features" { "app" } else { word };
    let row = rows.iter().find(|l| l.1 == word).or_else(|| rows.iter().find(|l| l.0 == word));
    row.map(|l| (l.0, l.1, l.3))
}

/// The file of the lane's VIP marks: state/vip-<id>.json once the state files take the ids (.lane-ids), else the state name
fn file(q: &Queue, id: &str) -> Option<PathBuf> {
    let name = LANES[..RUNNERS].iter().find(|l| l.0 == id)?.1;
    let moved = fs::read_to_string(q.tools.join("state/.lane-ids")).is_ok_and(|t| !t.is_empty());
    Some(q.tools.join("state").join(format!("vip-{}.json", if moved { id } else { name })))
}

/// The lane's VIP marks in mark order (each has an item and a title); none when the file is not there or not a list
pub(crate) fn marks(q: &Queue, id: &str) -> Vec<Value> {
    let text = file(q, id).and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
    let marks: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
    marks.into_iter().filter(|m| m["item"].is_string() && m["title"].is_string()).collect()
}

/// The lane's marks written: one JSON line; the file goes with its last mark. An error: why it could not be written
fn save(q: &Queue, id: &str, list: &[Value]) -> Result<(), String> {
    let Some(file) = file(q, id) else { return Ok(()) };
    let wrote = if list.is_empty() { fs::remove_file(&file) } else { fs::write(&file, format!("{}\n", serde_json::to_string(list).expect("marks write"))) };
    wrote.map_err(|e| format!("{}: {e}", file.display()))
}

/// The lane's marks as its loop sees them (twin of `liveVip` in runner/ts/vip.ts): those whose item left the queue (shipped,
/// parked, removed; `names`: the queued ones) are dropped and the list written back. A queue that reads empty drops nothing
/// (it may be mid-sync)
pub(crate) fn live(q: &Queue, id: &str, names: &[String]) -> Vec<Value> {
    let list = marks(q, id);
    if names.is_empty() {
        return list;
    }
    let live: Vec<Value> = list.iter().filter(|m| names.iter().any(|name| m["item"] == name.as_str())).cloned().collect();
    if live.len() != list.len() {
        let _ = save(q, id, &live); // not written: the next look drops them again
    }
    live
}

/// The lane's marks file as it reads now, "" when none: a new mark changes what the gate's wait looks at
pub(crate) fn text(q: &Queue, id: &str) -> String {
    file(q, id).and_then(|file| fs::read_to_string(file).ok()).unwrap_or_default()
}

/// That one item's mark gone (it shipped, or unvip took it off); an error when the file could not be written
pub(crate) fn done(q: &Queue, id: &str, name: &str) -> Result<(), String> {
    let list = marks(q, id);
    let left: Vec<Value> = list.iter().filter(|m| m["item"] != name).cloned().collect();
    if left.len() == list.len() { Ok(()) } else { save(q, id, &left) }
}

/// A title or a title start as it is compared: one space between words, no closing full stop, small letters
fn plain(text: &str) -> String {
    no_dots(&text.split_whitespace().collect::<Vec<_>>().join(" ")).to_lowercase()
}

/// The lane and the one queued item the words name (the lane, then the item's file name or title, else a title start), or why not
fn find_item(q: &Queue, name: &str, args: &[String]) -> Result<(Lane, Found), Told> {
    let [word, rest @ ..] = args else { return Err(usage(name)) };
    if rest.is_empty() {
        return Err(usage(name));
    }
    let start = rest.join(" ");
    let Some(lane) = lane_of(word) else {
        let names: Vec<&str> = LANES[..RUNNERS].iter().map(|l| l.1).collect();
        return Err(refused(format!("no build loop {word}: {}", names.join(", "))));
    };
    let want = plain(&start);
    let file_name = start.trim().trim_end_matches(".item");
    let all = q.items_in("queued", lane.0);
    let (exact, others): (Vec<Found>, Vec<Found>) = all.into_iter().partition(|i| i.name == file_name || plain(&i.title) == want);
    let mut hits = if exact.is_empty() { others.into_iter().filter(|i| !want.is_empty() && plain(&i.title).starts_with(&want)).collect() } else { exact };
    if hits.len() != 1 {
        let names: Vec<&str> = hits.iter().map(|h| h.name.as_str()).collect();
        let why = if hits.is_empty() { format!("no item called \"{start}\" in {}'s queue", lane.2) } else { format!("more than one item starts \"{start}\": {}", names.join(", ")) };
        return Err(refused(why));
    }
    Ok((lane, hits.remove(0)))
}

fn usage(name: &str) -> Told {
    told::failed(2, format!("usage: run-queue.sh {name} <queue|bugs|testfix|tools|refactor> <item name or title start>"))
}

/// `vip <lane> <item name or title start>`, `at` the time of the mark ("2026-10-27T14:05:09"): 0 marked (or already); 2 a wrong
/// call or no such item
pub fn vip_on(q: &Queue, args: &[String], at: &str) -> Told {
    let ((id, state, label), hit) = match find_item(q, "vip", args) {
        Ok(found) => found,
        Err(why) => return why,
    };
    let mut list = marks(q, id);
    if list.iter().any(|m| m["item"] == hit.name.as_str()) {
        return told::said(format!("\"{}\" is already VIP\n", hit.title));
    }
    let queued: Vec<String> = q.items_in("queued", id).into_iter().map(|i| i.name).collect();
    let older: Vec<&Value> = list.iter().filter(|m| queued.iter().any(|n| m["item"] == n.as_str())).collect(); // a mark of an item gone from the queue builds nothing
    let place = match older.last() {
        Some(last) => format!("after \"{}\" (VIP {n} of {n})", last["title"].as_str().unwrap_or(""), n = older.len() + 1),
        None => "first".to_string(),
    };
    list.push(json!({"item": hit.name, "title": hit.title, "who": "you", "at": at}));
    if let Err(why) = save(q, id, &list) {
        return told::failed(1, why); // nothing is said to be marked that is not
    }
    files::say(&q.tools, &format!("{}VIP: {} (by you)", tag_of(state), hit.title));
    told::said(format!("{label} builds \"{}\" {place}, past the gate and Bugs; your Pause still holds it\n", hit.title))
}

/// `unvip <lane> <item name or title start>`: 0 taken off; 2 a wrong call, no such item or not marked
pub fn unvip_on(q: &Queue, args: &[String]) -> Told {
    let ((id, state, _), hit) = match find_item(q, "unvip", args) {
        Ok(found) => found,
        Err(why) => return why,
    };
    let list = marks(q, id);
    if !list.iter().any(|m| m["item"] == hit.name.as_str()) {
        return refused(format!("\"{}\" is not VIP", hit.title));
    }
    if let Err(why) = done(q, id, &hit.name) {
        return told::failed(1, why);
    }
    files::say(&q.tools, &format!("{}un-VIP: {} (by you)", tag_of(state), hit.title));
    told::said(format!("\"{}\" is no longer VIP\n", hit.title))
}

/// `vip` or `unvip` (`args[0]`) with the words after it, on this Mac's queue and clock
pub fn main(tools: &std::path::Path, args: &[String]) -> Told {
    let q = Queue::at(tools);
    match args.split_first() {
        Some((name, rest)) if name == "unvip" => unvip_on(&q, rest),
        Some((_, rest)) => vip_on(&q, rest, &super::iso_now()),
        None => usage("vip"),
    }
}
