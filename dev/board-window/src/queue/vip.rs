// VIP (the maintainer, 2026-10-27: "let it be a beautiful color [VIP] and [VIP] items ignore pause lines", "you can mark more
// than one this way"): any number of queue items marked to build first. `vip <lane> <item name or title start>` adds the item to
// state/vip-<lane>.json (a list in mark order: the item's file, title, who, when) and writes one queue.log line; `unvip` takes it
// off. The loops build the marked items first and drop the mark of one that left the queue, with `live` and `done` here
// (loops/lanequeue.rs). All write the file with no lock.
use crate::cmds::devhome::DevHome;
use super::found::Found;
use super::text::no_dots;
use super::Queue;
use crate::error::IoAt;
use crate::Error;
use crate::cmds::files;
use crate::cmds::told::Told;
use crate::control::{refused, tag_of};
use crate::reader::doctors::{LANES, RUNNERS};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// A lane with a build loop: its id (its queue folder), its state name, who runs it ("the bug runner")
type Lane = (&'static str, &'static str, &'static str);

/// The VIP marks of one queue
pub struct Vip<'a>(pub &'a Queue);

impl Vip<'_> {
    /// The lane a word names: its state name (queue, bugs, testfix, tools, refactor), else its id (app, tests); "features" is app
    pub fn lane_of(word: &str) -> Option<Lane> {
        let rows = &LANES[..RUNNERS];
        let word = if word == "features" { "app" } else { word };
        let row = rows.iter().find(|l| l.1 == word).or_else(|| rows.iter().find(|l| l.0 == word));
        row.map(|l| (l.0, l.1, l.3))
    }

    /// The file of the lane's VIP marks: state/vip-<id>.json once the state files take the ids (.lane-ids), else the state name
    fn file(&self, id: &str) -> Option<PathBuf> {
        let name = LANES[..RUNNERS].iter().find(|l| l.0 == id)?.1;
        let moved = fs::read_to_string(DevHome::of(&self.0.tools).join("state/.lane-ids")).is_ok_and(|t| !t.is_empty());
        Some(DevHome::of(&self.0.tools).join("state").join(format!("vip-{}.json", if moved { id } else { name })))
    }

    /// The lane's VIP marks in mark order (each has an item and a title); none when the file is not there or not a list
    pub(crate) fn marks(&self, id: &str) -> Vec<Value> {
        let text = self.file(id).and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
        let marks: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
        marks.into_iter().filter(|m| m["item"].is_string() && m["title"].is_string()).collect()
    }

    /// The lane's marks written: one JSON line; the file goes with its last mark. An error: why it could not be written
    fn save(&self, id: &str, list: &[Value]) -> Result<(), Error> {
        let Some(file) = self.file(id) else { return Ok(()) };
        let wrote = if list.is_empty() { fs::remove_file(&file) } else { fs::write(&file, format!("{}\n", serde_json::to_string(list).expect("marks write"))) };
        wrote.at(file.display().to_string())
    }

    /// The lane's marks as its loop sees them (it was `liveVip` in runner/ts/vip.ts): those whose item left the queue (shipped,
    /// parked, removed; `names`: the queued ones) are dropped and the list written back. A queue that reads empty drops nothing
    /// (it may be mid-sync)
    pub(crate) fn live(&self, id: &str, names: &[String]) -> Vec<Value> {
        let list = self.marks(id);
        if names.is_empty() {
            return list;
        }
        let live: Vec<Value> = list.iter().filter(|m| names.iter().any(|name| m["item"] == name.as_str())).cloned().collect();
        if live.len() != list.len() {
            let _ = self.save(id, &live); // not written: the next look drops them again
        }
        live
    }

    /// The lane's marks file as it reads now, "" when none: a new mark changes what the gate's wait looks at
    pub(crate) fn text(&self, id: &str) -> String {
        self.file(id).and_then(|file| fs::read_to_string(file).ok()).unwrap_or_default()
    }

    /// That one item's mark gone (it shipped, or unvip took it off); an error when the file could not be written
    pub(crate) fn done(&self, id: &str, name: &str) -> Result<(), Error> {
        let list = self.marks(id);
        let left: Vec<Value> = list.iter().filter(|m| m["item"] != name).cloned().collect();
        if left.len() == list.len() { Ok(()) } else { self.save(id, &left) }
    }

    /// A fold took the parts `ids` (the fold is `id`, titled `title`): the first marked part's mark moves to the fold, in its place in
    /// the mark order; the marks of the other parts go. An error when the file could not be written
    pub(crate) fn folded(&self, lane: &str, ids: &[&str], id: &str, title: &str) -> Result<(), Error> {
        let list = self.marks(lane);
        let Some(first) = list.iter().position(|m| ids.iter().any(|i| m["item"] == *i)) else { return Ok(()) };
        let mut moved = list[first].clone();
        moved["item"] = json!(id);
        moved["title"] = json!(title);
        let left: Vec<Value> = list.iter().enumerate().filter_map(|(n, m)| match n {
            n if n == first => Some(moved.clone()),
            _ if ids.iter().any(|i| m["item"] == *i) => None,
            _ => Some(m.clone()),
        }).collect();
        self.save(lane, &left)
    }

    /// A title or a title start as it is compared: one space between words, no closing full stop, small letters
    fn plain(text: &str) -> String {
        no_dots(&text.split_whitespace().collect::<Vec<_>>().join(" ")).to_lowercase()
    }

    /// The lane and the one queued item the words name (the lane, then the item's file name or title, else a title start), or why not
    fn find_item(&self, name: &str, args: &[String]) -> Result<(Lane, Found), Told> {
        let [word, rest @ ..] = args else { return Err(Vip::usage(name)) };
        if rest.is_empty() {
            return Err(Vip::usage(name));
        }
        let start = rest.join(" ");
        let Some(lane) = Vip::lane_of(word) else {
            let names: Vec<&str> = LANES[..RUNNERS].iter().map(|l| l.1).collect();
            return Err(refused(format!("no build loop {word}: {}", names.join(", "))));
        };
        let want = Vip::plain(&start);
        let file_name = start.trim().trim_end_matches(".item");
        let all = self.0.items_in("queued", lane.0);
        let (exact, others): (Vec<Found>, Vec<Found>) = all.into_iter().partition(|i| i.name == file_name || Vip::plain(&i.title) == want);
        let mut hits = if exact.is_empty() { others.into_iter().filter(|i| !want.is_empty() && Vip::plain(&i.title).starts_with(&want)).collect() } else { exact };
        if hits.len() != 1 {
            let names: Vec<&str> = hits.iter().map(|h| h.name.as_str()).collect();
            let why = if hits.is_empty() { format!("no item called \"{start}\" in {}'s queue", lane.2) } else { format!("more than one item starts \"{start}\": {}", names.join(", ")) };
            return Err(refused(why));
        }
        Ok((lane, hits.remove(0)))
    }

    fn usage(name: &str) -> Told {
        Told::failed(2, format!("usage: prw-dev run {name} <queue|bugs|testfix|tools|refactor> <item name or title start>"))
    }

    /// `vip <lane> <item name or title start>`, `who` made the mark ("you", "topic <name>", "the release"), `at` the time of it
    /// ("2026-10-27T14:05:09"): 0 marked (or already); 2 a wrong call or no such item
    pub fn on(&self, args: &[String], who: &str, at: &str) -> Told {
        let ((id, state, label), hit) = match self.find_item("vip", args) {
            Ok(found) => found,
            Err(why) => return why,
        };
        let mut list = self.marks(id);
        if list.iter().any(|m| m["item"] == hit.name.as_str()) {
            return Told::said(format!("\"{}\" is already VIP\n", hit.title));
        }
        let queued: Vec<String> = self.0.items_in("queued", id).into_iter().map(|i| i.name).collect();
        let older: Vec<&Value> = list.iter().filter(|m| queued.iter().any(|n| m["item"] == n.as_str())).collect(); // a mark of an item gone from the queue builds nothing
        let place = match older.last() {
            Some(last) => format!("after \"{}\" (VIP {n} of {n})", last["title"].as_str().unwrap_or(""), n = older.len() + 1),
            None => "first".to_string(),
        };
        list.push(json!({"item": hit.name, "title": hit.title, "who": who, "at": at}));
        if let Err(why) = self.save(id, &list) {
            return Told::failed(1, why.to_string()); // nothing is said to be marked that is not
        }
        files::say(&self.0.tools, &format!("{}VIP: {} (by {who})", tag_of(state), hit.title));
        Told::said(format!("{label} builds \"{}\" {place}, past Bugs; the gate and your Pause still hold it\n", hit.title))
    }

    /// `unvip <lane> <item name or title start>`: 0 taken off; 2 a wrong call, no such item or not marked
    pub fn off(&self, args: &[String]) -> Told {
        let ((id, state, _), hit) = match self.find_item("unvip", args) {
            Ok(found) => found,
            Err(why) => return why,
        };
        let list = self.marks(id);
        if !list.iter().any(|m| m["item"] == hit.name.as_str()) {
            return refused(format!("\"{}\" is not VIP", hit.title));
        }
        if let Err(why) = self.done(id, &hit.name) {
            return Told::failed(1, why.to_string());
        }
        files::say(&self.0.tools, &format!("{}un-VIP: {} (by you)", tag_of(state), hit.title));
        Told::said(format!("\"{}\" is no longer VIP\n", hit.title))
    }

    /// `vip` or `unvip` (`args[0]`) with the words after it, on this Mac's queue and clock
    pub fn main(tools: &Path, args: &[String]) -> Told {
        let q = Queue::at(tools);
        let vip = Vip(&q);
        match args.split_first() {
            Some((name, rest)) if name == "unvip" => vip.off(rest),
            Some((_, rest)) => vip.on(rest, &std::env::var("QUEUE_BY").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "you".into()), &Queue::iso_now()), // the groom's mark says "the groom"
            None => Vip::usage("vip"),
        }
    }
}
