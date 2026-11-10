// The moves of an item between the queue's folders (the twin of runner/ts/queuedir.mjs): park, unpark, retry, pin, later, queue-it,
// move to another lane, drop, remove, done (and shipped, which frees what waited for it). Each move writes the item's new JSON, takes
// the old one out and says one line in queue.log (what, from, to, why, by whom). Committing and pushing is `Queue::save`.
use super::pair::{delete_pair, files_of, move_item, pairs_in, read_item, rel_of, write_item};
use super::{by, now, Queue};
use crate::reader::holds::PAUSE_ROWS;
use crate::reader::items::{is_version, lanes, Done, Item, Why};
use crate::reader::lanes::{start_item, text};
use crate::reader::parts::need_of;
use fancy_regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::sync::LazyLock;

/// A why that says the item shipped, is done, passes on main, lives on in another one or was brought back: the item leaves
/// outright, git on `queue` keeps its text (queuedir.ts's REPLACED)
static REPLACED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)queued in the same commit|merged in the|merged into|folded into|move-out items dropped|re-planned|^unparked\b|passes on main|passes in|done, no session|^done\b|^fixed\b|\bbuilt (?:as|in [0-9a-f])\b|^built\b|(?<!drops a |\(|never |not )\bshipped\b|^in [0-9a-f]{7,40}\b")
        .expect("a fixed pattern")
});

/// Whether a drop's `why` says the item leaves outright
pub fn is_replaced(why: &str) -> bool {
    REPLACED.is_match(why).unwrap_or(false)
}

/// A title without its backticks and ** and its closing full stops (sessions drop them from commit subjects)
fn no_dots(text: &str) -> String {
    text.replace(['`'], "").replace("**", "").trim_end_matches('.').to_string()
}

/// The bold title an old .item file starts with, its words on one line; "" when it never closes (item.ts's titleOf)
fn title_of_text(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let one = one.strip_prefix("- ").map(str::to_string).or_else(|| {
        let digits = one.chars().take_while(char::is_ascii_digit).count();
        (digits > 0).then(|| one[digits..].strip_prefix(". ").map(str::to_string)).flatten()
    }).unwrap_or(one);
    let Some(rest) = one.strip_prefix("**") else { return String::new() };
    let close = (1..rest.len()).filter(|i| rest.is_char_boundary(*i)).find(|i| rest[*i..].starts_with("**") && !rest[..*i].ends_with(' '));
    close.map_or(String::new(), |i| rest[..i].to_string())
}

/// The part of a title a plan file's name has (names.ts's slugOf)
fn slug_of(title: &str) -> String {
    let lower = title.to_lowercase();
    let mut out = String::new();
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_start_matches('-').chars().take(40).collect();
    out.trim_end_matches('-').to_string()
}

fn dir_of(state: &str, lane: &str) -> String {
    if state == "queued" { lane.to_string() } else { format!("{state}/{lane}") }
}

/// The runner's queue.log tags for a lane's "start: " lines (the Refactor lane has two builders)
fn tags(lane: &str) -> Vec<&'static str> {
    match lane {
        "bugs" => vec!["[bugs] "],
        "tests" => vec!["[testfix] "],
        "tools" => vec!["[tools] "],
        "refactor" => vec!["[refactor] ", "[refactor 2] "],
        _ => vec![""],
    }
}

/// An item of a folder: its file name without an extension, its title
struct Found {
    name: String,
    title: String,
}

impl Queue {
    /// The items of `lane` in `state` by file name: the pairs and any old .item file
    fn items_in(&self, state: &str, lane: &str) -> Vec<Found> {
        let dir = dir_of(state, lane);
        let mut found: Vec<(String, Found)> = pairs_in(&self.root, &dir).into_iter().map(|i| (format!("{}.json", i.id), Found { name: i.id, title: i.title })).collect();
        let names = fs::read_dir(self.root.join(&dir)).map(|e| e.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect()).unwrap_or_else(|_| vec![]);
        for file in names.into_iter().filter(|n| n.ends_with(".item") && !n.starts_with('.')) {
            if let Ok(text) = fs::read_to_string(self.root.join(&dir).join(&file)) {
                found.push((file.clone(), Found { name: file[..file.len() - 5].to_string(), title: title_of_text(&text) }));
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.into_iter().map(|(_, f)| f).collect()
    }

    /// The name of the lane's item in `state` whose file name is `start` (with .item or not), else whose whole title is it (its
    /// full stop or not), else (unless `exact_only`) whose title starts so
    pub fn find(&self, lane: &str, start: &str, state: &str, exact_only: bool) -> Option<String> {
        let start = start.trim_end_matches(".item").trim_end_matches(".json");
        let found = self.items_in(state, lane);
        let want = no_dots(start);
        let same: [&dyn Fn(&Found) -> bool; 3] = [&|f| f.name == start, &|f| no_dots(&f.title) == want, &|f| no_dots(&f.title).starts_with(&want)];
        let tries = if exact_only { &same[..2] } else { &same[..] };
        tries.iter().find_map(|same| found.iter().find(|f| same(f)).map(|f| f.name.clone()))
    }

    /// The item's title, or its name when it has none
    pub fn title_in(&self, lane: &str, name: &str, state: &str) -> String {
        self.items_in(state, lane).into_iter().find(|f| f.name == name).map(|f| f.title).filter(|t| !t.is_empty()).unwrap_or_else(|| name.to_string())
    }

    /// True when the lane's last "start: " line names the item titled `title` (its builder is on it now, or was when it ended with
    /// the item still queued)
    pub fn is_building(&self, lane: &str, title: &str) -> bool {
        let Ok(log) = fs::read_to_string(self.tools.join("state/queue.log")) else { return false };
        let lines: Vec<&str> = log.split('\n').collect();
        tags(lane).iter().any(|tag| {
            let start = format!("{tag}start: ");
            lines.iter().rev().find(|l| text(l).starts_with(&start)).is_some_and(|l| no_dots(&start_item(l)) == no_dots(title))
        })
    }

    /// The path under the queue folder of the pair `name` in `state`, when its JSON is there; else why not: an old .item file waits
    /// for the conversion (sync)
    fn pair_at(&self, state: &str, lane: &str, name: &str) -> Result<String, String> {
        let rel = rel_of(state, lane, name);
        if self.root.join(&rel).exists() { Ok(rel) } else { Err(format!("{}: not a pair yet (waits for the conversion)", rel.trim_end_matches(".json"))) }
    }

    /// The first of `states` that has the item's JSON (else the first: pair_at says why not)
    pub fn where_is<'a>(&self, lane: &str, name: &str, states: &[&'a str]) -> &'a str {
        states.iter().find(|s| self.root.join(rel_of(s, lane, name)).exists()).copied().unwrap_or(states[0])
    }

    /// One queue.log line for a move: what, from, to, why, by whom
    fn moved(&self, lane: &str, title: &str, from: &str, to: &str, why: &str) {
        self.say(&format!("{lane}: {title}: {from} → {to} ({why}) by {}", by()));
    }

    /// The item moved from state `from` to `to`, `change` applied to its fields, one queue.log line with `why`; the new path. A plan
    /// file of an item that is done or parked goes: it has done its work
    fn mv(&self, lane: &str, name: &str, from: &str, to: &str, change: impl FnOnce(Item) -> Item, why: &str) -> Result<String, String> {
        let pair = self.pair_at(from, lane, name)?;
        let mut title = name.to_string();
        let went = move_item(&self.root, &pair, to, |i| {
            title = i.title.clone();
            change(i)
        })?;
        self.moved(lane, &title, from, to, why);
        if to == "done" || to == "parked" {
            let _ = fs::remove_file(self.tools.join(format!("state/plans/{lane}-{}.md", slug_of(&title))));
        }
        Ok(went)
    }

    /// The lane's item kept in parked/<lane>/ with `why`
    pub fn park(&self, lane: &str, name: &str, why: &str) -> Result<String, String> {
        self.mv(lane, name, "queued", "parked", |i| Item { parked: Some(Why { at: now(), why: why.to_string() }), ..i }, why)
    }

    /// The parked item back in <lane>/ without its parked, cut and retry fields, its queued time new (the age starts again);
    /// its name
    pub fn unpark(&self, lane: &str, name: &str, why: &str) -> Result<String, String> {
        self.mv(lane, name, "parked", "queued", |i| Item { queued: Some(now()), ..unmarked(i) }, why).map(|_| name.to_string())
    }

    /// The item kept queued, pinned to the top and marked "Retry alone: <why>": the tests runner builds it alone next
    pub fn retry(&self, lane: &str, name: &str, why: &str) -> Result<String, String> {
        self.mv(lane, name, "queued", "queued", |i| Item { pinned: Some(true), retry: Some(why.to_string()), ..i }, &format!("retry alone: {why}"))
    }

    /// The item kept queued and pinned to the top of its lane (the groom pins the head of a lane that cannot build)
    pub fn pin(&self, lane: &str, name: &str, why: &str) -> Result<String, String> {
        self.mv(lane, name, "queued", "queued", |i| Item { pinned: Some(true), ..i }, &format!("pinned first: {why}"))
    }

    /// The item (queued or parked) kept in later/<lane>/ with "Valuable: <why>", its parked and cut fields off
    pub fn later(&self, lane: &str, name: &str, why: &str) -> Result<String, String> {
        let from = self.where_is(lane, name, &["queued", "parked"]);
        self.mv(lane, name, from, "later", |i| Item { valuable: Some(why.to_string()), ..unmarked(i) }, why)
    }

    /// The later item back in <lane>/ with a new queued time (its Valuable line stays: a cut sends it back to later/)
    pub fn queue_it(&self, lane: &str, name: &str) -> Result<String, String> {
        self.mv(lane, name, "later", "queued", |i| Item { queued: Some(now()), ..i }, "queued again")
    }

    /// The item moved to the lane `to`, every field kept: queued time, needs, confirmed, pins. Its words stay where they are
    /// (items/ holds no lane)
    pub fn move_lane(&self, lane: &str, name: &str, to: &str, state: &str) -> Result<String, String> {
        let pair = self.pair_at(state, lane, name)?;
        if !lanes().any(|(l, _)| l == to) || to == lane {
            return Err(format!("{pair}: no other lane '{to}'"));
        }
        let at = rel_of(state, to, name);
        if self.root.join(&at).exists() {
            return Err(format!("{at}: already there"));
        }
        let title = self.title_in(lane, name, state);
        let went = move_item(&self.root, &pair, state, |i| Item { lane: to.to_string(), ..i })?;
        self.say(&format!("{lane}: {title}: moved to the {to} lane by {}", by()));
        Ok(went)
    }

    /// The pair at `rel` (in `from`) deleted when git has all its files as they are: the log line names the commit to restore them
    /// from. Else why not: kept (a file git never saw, or changed since, would not come back whole)
    fn delete_saved(&self, lane: &str, rel: &str, from: &str, why: &str) -> Result<(), String> {
        let item = read_item(&self.root, rel)?;
        let files = files_of(rel, &item);
        if files.iter().any(|p| !self.git(&["cat-file", "-e", &format!("HEAD:{p}")]).ok()) {
            return Err(format!("{rel}: not in git yet, kept"));
        }
        let mut status = vec!["status", "--porcelain", "--"];
        status.extend(files.iter().map(String::as_str));
        if !self.git(&status).stdout.trim().is_empty() {
            return Err(format!("{rel}: changed since the last commit, kept"));
        }
        let sha = self.git(&["rev-parse", "--short", "HEAD"]).stdout.trim().to_string();
        delete_pair(&self.root, rel);
        self.moved(lane, &item.title, from, "gone", &format!("{why}; restore from {sha}"));
        Ok(())
    }

    /// The pair deleted, from the queue, later/ or parked/ (the first it is in), the log line saying `why`
    pub fn remove(&self, lane: &str, name: &str) -> Result<(), String> {
        let from = self.where_is(lane, name, &["queued", "later", "parked"]);
        let pair = self.pair_at(from, lane, name)?;
        self.delete_saved(lane, &pair, from, "removed")
    }

    /// The lane's item cut with `why`: one with a Valuable line goes to later/, any other is deleted (git keeps it), one that
    /// shipped, is done, passes on main, merged or was replaced leaves outright
    pub fn drop(&self, lane: &str, name: &str, why: &str) -> Result<(), String> {
        let pair = self.pair_at("queued", lane, name)?;
        let item = read_item(&self.root, &pair)?;
        if is_replaced(why) {
            self.moved(lane, &item.title, "queued", "gone", why);
            delete_pair(&self.root, &pair);
            return Ok(());
        }
        if item.valuable.is_none() {
            return self.delete_saved(lane, &pair, "queued", why);
        }
        self.mv(lane, name, "queued", "later", |i| i, why).map(|_| ())
    }

    /// The item moved to done/<lane>/ with `mark`: its JSON with done {sha} or {version}; refused when that is no sha. A VIP's done
    /// file says so (its mark in state/vip-<lane>.json goes with it)
    pub fn done(&self, lane: &str, name: &str, mark: &str) -> Result<String, String> {
        let vip = self.vip_marks(lane).iter().any(|m| m["item"] == name);
        let done = if is_version(mark) { Done { sha: None, version: Some(mark.to_string()) } } else { Done { sha: Some(mark.to_string()), version: None } };
        let went = self.mv(lane, name, "queued", "done", |i| Item { done: Some(done), vip: if vip { Some(true) } else { i.vip }, ..i }, &format!("done {mark}"))?;
        if vip {
            self.vip_done(lane, name);
        }
        Ok(went)
    }

    /// The file of the lane's VIP marks: state/vip-<id>.json once the state files take the ids (.lane-ids), else the state name
    fn vip_file(&self, lane: &str) -> Option<std::path::PathBuf> {
        let (id, name) = PAUSE_ROWS.iter().take(crate::reader::holds::RUNNERS).find(|(id, _)| *id == lane)?;
        let moved = fs::read_to_string(self.tools.join("state/.lane-ids")).is_ok_and(|t| !t.is_empty());
        Some(self.tools.join("state").join(format!("vip-{}.json", if moved { id } else { name })))
    }

    /// The lane's VIP marks in mark order (each has an item and a title); none when the file is not there or not a list
    fn vip_marks(&self, lane: &str) -> Vec<Value> {
        let text = self.vip_file(lane).and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
        let marks: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
        marks.into_iter().filter(|m| m["item"].is_string() && m["title"].is_string()).collect()
    }

    /// That one item's mark gone: it shipped. The file goes with its last mark
    fn vip_done(&self, lane: &str, name: &str) {
        let (Some(file), marks) = (self.vip_file(lane), self.vip_marks(lane)) else { return };
        let left: Vec<&Value> = marks.iter().filter(|m| m["item"] != name).collect();
        if left.len() == marks.len() {
            return;
        }
        if left.is_empty() {
            let _ = fs::remove_file(file);
        } else {
            let _ = fs::write(file, format!("{}\n", serde_json::to_string(&left).expect("marks write")));
        }
    }

    /// Every item that is queued, later or parked, in every lane, with the state it waits in
    fn waiting(&self) -> Vec<(&'static str, Item)> {
        let lanes: Vec<&str> = lanes().map(|(l, _)| l).collect();
        ["queued", "later", "parked"].into_iter().flat_map(|state| lanes.iter().flat_map(move |lane| pairs_in(&self.root, &dir_of(state, lane))).map(move |i| (state, i)).collect::<Vec<_>>()).collect()
    }

    /// The needs on the items `ids` dropped (a part need id#N too); a need said twice stays once. A later or parked item that has no
    /// need left goes to the queue (`why` in the log). The titles of those that went
    fn retarget(&self, ids: &[&str], why: &str) -> Vec<String> {
        let mut back = vec![];
        for (state, item) in self.waiting() {
            if !item.needs.iter().any(|n| ids.contains(&need_of(n).0)) {
                continue;
            }
            let mut needs: Vec<String> = vec![];
            for n in item.needs.iter().filter(|n| !ids.contains(&need_of(n).0)) {
                if !needs.contains(n) {
                    needs.push(n.clone());
                }
            }
            let (lane, id, title) = (item.lane.clone(), item.id.clone(), item.title.clone());
            if write_item(&self.root, state, &Item { needs: needs.clone(), ..item }).is_err() || !needs.is_empty() || state == "queued" {
                continue;
            }
            let went = if state == "parked" { self.unpark(&lane, &id, why) } else { self.mv(&lane, &id, "later", "queued", |i| Item { queued: Some(now()), ..i }, why) };
            if went.is_ok() {
                back.push(title);
            }
        }
        back
    }

    /// The done item `name` leaves the disk (git keeps it in the done commit), except a text file another item lists; the items that
    /// waited for it are freed. The titles of those that went back into the queue
    pub fn shipped(&self, lane: &str, name: &str, title: &str) -> Vec<String> {
        let rel = rel_of("done", lane, name);
        let Ok(item) = read_item(&self.root, &rel) else { return vec![] };
        let listed: HashSet<String> = self.waiting().iter().flat_map(|(_, w)| files_of("", w)).collect();
        for file in files_of(&rel, &item).iter().filter(|p| !listed.contains(*p)) {
            let _ = fs::remove_file(self.root.join(file));
        }
        self.retarget(&[name], &format!("waits for {title} done"))
    }
}

/// The item without its parked, cut and retry fields
fn unmarked(i: Item) -> Item {
    Item { parked: None, cut: None, retry: None, ..i }
}

