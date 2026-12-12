use super::{limited, queueadd};
use crate::cmds::devhome::DevHome;
use crate::queue::checks::Checks;
use crate::queue::text::slug_of;
use crate::reader::holds::pause_id;
use crate::reader::jobclock::WEEK;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::{End, Opts};
use crate::ship::prw::Prw;
use crate::ship::release::ShipRelease as _;
use crate::ship::warning::Warning;
use crate::ship::world::Real as Ship;
use crate::whole::Whole;
use serde_json::Value;
use std::cmp::Reverse;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub const MOST_ITEMS: usize = 3;
const TOP: usize = 3;
const CLIPPY_LIMIT: Duration = Duration::from_secs(600);
const MACHETE_LIMIT: Duration = Duration::from_secs(120);
const SHAPE: &str = "crates/ticket-workflow/tests/testsuite/code_shape.json";
const LANE: &str = "refactor";
pub const READ_STAMP: &str = ".finder-read";
const SPANS_STAMP: &str = ".finder-spans-day";
const PRW_LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Lint,
    Slow,
    File,
    Function,
    Complex,
    Shape,
    Unused,
    Span,
    Step,
    Tokens,
    Fails,
    Refusals,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Measure {
    pub kind: Kind,
    pub what: String,
    pub number: u64,
}

pub trait FinderWorld {
    fn queued(&mut self) -> usize;
    fn measures(&mut self) -> Vec<Measure>;
    fn unread(&mut self) -> Vec<String>;
    fn paused(&mut self) -> bool;
    fn seconds(&mut self) -> i64;
    fn last_read(&mut self) -> i64;
    fn read_done(&mut self, at: i64);
    fn decisions(&mut self) -> String;
    fn places(&mut self) -> (String, String);
    fn read(&mut self, task: &str) -> Option<String>;
    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String);
    fn now(&mut self) -> String;
    fn say(&mut self, line: &str);
}

pub(super) fn ask(m: &Measure) -> (&'static str, String, String) {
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
        Kind::Span => (
            "span",
            format!("Make the span {what} faster."),
            format!("{n} ms saved at p95"),
        ),
        Kind::Step => (
            "step",
            format!("Make the {what} step faster"),
            if what.starts_with("wait:") {
                format!("{n} min a day")
            } else {
                format!("{n} min at p95")
            },
        ),
        Kind::Tokens => (
            "tokens",
            format!("Cut the tokens of {what}"),
            format!("{n} k tokens at p95"),
        ),
        Kind::Fails => (
            "fails",
            format!("Find why {what} fails again and again"),
            format!("{n} fails a day"),
        ),
        Kind::Refusals => (
            "refusals",
            format!("Check why {what} refuses so often"),
            format!("{n} refusals a day"),
        ),
    }
}

pub fn find_item(m: &Measure, at: &str) -> Option<(String, String, String)> {
    if m.number == 0 {
        return None;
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
        ));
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

fn crate_of(m: &Measure) -> Option<String> {
    match m.kind {
        Kind::Shape => Some(m.what.clone()),
        Kind::Unused => Some(m.what.strip_prefix("prw-").unwrap_or(&m.what).to_string()),
        Kind::Function | Kind::Complex | Kind::File => m
            .what
            .split_once("/src/")?
            .0
            .rsplit('/')
            .next()
            .map(str::to_string),
        Kind::Slow
        | Kind::Lint
        | Kind::Span
        | Kind::Step
        | Kind::Tokens
        | Kind::Fails
        | Kind::Refusals => None,
    }
}

pub fn worst_crates(measures: &[Measure]) -> Vec<(String, Vec<Measure>)> {
    let mut crates: Vec<(String, Vec<Measure>)> = vec![];
    for m in measures.iter().filter(|m| m.number > 0) {
        let Some(name) = crate_of(m) else { continue };
        match crates.iter_mut().find(|(seen, _)| *seen == name) {
            Some(seen) => seen.1.push(m.clone()),
            None => crates.push((name, vec![m.clone()])),
        }
    }
    crates.sort_by_key(|c| std::cmp::Reverse(c.1.len()));
    crates.truncate(TOP);
    crates
}

pub fn read_prompt(tools: &str, repo: &str, crates: &[(String, Vec<Measure>)]) -> String {
    let named: String = crates.iter().fold(String::new(), |mut out, (name, found)| {
        let each: Vec<String> = found
            .iter()
            .map(|m| format!("{} {}: {}", ask(m).0, m.what, m.number))
            .collect();
        let _ = writeln!(out, "- {name}: {}", each.join("; "));
        out
    });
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
        if let Some(why) = refusal(&lane, &text, &decisions) {
            w.say(&format!("finder: {name} not queued: {why}"));
        } else {
            let said = w.add(&name, &text, &lane).1;
            w.say(&format!("finder: {name} {said}"));
        }
    }
}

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
pub const CLIPPY_ARGS: [&str; 8] = [
    "clippy",
    "--workspace",
    "--message-format=json",
    "--",
    "-W",
    FUNCTION_LINT,
    "-W",
    COMPLEX_LINT,
];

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
        let file = Warning::primary(&json["message"]).and_then(|span| span["file_name"].as_str());
        if file.is_some_and(|file| Warning::allowed(file, code)) {
            continue;
        }
        match count.iter_mut().find(|(name, _)| name == code) {
            Some(seen) => seen.1 += 1,
            None => count.push((code.to_string(), 1)),
        }
    }
    count.sort_by_key(|c| Reverse(c.1));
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

fn worst(mut all: Vec<Measure>) -> Vec<Measure> {
    all.retain(|m| m.number > 0);
    all.sort_by_key(|m| Reverse(m.number));
    all.truncate(TOP);
    all
}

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
            Some(name) => format!("{file}::{name}"),
            None => format!("{file}:{at}"),
        };
        list.push(Measure { kind, what, number });
    }
    [worst(long), worst(complex)].concat()
}

fn fn_name(span: &Value) -> Option<&str> {
    let line = span["text"][0]["text"].as_str()?;
    let rest = line.split_once("fn ")?.1.trim_start();
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    Some(&rest[..end]).filter(|name| !name.is_empty())
}

fn leading_number(text: &str) -> u64 {
    text.chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

pub fn slow_of(log: &str) -> Vec<Measure> {
    let all = log.lines().filter_map(|line| {
        let timed = line.trim_start().strip_prefix("PASS [")?;
        let (secs, rest) = timed.split_once("s]")?;
        let what = rest.split_once(')')?.1.trim();
        Some(Measure {
            kind: Kind::Slow,
            what: what.to_string(),
            number: Whole::unsigned(secs.trim().parse::<f64>().ok()?.round()),
        })
    });
    worst(all.collect())
}

pub fn spans_of(day: &Value, read_day: &str) -> Vec<Measure> {
    if day["day"].as_str().is_none_or(|kept| kept == read_day) {
        return vec![];
    }
    let over = |row: &Value| {
        let over = row["p95_ms"].as_f64()? - row["budget_ms"].as_f64()?;
        Some(Measure {
            kind: Kind::Span,
            what: row["span"].as_str()?.to_string(),
            number: Whole::unsigned(over.round().max(0.0)),
        })
    };
    worst(
        day["spans"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(over)
            .collect(),
    )
}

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
                if let Some(last) = crates.last_mut() {
                    last.number += 1;
                }
            }
            _ => in_crate = false,
        }
    }
    worst(crates)
}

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

struct Real {
    w: Ship,
    unread: Vec<String>,
}

impl Real {
    fn clippy(&mut self) -> String {
        let mut clippy = Command::new(crate::program::Program::cargo());
        clippy
            .args(CLIPPY_ARGS)
            .current_dir(&self.w.q.branch.repo)
            .stdin(Stdio::null());
        self.ran("clippy", &mut clippy, CLIPPY_LIMIT, &[0])
    }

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

    fn spans(&mut self) -> Vec<Measure> {
        let stamp = DevHome::of(&self.w.q.tools).join("state").join(SPANS_STAMP);
        let read_day = fs::read_to_string(&stamp).unwrap_or_default();
        let asked = Prw::ask(
            &Prw::path(&self.w.q.tools),
            &["logs", "spans", "--json"],
            PRW_LIMIT,
        );
        match asked {
            Ok(day) => {
                let found = spans_of(&day, read_day.trim());
                if let Some(kept) = day["day"].as_str() {
                    drop(fs::write(&stamp, format!("{kept}\n")));
                }
                found
            }
            Err(why) => {
                self.unread.push(format!("prw logs spans: {why}"));
                vec![]
            }
        }
    }

    fn unused(&mut self) -> Vec<Measure> {
        let mut machete = Command::new(crate::program::Program::cargo());
        machete
            .arg("machete")
            .current_dir(&self.w.q.branch.repo)
            .stdin(Stdio::null());
        unused_of(&self.ran("cargo machete", &mut machete, MACHETE_LIMIT, &[0, 1]))
    }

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
        logs.sort_by_key(|l| Reverse(l.0));
        logs.iter()
            .find_map(|(_, path)| {
                Some(slow_of(&fs::read_to_string(path).ok()?)).filter(|m| !m.is_empty())
            })
            .unwrap_or_default()
    }

    fn files(&self) -> Vec<Measure> {
        let listed = self.w.git(&["ls-files", "crates/*.rs"]).stdout;
        let lines_of = |what: &str| {
            fs::read_to_string(self.w.q.branch.repo.join(what))
                .map_or(0, |text| text.lines().count() as u64)
        };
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
        let shape = fs::read_to_string(self.w.q.branch.repo.join(SHAPE)).map_or_else(
            |e| {
                self.unread.push(format!("{SHAPE}: {e}"));
                vec![]
            },
            |json| shape_of(&json),
        );
        let unused = self.unused();
        worst_first(vec![
            self.spans(),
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
        };
        read_answer(&SessionCmd::start_as(
            &self.w.q.tools,
            &self.w.q.branch.repo,
            task,
            "finder",
            Opts::default(),
            flags,
        ))
    }

    fn add(&mut self, _name: &str, text: &str, lane: &str) -> (bool, String) {
        queueadd::add_job(&self.w.q, text, lane, false)
    }

    fn now(&mut self) -> String {
        crate::queue::Queue::now()
    }

    fn say(&mut self, line: &str) {
        self.w.say(line);
    }
}

pub fn read_answer(end: &End) -> Option<String> {
    if end.cut_off() || end.stopped || end.answer.is_empty() {
        return None;
    }
    fs::read_to_string(&end.answer).ok()
}

pub fn main(tools: &Path) -> i32 {
    finder_pass(&mut Real {
        w: Ship::at(tools, ""),
        unread: vec![],
    });
    0
}
