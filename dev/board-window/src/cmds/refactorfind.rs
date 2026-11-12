// The Refactor lane's finder pass, `prw-dev run refactor-find` (the maintainer, 2026-11-08 00:32, "go!" to the rename item that
// names it): when the Refactor queue has no item, a short pass reads the measures (clippy's pedantic lints by name, the biggest
// .rs files under crates/) and queues an item for the worst few. Each item names its gain as a number (lints cleared, seconds
// saved, lines cut); a measure with no number queues no item. An item changes no behaviour: the tests pass unchanged. The
// watchdog starts it once a day in a session of its own. The twin of runner/ts/finder.ts and finderworld.mjs. The real clippy
// pass is not tested (no test runs cargo): tests/refactorfind.rs tests the pass on a made-up world.
use super::{devsetup, limited, queueadd};
use crate::queue::pair::pairs_in;
use crate::queue::text::slug_of;
use crate::ship::world::Real as Ship;
use crate::ship::World;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const MOST_ITEMS: usize = 3; // a pass queues at most 3: the worst ones; the next pass finds the rest
const TOP: usize = 3; // the worst of each kind that a pass looks at
const CLIPPY_LIMIT: Duration = Duration::from_secs(600);
const LANE: &str = "refactor";

/// What a measure reads
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Lint,
    Slow,
    File,
    Function,
}

/// One reading: its kind, what it names (a lint, a check, a file, a function) and its number (0: none)
#[derive(Clone, PartialEq, Debug)]
pub struct Measure {
    pub kind: Kind,
    pub what: String,
    pub number: u64,
}

/// What the finder pass needs of the world
pub trait FinderWorld {
    /// The Refactor queue's items, built or waiting
    fn queued(&mut self) -> usize;
    /// The readings now; none when none could be read
    fn measures(&mut self) -> Vec<Measure>;
    /// queue-add of the item `name` with that text, in the Refactor lane: whether it went in, and what queue-add said
    fn add(&mut self, name: &str, text: &str) -> (bool, String);
    /// "2026-11-08 04:12"
    fn now(&mut self) -> String;
    /// A queue.log line
    fn say(&mut self, line: &str);
}

/// What each kind of measure asks for: its name in the item, the item's title and its gain with the number's unit
fn ask(m: &Measure) -> (&'static str, String, String) {
    let (what, n) = (&m.what, m.number);
    match m.kind {
        Kind::Lint => ("lint", format!("Clear the clippy pedantic lint {what} ({n})."), format!("{n} lints cleared")),
        Kind::Slow => ("slow", format!("Make the check {what} faster ({n} s)."), format!("{n} s saved")),
        Kind::File => ("file", format!("Split {what} ({n} lines)."), format!("{n} lines in the biggest file go down")),
        Kind::Function => ("function", format!("Cut {what} into smaller functions ({n} lines)."), format!("{n} lines in the biggest function go down")),
    }
}

/// The item of `m`, found at `at` ("2026-11-08 04:12"): its name, its title and its text, S · behaviour; none when it has no number
pub fn find_item(m: &Measure, at: &str) -> Option<(String, String, String)> {
    if m.number == 0 {
        return None; // no number, no item
    }
    let (kind, title, gain) = ask(m);
    let text = format!(
        "**{title}** *(S · behaviour)* Found by the finder pass ({at}), measure: {kind} {}, {}. \
         Gain: {gain}; say the new number in the commit. It changes no behaviour: the tests pass unchanged.\n",
        m.what, m.number
    );
    Some((format!("refactor-find-{kind}-{}", slug_of(&m.what)), title, text))
}

/// One pass: nothing while the Refactor queue has an item; else the first measures with a number, at most MOST_ITEMS, become items
pub fn finder_pass(w: &mut dyn FinderWorld) {
    if w.queued() > 0 {
        return;
    }
    let at = w.now();
    let items: Vec<_> = w.measures().iter().filter_map(|m| find_item(m, &at)).take(MOST_ITEMS).collect();
    if items.is_empty() {
        return w.say("finder: the Refactor queue is empty and the measures show nothing to queue");
    }
    for (name, title, text) in items {
        let (_, said) = w.add(&name, &text);
        w.say(&format!("finder: {title} {said}"));
    }
}

/// The lints of clippy's JSON lines counted by name, most first: each `message.code.code` that starts with "clippy::". A line
/// that is no JSON is cargo's own
pub fn lints_of(printed: &str) -> Vec<Measure> {
    let mut count: Vec<(String, u64)> = vec![];
    for line in printed.lines() {
        let Ok(json) = serde_json::from_str::<Value>(line) else { continue };
        let Some(code) = json["message"]["code"]["code"].as_str().filter(|c| c.starts_with("clippy::")) else { continue };
        match count.iter_mut().find(|(name, _)| name == code) {
            Some(seen) => seen.1 += 1,
            None => count.push((code.to_string(), 1)),
        }
    }
    count.sort_by(|a, b| b.1.cmp(&a.1)); // the same count: the one seen first
    count.into_iter().take(TOP).map(|(what, number)| Measure { kind: Kind::Lint, what, number }).collect()
}

/// The finder pass's world for real: the Refactor queue's folder, the measures read from the clone, queue-add and queue.log with
/// LANE's tag (the watchdog starts it with LANE=refactor)
struct Real {
    w: Ship,
}

impl Real {
    /// The worst lints: clippy's pedantic pass over the clone's workspace
    fn lints(&self) -> Vec<Measure> {
        let mut clippy = Command::new(devsetup::home().join(".cargo/bin/cargo"));
        clippy.args(["clippy", "--workspace", "--message-format=json", "--", "-W", "clippy::pedantic"]).current_dir(&self.w.q.repo).stdin(Stdio::null());
        lints_of(&limited::run(&mut clippy, CLIPPY_LIMIT, &|| false, &mut |child| drop(child.kill())).log)
    }

    /// The biggest .rs files under crates/, by lines
    fn files(&self) -> Vec<Measure> {
        let listed = self.w.git(&["ls-files", "crates/*.rs"]).stdout;
        let lines_of = |what: &str| fs::read_to_string(self.w.q.repo.join(what)).map_or(0, |text| text.lines().count() as u64); // gone since ls-files: no number, no item
        let mut sizes: Vec<Measure> = listed.lines().filter(|l| !l.is_empty()).map(|what| Measure { kind: Kind::File, what: what.to_string(), number: lines_of(what) }).collect();
        sizes.sort_by(|a, b| b.number.cmp(&a.number));
        sizes.truncate(TOP);
        sizes
    }
}

impl FinderWorld for Real {
    fn queued(&mut self) -> usize {
        pairs_in(&self.w.q.root, LANE).len()
    }

    fn measures(&mut self) -> Vec<Measure> {
        [self.lints(), self.files()].concat()
    }

    fn add(&mut self, name: &str, text: &str) -> (bool, String) {
        queueadd::add_job(&self.w.q, name, text, LANE, true)
    }

    fn now(&mut self) -> String {
        crate::queue::now()
    }

    fn say(&mut self, line: &str) {
        self.w.say(line);
    }
}

/// `prw-dev run refactor-find`: one pass. Always 0: what it queued is in queue.log
pub fn main(tools: &Path) -> i32 {
    finder_pass(&mut Real { w: Ship::at(tools, "") });
    0
}
