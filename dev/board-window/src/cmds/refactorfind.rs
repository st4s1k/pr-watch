// The Refactor lane's finder pass, `prw-dev run refactor-find` (the maintainer, 2026-11-08 00:32, "go!" to the rename item that
// names it): when the Refactor lane holds under 3 items, a short pass reads the measures and fills the lane to 3 (the maintainer,
// 2026-11-12, "we need a refactoring job that runs on a schedule I think"). Seven measures take turns: long functions and
// complex functions (clippy), the shape guard's strays, unused dependencies (cargo machete), the slowest tests (the newest
// nextest log), clippy's pedantic lints by name, the biggest .rs files under crates/. Each item names its gain as a number
// (lints cleared, seconds saved, lines cut); a measure with no number queues no item. An item changes no behaviour: the tests
// pass unchanged. The watchdog starts it once a day in a session of its own. Once a week after the measures one model session
// reads the three worst crates for what counts miss and writes at most 3 items (a bug goes to bugs). The real readers are not
// tested (no test runs cargo): tests/refactorfind.rs tests the pass and each parse on a made-up world.
use super::{limited, queueadd};
use crate::cmds::devhome::DevHome;
use crate::queue::checks::Checks;
use crate::queue::text::slug_of;
use crate::reader::holds::pause_id;
use crate::reader::jobclock::WEEK;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::{End, Opts};
use crate::ship::world::Real as Ship;
use crate::ship::World;
use serde_json::Value;
use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub const MOST_ITEMS: usize = 3; // the Refactor lane is filled to 3 items; the next pass finds the rest
const TOP: usize = 3; // the worst of each kind that a pass looks at
const CLIPPY_LIMIT: Duration = Duration::from_secs(600);
const MACHETE_LIMIT: Duration = Duration::from_secs(120);
const SHAPE: &str = "crates/prw/tests/testsuite/code_shape.json"; // the shape guard's counts, per crate
const LANE: &str = "refactor";
pub const READ_STAMP: &str = ".finder-read"; // in state/: the second the last model read ended

/// What a measure reads
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Lint,
    Slow,
    File,
    Function,
    Complex,
    Shape,
    Unused,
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
    /// The readers that failed in the last `measures`, each with its why; none when all ran
    fn unread(&mut self) -> Vec<String>;
    /// Whether the finder's own Pause holds (it can be pressed while the measures run)
    fn paused(&mut self) -> bool;
    /// The seconds since 1970
    fn seconds(&mut self) -> i64;
    /// The second the last model read ended, 0 when none did
    fn last_read(&mut self) -> i64;
    /// Keeps the second a model read ended
    fn read_done(&mut self, at: i64);
    /// DECISIONS.md's text, "" when it cannot be read
    fn decisions(&mut self) -> String;
    /// The tools folder and the clone the model read works in
    fn places(&mut self) -> (String, String);
    /// A model session of `task`: its answer text; none when something cut it off
    fn read(&mut self, task: &str) -> Option<String>;
    /// queue-add of the item `name` with that text, in the `lane`: whether it went in, and what queue-add said
    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String);
    /// "2026-11-08 04:12"
    fn now(&mut self) -> String;
    /// A queue.log line
    fn say(&mut self, line: &str);
}

/// What each kind of measure asks for: its name in the item, the title (no number: queue-add refuses a title already queued, so a
/// number that moved cannot queue the same item twice) and its gain with the number's unit
fn ask(m: &Measure) -> (&'static str, String, String) {
    let (what, n) = (&m.what, m.number);
    match m.kind {
        Kind::Lint => (
            "lint",
            format!("Clear the clippy pedantic lint {what}."),
            format!("{n} lints cleared"),
        ),
        Kind::Slow => (
            "slow",
            format!("Make the check {what} faster."),
            format!("{n} s saved"),
        ),
        Kind::File => (
            "file",
            format!("Split {what}."),
            format!("{n} lines in the biggest file go down"),
        ),
        Kind::Function => (
            "function",
            format!("Cut {what} into smaller functions."),
            format!("{n} lines in the biggest function go down"),
        ),
        Kind::Complex => (
            "complex",
            format!("Make {what} simpler."),
            format!("cognitive complexity {n} goes down"),
        ),
        Kind::Shape => (
            "shape",
            format!("Clear the shape guard's strays in {what}."),
            format!("{n} strays cleared in code_shape.json"),
        ),
        Kind::Unused => (
            "unused",
            format!("Remove the unused dependencies of {what}."),
            format!("{n} unused dependencies removed"),
        ),
    }
}

/// The item of `m`, found at `at` ("2026-11-08 04:12"): its name, its title and its text, S · refactor; none when it has no number
pub fn find_item(m: &Measure, at: &str) -> Option<(String, String, String)> {
    if m.number == 0 {
        return None; // no number, no item
    }
    let (kind, title, gain) = ask(m);
    let text = format!(
        "**{title}** *(S · refactor)* Found by the finder pass ({at}), measure: {kind} {}, {}. It changes no behaviour: the tests pass unchanged.\n\
         Gain: {gain}; say the new number in the commit.\n\
         Follows: DECISIONS \"The Refactor lane makes the code better and changes no behaviour\"\n",
        m.what, m.number
    );
    Some((
        format!("refactor-find-{kind}-{}", slug_of(&m.what)),
        title,
        text,
    ))
}

/// One pass: nothing while the Refactor lane holds 3 items; else the measures with a number, in order, fill the room; a refused
/// add leaves its room to the next
pub fn finder_pass(w: &mut dyn FinderWorld) {
    let held = w.queued();
    let room = MOST_ITEMS.saturating_sub(held);
    if room == 0 {
        return;
    }
    let at = w.now();
    let measures = w.measures();
    let items: Vec<_> = measures.iter().filter_map(|m| find_item(m, &at)).collect();
    let unread = w.unread();
    if !unread.is_empty() {
        w.say(&format!(
            "finder: the Refactor lane holds {held} of {MOST_ITEMS}; could not read: {}",
            unread.join("; ")
        )); // not "nothing to queue": the read never ran
    }
    if items.is_empty() {
        if !unread.is_empty() {
            return;
        }
        return w.say(&format!("finder: the Refactor lane holds {held} of {MOST_ITEMS} and the measures show nothing to queue"));
    }
    let mut went = 0;
    for (name, title, text) in items {
        let (ok, said) = w.add(&name, &text, LANE);
        w.say(&format!("finder: {title} {said}"));
        went += usize::from(ok);
        if went == room {
            break;
        }
    }
    model_read(w, &measures);
}

/// The crate a reading names: a Shape reading is a crate already, an Unused one is a package (prw-core) named by its folder (core); a function, complex function or file lies in the folder
/// before `/src/`; a slow check or a lint names none
fn crate_of(m: &Measure) -> Option<String> {
    match m.kind {
        Kind::Shape => Some(m.what.clone()),
        Kind::Unused => Some(m.what.strip_prefix("prw-").unwrap_or(&m.what).to_string()), // machete names the package (prw-core), the folder is core
        Kind::Function | Kind::Complex | Kind::File => m
            .what
            .split_once("/src/")?
            .0
            .rsplit('/')
            .next()
            .map(str::to_string),
        Kind::Slow | Kind::Lint => None,
    }
}

/// The `TOP` crates the readings (with a number) name most, each with its readings; the same count: the crate seen first
pub fn worst_crates(measures: &[Measure]) -> Vec<(String, Vec<Measure>)> {
    let mut crates: Vec<(String, Vec<Measure>)> = vec![];
    for m in measures.iter().filter(|m| m.number > 0) {
        let Some(name) = crate_of(m) else { continue };
        match crates.iter_mut().find(|(seen, _)| *seen == name) {
            Some(seen) => seen.1.push(m.clone()),
            None => crates.push((name, vec![m.clone()])),
        }
    }
    crates.sort_by_key(|c| std::cmp::Reverse(c.1.len())); // a stable sort: the same count keeps the order seen
    crates.truncate(TOP);
    crates
}

/// The task of the weekly read: the worst crates with their readings, what to find, and the block each item is written in
pub fn read_prompt(tools: &str, repo: &str, crates: &[(String, Vec<Measure>)]) -> String {
    let named: String = crates
        .iter()
        .map(|(name, found)| {
            let each: Vec<String> = found
                .iter()
                .map(|m| format!("{} {}: {}", ask(m).0, m.what, m.number))
                .collect();
            format!("- {name}: {}\n", each.join("; "))
        })
        .collect();
    format!(
        "You are the finder's weekly read, and nobody is watching. The measures name these crates:\n{named}\n\
         Read these crates' code in {repo} and find what counts miss: a wrong owner, bug-prone code, a rule written twice. Read \
         DECISIONS.md's `- **` lines first. Leave the dev tools ({tools}) alone.\n\
         Write at most {MOST_ITEMS} items. A refactor changes no behaviour, and its tests pass unchanged. A bug goes to bugs.\n\
         Write each item in your answer as this block:\n\
         ITEM <refactor|bugs> <kebab-name>\n\
         **<title>** *(S|M|L · refactor)* (for a bug `· bug)*`), then what is wrong and where (file:line)\n\
         Gain: <a number and its unit>\n\
         Follows: DECISIONS \"<entry title>\"\n\
         END ITEM\n\
         Never edit code, commit or push. End with READY finder, or FAILED finder · <why>."
    )
}

/// The `ITEM <lane> <name>` … `END ITEM` blocks of an answer: (lane, name, text), the text with the lines between, ending in a newline
pub fn items_of(answer: &str) -> Vec<(String, String, String)> {
    let mut items = vec![];
    let mut open: Option<(String, String, String)> = None;
    for line in answer.lines() {
        if let Some(head) = line.trim().strip_prefix("ITEM ") {
            let mut words = head.split_whitespace();
            open = Some((
                words.next().unwrap_or_default().to_string(),
                words.next().unwrap_or_default().to_string(),
                String::new(),
            ));
        } else if line.trim() == "END ITEM" {
            items.extend(open.take());
        } else if let Some((_, _, text)) = open.as_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    items
}

/// Once a week, after the fill: one session reads the worst crates and its first `MOST_ITEMS` items are queued, each when it is in
/// the refactor or bugs lane, names its gain as a number and follows a DECISIONS entry. A read that was cut stamps no week
pub fn model_read(w: &mut dyn FinderWorld, measures: &[Measure]) {
    let started = w.seconds();
    let crates = worst_crates(measures);
    if w.last_read() + WEEK > started || crates.is_empty() || w.paused() {
        return;
    }
    let names: Vec<&str> = crates.iter().map(|(name, _)| name.as_str()).collect();
    w.say(&format!(
        "finder: the model read of {} starts",
        names.join(", ")
    ));
    let (tools, repo) = w.places();
    let Some(answer) = w.read(&read_prompt(&tools, &repo, &crates)) else {
        return w.say("finder: the model read was cut; the next pass tries again");
    };
    w.read_done(started);
    let decisions = w.decisions();
    for (lane, name, text) in items_of(&answer).into_iter().take(MOST_ITEMS) {
        match refusal(&lane, &text, &decisions) {
            Some(why) => w.say(&format!("finder: {name} not queued: {why}")),
            None => {
                let said = w.add(&name, &text, &lane).1;
                w.say(&format!("finder: {name} {said}"));
            }
        }
    }
}

/// Why an item of the model's is not queued: a lane that is no refactor or bugs, no gain as a number, no DECISIONS line, or a
/// DECISIONS title that is not in `decisions` (queue-add asks no Follows of a refactor or a bug); none when it is fine
fn refusal(lane: &str, text: &str, decisions: &str) -> Option<String> {
    if !matches!(lane, "refactor" | "bugs") {
        return Some(format!("lane {lane}"));
    }
    if !Checks::has_gain(text) {
        return Some("no gain as a number".to_string());
    }
    match Checks::follows_of(text) {
        None => Some("no DECISIONS line".to_string()),
        Some(title) => (!Checks::decisions_has_title(decisions, &title))
            .then(|| "DECISIONS has no such entry".to_string()),
    }
}

const FUNCTION_LINT: &str = "clippy::too_many_lines";
const COMPLEX_LINT: &str = "clippy::cognitive_complexity";

/// The lints of clippy's JSON lines counted by name, most first: each `message.code.code` that starts with "clippy::", but the two
/// that measure one function each (they are `functions_of`). A line that is no JSON is cargo's own
pub fn lints_of(printed: &str) -> Vec<Measure> {
    let mut count: Vec<(String, u64)> = vec![];
    for line in printed.lines() {
        let Ok(json) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(code) = json["message"]["code"]["code"]
            .as_str()
            .filter(|c| c.starts_with("clippy::") && *c != FUNCTION_LINT && *c != COMPLEX_LINT)
        else {
            continue;
        };
        match count.iter_mut().find(|(name, _)| name == code) {
            Some(seen) => seen.1 += 1,
            None => count.push((code.to_string(), 1)),
        }
    }
    count.sort_by_key(|c| Reverse(c.1)); // the same count: the one seen first
    count
        .into_iter()
        .take(TOP)
        .map(|(what, number)| Measure {
            kind: Kind::Lint,
            what,
            number,
        })
        .collect()
}

/// The worst `TOP` of `all`, most first (the same number: the first read); a number of 0 is dropped
fn worst(mut all: Vec<Measure>) -> Vec<Measure> {
    all.retain(|m| m.number > 0);
    all.sort_by_key(|m| Reverse(m.number));
    all.truncate(TOP);
    all
}

/// The long functions (Function) then the complex ones (Complex) of clippy's JSON lines, the worst `TOP` of each: what is the
/// primary span's `file:line`, the number the first one in the message, "(210/100)"
pub fn functions_of(printed: &str) -> Vec<Measure> {
    let (mut long, mut complex) = (vec![], vec![]);
    for line in printed.lines() {
        let Ok(json) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let message = &json["message"];
        let (kind, list) = match message["code"]["code"].as_str() {
            Some(FUNCTION_LINT) => (Kind::Function, &mut long),
            Some(COMPLEX_LINT) => (Kind::Complex, &mut complex),
            _ => continue,
        };
        let spans = message["spans"].as_array().map_or(&[][..], Vec::as_slice);
        let Some(span) = spans
            .iter()
            .find(|s| s["is_primary"] == true)
            .or(spans.first())
        else {
            continue;
        };
        let (Some(file), Some(at)) = (span["file_name"].as_str(), span["line_start"].as_u64())
        else {
            continue;
        };
        let number = message["message"]
            .as_str()
            .and_then(|t| t.split_once('('))
            .map_or(0, |(_, rest)| leading_number(rest));
        let what = match fn_name(span) {
            Some(name) => format!("{file}::{name}"), // the name stays when code above moves the function
            None => format!("{file}:{at}"),
        };
        list.push(Measure { kind, what, number });
    }
    [worst(long), worst(complex)].concat()
}

/// The name of the function a span's first source line shows: the word after `fn `
fn fn_name(span: &Value) -> Option<&str> {
    let line = span["text"][0]["text"].as_str()?;
    let rest = line.split_once("fn ")?.1.trim_start();
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    Some(&rest[..end]).filter(|name| !name.is_empty())
}

/// The digits a text starts with as a number (0: none)
fn leading_number(text: &str) -> u64 {
    text.chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

/// The slowest tests of a nextest log: its `PASS [   1.459s] (   1/2057) prw::testsuite a::b` lines; what is the text after the
/// `(n/m)`, the number the seconds rounded. A setup line (`SETUP PASS`) is not a test
pub fn slow_of(log: &str) -> Vec<Measure> {
    let all = log.lines().filter_map(|line| {
        let timed = line.trim_start().strip_prefix("PASS [")?;
        let (secs, rest) = timed.split_once("s]")?;
        let what = rest.split_once(')')?.1.trim();
        Some(Measure {
            kind: Kind::Slow,
            what: what.to_string(),
            number: secs.trim().parse::<f64>().ok()?.round() as u64,
        })
    });
    worst(all.collect())
}

/// The crates with the most strays in the shape guard's counts (`{"crate": {"count name": n, ...}, ...}`): the sum of each crate's counts
pub fn shape_of(json: &str) -> Vec<Measure> {
    let Ok(Value::Object(crates)) = serde_json::from_str::<Value>(json) else {
        return vec![];
    };
    let sum = |counts: &Value| {
        counts
            .as_object()
            .map_or(0, |c| c.values().filter_map(Value::as_u64).sum())
    };
    worst(
        crates
            .iter()
            .map(|(what, counts)| Measure {
                kind: Kind::Shape,
                what: what.clone(),
                number: sum(counts),
            })
            .collect(),
    )
}

/// The crates with the most unused dependencies in cargo machete's output: a line `<crate> -- <path>/Cargo.toml:` starts a crate,
/// each indented line under it is one dependency
pub fn unused_of(printed: &str) -> Vec<Measure> {
    let mut crates: Vec<Measure> = vec![];
    let mut in_crate = false;
    for line in printed.lines() {
        match line.split_once(" -- ") {
            Some((name, rest))
                if !line.starts_with(char::is_whitespace) && rest.ends_with("Cargo.toml:") =>
            {
                crates.push(Measure {
                    kind: Kind::Unused,
                    what: name.to_string(),
                    number: 0,
                });
                in_crate = true;
            }
            _ if in_crate && line.starts_with(char::is_whitespace) && !line.trim().is_empty() => {
                crates.last_mut().expect("in a crate").number += 1
            }
            _ => in_crate = false,
        }
    }
    worst(crates)
}

/// The lists taking turns: the first of each, then the second of each, and so on
pub fn worst_first(lists: Vec<Vec<Measure>>) -> Vec<Measure> {
    let mut lists: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    let mut out = vec![];
    loop {
        let before = out.len();
        out.extend(lists.iter_mut().filter_map(Iterator::next));
        if out.len() == before {
            return out;
        }
    }
}

/// The finder pass's world for real: the Refactor queue's folder, the measures read from the clone, queue-add and queue.log with
/// LANE's tag (the watchdog starts it with LANE=refactor)
struct Real {
    w: Ship,
    unread: Vec<String>, // the readers that failed in this pass, each with its why
}

impl Real {
    /// Clippy's pedantic pass over the clone's workspace (its JSON lines), with the complexity lint on
    fn clippy(&mut self) -> String {
        let mut clippy = Command::new(crate::program::Program::cargo());
        clippy
            .args([
                "clippy",
                "--workspace",
                "--message-format=json",
                "--",
                "-W",
                "clippy::pedantic",
                "-W",
                "clippy::cognitive_complexity",
            ])
            .current_dir(&self.w.q.branch.repo)
            .stdin(Stdio::null());
        self.ran("clippy", &mut clippy, CLIPPY_LIMIT, &[0])
    }

    /// Runs a reader's command: its log; when it ran past its limit or ended with a status not in `fine`, the reader is `unread`
    fn ran(&mut self, name: &str, cmd: &mut Command, limit: Duration, fine: &[i32]) -> String {
        let ended = limited::run(cmd, limit, &|| false, &mut |child| drop(child.kill()));
        if ended.timed_out {
            self.unread
                .push(format!("{name} ran past {} s", limit.as_secs()));
        } else if !fine.contains(&ended.status) {
            let why = ended
                .log
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("no word");
            self.unread.push(format!(
                "{name} ended with {}: {}",
                ended.status,
                why.trim()
            ));
        }
        ended.log
    }

    /// The crates' unused dependencies: cargo machete in the clone
    fn unused(&mut self) -> Vec<Measure> {
        let mut machete = Command::new(crate::program::Program::cargo());
        machete
            .arg("machete")
            .current_dir(&self.w.q.branch.repo)
            .stdin(Stdio::null());
        unused_of(&self.ran("cargo machete", &mut machete, MACHETE_LIMIT, &[0, 1]))
        // 1: it found some
    }

    /// The slowest tests of the newest cargo log in sessions/ that has a test line
    fn slow(&self) -> Vec<Measure> {
        let Ok(dir) = fs::read_dir(DevHome::of(&self.w.q.tools).join("sessions")) else {
            return vec![];
        };
        let mut logs: Vec<(std::time::SystemTime, PathBuf)> = dir
            .flatten()
            .filter(|e| {
                e.file_name().to_string_lossy().starts_with("cargo-")
                    && e.file_name().to_string_lossy().ends_with(".log")
            })
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        logs.sort_by_key(|l| Reverse(l.0)); // the newest first
        logs.iter()
            .find_map(|(_, path)| {
                Some(slow_of(&fs::read_to_string(path).ok()?)).filter(|m| !m.is_empty())
            })
            .unwrap_or_default()
    }

    /// The biggest .rs files under crates/, by lines
    fn files(&self) -> Vec<Measure> {
        let listed = self.w.git(&["ls-files", "crates/*.rs"]).stdout;
        let lines_of = |what: &str| {
            fs::read_to_string(self.w.q.branch.repo.join(what))
                .map_or(0, |text| text.lines().count() as u64)
        }; // gone since ls-files: no number, no item
        let mut sizes: Vec<Measure> = listed
            .lines()
            .filter(|l| !l.is_empty())
            .map(|what| Measure {
                kind: Kind::File,
                what: what.to_string(),
                number: lines_of(what),
            })
            .collect();
        sizes.sort_by_key(|m| Reverse(m.number));
        sizes.truncate(TOP);
        sizes
    }
}

impl FinderWorld for Real {
    fn queued(&mut self) -> usize {
        self.w.q.pairs.in_dir(LANE).len()
    }

    fn measures(&mut self) -> Vec<Measure> {
        self.unread.clear();
        let clippy = self.clippy();
        let (complex, functions): (Vec<_>, Vec<_>) = functions_of(&clippy)
            .into_iter()
            .partition(|m| m.kind == Kind::Complex);
        let shape = fs::read_to_string(self.w.q.branch.repo.join(SHAPE))
            .map(|json| shape_of(&json))
            .unwrap_or_else(|e| {
                self.unread.push(format!("{SHAPE}: {e}"));
                vec![]
            });
        let unused = self.unused();
        worst_first(vec![
            functions,
            complex,
            shape,
            unused,
            self.slow(),
            lints_of(&clippy),
            self.files(),
        ])
    }

    fn unread(&mut self) -> Vec<String> {
        std::mem::take(&mut self.unread)
    }

    fn paused(&mut self) -> bool {
        crate::control::holds::Holds::read(&DevHome::of(&self.w.q.tools).join("state"))
            .paused
            .contains_key(pause_id("finder"))
    }

    fn seconds(&mut self) -> i64 {
        jiff::Timestamp::now().as_second()
    }

    fn last_read(&mut self) -> i64 {
        fs::read_to_string(DevHome::of(&self.w.q.tools).join("state").join(READ_STAMP))
            .ok()
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or(0)
    }

    fn read_done(&mut self, at: i64) {
        drop(fs::write(
            DevHome::of(&self.w.q.tools).join("state").join(READ_STAMP),
            format!("{at}\n"),
        ));
    }

    fn places(&mut self) -> (String, String) {
        (
            self.w.q.tools.display().to_string(),
            self.w.q.branch.repo.display().to_string(),
        )
    }

    fn decisions(&mut self) -> String {
        fs::read_to_string(self.w.q.branch.repo.join("DECISIONS.md")).unwrap_or_default()
    }

    fn read(&mut self, task: &str) -> Option<String> {
        let flags = Flags {
            pauses: Some(String::new()),
            ..Flags::default()
        }; // no runner's Pause holds a read that runs; the finder's own holds its start (`model_read` looks at it first)
        read_answer(&SessionCmd::start_as(
            &self.w.q.tools,
            &self.w.q.branch.repo,
            task,
            "finder",
            Opts::default(),
            flags,
        ))
    }

    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String) {
        queueadd::add_job(&self.w.q, name, text, lane, false)
    }

    fn now(&mut self) -> String {
        crate::queue::Queue::now()
    }

    fn say(&mut self, line: &str) {
        self.w.say(line);
    }
}

/// A model read's answer text; none when a limit, the network, the login, the API credit or a Stop cut the session, or it left no answer
pub fn read_answer(end: &End) -> Option<String> {
    if end.cut_off() || end.stopped || end.answer.is_empty() {
        return None;
    }
    fs::read_to_string(&end.answer).ok()
}

/// `prw-dev run refactor-find`: one pass. Always 0: what it queued is in queue.log
pub fn main(tools: &Path) -> i32 {
    finder_pass(&mut Real {
        w: Ship::at(tools, ""),
        unread: vec![],
    });
    0
}
