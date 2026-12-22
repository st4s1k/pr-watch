use super::{limited, queueadd};
use crate::cmds::devhome::DevHome;
use crate::decisionlist::DecisionList;
use crate::queue::checks::Checks;
use crate::queue::text::slug_of;
use crate::reader::holds::pause_id;
use crate::reader::jobclock::WEEK;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::{End, Opts};
use crate::ship::release::ShipRelease as _;
use crate::ship::warning::Warning;
use crate::ship::world::Real as Ship;
use serde_json::Value;
use std::cmp::Reverse;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const MOST_ITEMS: usize = 3;
const TOP: usize = 3;
const CLIPPY_LIMIT: Duration = Duration::from_secs(600);
const MACHETE_LIMIT: Duration = Duration::from_secs(120);
const LANE: &str = "refactor";
pub const READ_STAMP: &str = ".finder-read";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Lint,
    File,
    Function,
    Complex,
    Unused,
    Repaired,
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

fn ask(m: &Measure) -> (&'static str, String, String) {
    let (what, n) = (&m.what, m.number);
    match m.kind {
        Kind::Lint => (
            "lint",
            format!("Clear the clippy pedantic lint {what}."),
            format!("{n} lints cleared"),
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
        Kind::Unused => (
            "unused",
            format!("Remove the unused dependencies of {what}."),
            format!("{n} unused dependencies removed"),
        ),
        Kind::Repaired => ("repaired", String::new(), String::new()),
    }
}

pub fn find_item(m: &Measure, at: &str) -> Option<(String, String, String)> {
    if m.number == 0 || m.kind == Kind::Repaired {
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
        Kind::Unused => Some(m.what.strip_prefix("prw-").unwrap_or(&m.what).to_string()),
        Kind::Function | Kind::Complex | Kind::File | Kind::Repaired => m
            .what
            .split_once("/src/")?
            .0
            .rsplit('/')
            .next()
            .map(str::to_string),
        Kind::Lint => None,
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
            .map(|m| {
                if m.kind == Kind::Repaired {
                    format!("repaired {}: {} fix commits in 30 days", m.what, m.number)
                } else {
                    format!("{} {}: {}", ask(m).0, m.what, m.number)
                }
            })
            .collect();
        let _ = writeln!(out, "- {name}: {}", each.join("; "));
        if found.iter().any(|m| m.kind == Kind::Repaired) {
            let _ = writeln!(out, "  Read the repaired files first, in that order.");
        }
        out
    });
    let decisions = DecisionList::ask_in(Path::new(repo));
    format!(
        "You are the finder's weekly read, and nobody is watching. The measures name these crates:\n{named}\n\
         Read these crates' code in {repo} and find what counts miss: a wrong owner, bug-prone code, a rule written twice. Read \
         the settled choices first ({decisions}). Leave the dev tools ({tools}) alone.\n\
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

pub fn counted_files(listed: &str) -> Vec<&str> {
    listed
        .lines()
        .filter(|l| !l.is_empty() && !l.contains("/tests/"))
        .collect()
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

pub fn repaired_of(commits: &[Vec<String>]) -> Vec<Measure> {
    let mut counts: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    for files in commits {
        let mut seen = std::collections::HashSet::new();
        for path in files {
            if !path.starts_with("crates/")
                || !Path::new(path)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
                || path.split('/').any(|p| p == "tests" || p == "tests.rs")
                || !seen.insert(path.as_str())
            {
                continue;
            }
            *counts.entry(path.clone()).or_default() += 1;
        }
    }
    let mut by_crate: std::collections::BTreeMap<String, Vec<Measure>> =
        std::collections::BTreeMap::new();
    for (what, number) in counts {
        let m = Measure {
            kind: Kind::Repaired,
            what,
            number,
        };
        if let Some(name) = crate_of(&m) {
            by_crate.entry(name).or_default().push(m);
        }
    }
    let mut out = vec![];
    for mut list in by_crate.into_values() {
        list.sort_by(|a, b| {
            Reverse(a.number)
                .cmp(&Reverse(b.number))
                .then_with(|| a.what.cmp(&b.what))
        });
        list.truncate(TOP);
        out.extend(list);
    }
    out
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

    fn unused(&mut self) -> Vec<Measure> {
        let mut machete = Command::new(crate::program::Program::cargo());
        machete
            .arg("machete")
            .current_dir(&self.w.q.branch.repo)
            .stdin(Stdio::null());
        unused_of(&self.ran("cargo machete", &mut machete, MACHETE_LIMIT, &[0, 1]))
    }

    fn files(&self) -> Vec<Measure> {
        let listed = self.w.git(&["ls-files", "crates/*.rs"]).stdout;
        let lines_of = |what: &str| {
            fs::read_to_string(self.w.q.branch.repo.join(what))
                .map_or(0, |text| text.lines().count() as u64)
        };
        let mut sizes: Vec<Measure> = counted_files(&listed)
            .into_iter()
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

    fn repaired(&self) -> Vec<Measure> {
        let log = self.w.q.branch.git(&[
            "log",
            "--since=30 days ago",
            "--format=%s",
            "--",
            "done/bugs",
        ]);
        if !log.ok() {
            return vec![];
        }
        let mut seen = std::collections::HashSet::new();
        let mut commits = vec![];
        for subject in log.stdout.lines() {
            let Some((named, sha)) = subject
                .strip_prefix("done: ")
                .and_then(|s| s.strip_suffix(')'))
                .and_then(|s| s.rsplit_once(" ("))
            else {
                continue;
            };
            let hex = !sha.is_empty() && sha.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
            if !hex || named.is_empty() || !seen.insert(sha.to_string()) {
                continue;
            }
            let diff = self
                .w
                .git(&["diff-tree", "--no-commit-id", "--name-only", "-r", sha]);
            if !diff.ok() {
                continue;
            }
            commits.push(
                diff.stdout
                    .lines()
                    .filter(|l| !l.is_empty())
                    .map(str::to_string)
                    .collect(),
            );
        }
        repaired_of(&commits)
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
        let unused = self.unused();
        worst_first(vec![
            functions,
            complex,
            unused,
            lints_of(&clippy),
            self.files(),
            self.repaired(),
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
