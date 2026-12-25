pub use super::refactoraudit::RefactorAudit;
pub use super::silentdrops::{SilentDropScan, SilentDrops};
use super::{files, limited, queueadd};
use crate::cmds::devhome::DevHome;
use crate::control::SessionHost;
use crate::program::Program;
use crate::queue::text::slug_of;
use crate::reader::holds::pause_id;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::{End, Opts};
use crate::ship::release::ShipRelease as _;
use crate::ship::warning::Warning;
use crate::ship::world::Real as Ship;
use crate::watchdog::daily::{FINDER, FINDER_TRIED};
use crate::Error;
use serde_json::Value;
use std::cmp::Reverse;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const MOST_ITEMS: usize = 3;
const TOP: usize = 3;
const CLIPPY_LIMIT: Duration = Duration::from_secs(600);
const MACHETE_LIMIT: Duration = Duration::from_secs(120);
const LANE: &str = "refactor";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Lint,
    File,
    Function,
    Complex,
    Unused,
    SilentDrop,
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
    fn last_diff_read(&mut self) -> i64;
    fn diff_read_done(&mut self, at: i64);
    fn recent_diff(&mut self) -> String;
    fn decisions(&mut self) -> String;
    fn places(&mut self) -> (String, String);
    fn read(&mut self, task: &str) -> Option<String>;
    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String);
    fn now(&mut self) -> String;
    fn say(&mut self, line: &str);
    fn needs_let_underscore_lint(&mut self) -> bool {
        false
    }
}

pub(super) fn ask(m: &Measure) -> (&'static str, String, String) {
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
        Kind::SilentDrop => (
            "silent-drop",
            format!("Handle silent error drops in {what}."),
            format!("{n} silent drops removed in {what}"),
        ),
        Kind::Repaired => ("repaired", String::new(), String::new()),
    }
}

pub fn find_item(m: &Measure, at: &str) -> Option<(String, String, String)> {
    if m.number == 0 || m.kind == Kind::Repaired {
        return None;
    }
    let (kind, title, gain) = ask(m);
    let note = if m.kind == Kind::SilentDrop {
        " Handle or propagate each dropped Result or Option cleanly rather than adding crutches."
    } else {
        ""
    };
    let text = format!(
        "**{title}** *(S · refactor)* Found by the finder pass ({at}), measure: {kind} {}, {}. It changes no behaviour: the tests pass unchanged.{note}\n\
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

pub fn lane_of(m: &Measure) -> &'static str {
    let is_dev = match m.kind {
        Kind::File | Kind::Function | Kind::Complex | Kind::Repaired => m.what.starts_with("dev/"),
        Kind::SilentDrop | Kind::Unused => {
            matches!(m.what.as_str(), "prw-dev" | "ticketboard" | "cargo-slot")
        }
        Kind::Lint => false,
    };
    if is_dev {
        "tools"
    } else {
        LANE
    }
}

pub fn finder_pass(w: &mut dyn FinderWorld) {
    finder_pass_now(w, false);
}

pub fn finder_pass_now(w: &mut dyn FinderWorld, now: bool) {
    let at = w.now();
    let held = w.queued();
    let room = MOST_ITEMS.saturating_sub(held);
    if room > 0 {
        let measures = w.measures();
        let items: Vec<_> = measures
            .iter()
            .filter_map(|m| find_item(m, &at).map(|item| (item, lane_of(m))))
            .collect();
        let unread = w.unread();
        if !unread.is_empty() {
            w.say(&format!(
                "finder: the Refactor lane holds {held} of {MOST_ITEMS}; could not read: {}",
                unread.join("; ")
            ));
        }
        if items.is_empty() {
            if unread.is_empty() {
                w.say(&format!("finder: the Refactor lane holds {held} of {MOST_ITEMS} and the measures show nothing to queue"));
            }
        } else {
            let mut went = 0;
            for ((name, title, text), lane) in items {
                let (ok, said) = w.add(&name, &text, lane);
                w.say(&format!("finder: {title} {said}"));
                went += usize::from(ok);
                if went == room {
                    break;
                }
            }
            RefactorAudit::model_read(w, &measures);
        }
    }
    if w.needs_let_underscore_lint() {
        let (name, title, text) = SilentDrops::enable_item(&at);
        let (_, said) = w.add(&name, &text, "tools");
        w.say(&format!("finder: {title} {said}"));
    }
    RefactorAudit::diff_read_with(w, now);
}

fn crate_of(m: &Measure) -> Option<String> {
    match m.kind {
        Kind::Unused | Kind::SilentDrop => {
            if m.what == "prw-dev" {
                Some("prw-dev".to_string())
            } else {
                Some(m.what.strip_prefix("prw-").unwrap_or(&m.what).to_string())
            }
        }
        Kind::Function | Kind::Complex | Kind::File | Kind::Repaired => {
            let dir = m.what.split_once("/src/")?.0.rsplit('/').next()?;
            Some(if dir == "board-window" {
                "prw-dev".to_string()
            } else {
                dir.to_string()
            })
        }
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
            if !(path.starts_with("crates/") || path.starts_with("dev/"))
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
    let_underscores: Option<u64>,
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
            self.unread.push(format!(
                "{name} ended with {}: {}",
                ended.status,
                ended.last_line()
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
        let listed = self.w.git(&["ls-files", "crates/*.rs", "dev/*.rs"]).stdout;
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
            "done/tools",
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
        let drops = SilentDrops::scan(&self.w.q.branch.repo);
        self.let_underscores = Some(drops.let_underscores);
        worst_first(vec![
            functions,
            complex,
            unused,
            drops.measures,
            lints_of(&clippy),
            self.files(),
            self.repaired(),
        ])
    }

    fn unread(&mut self) -> Vec<String> {
        std::mem::take(&mut self.unread)
    }

    fn paused(&mut self) -> bool {
        crate::control::holds::Holds::bars(
            &DevHome::of(&self.w.q.tools).join("state"),
            pause_id("finder"),
        )
        .is_some()
    }

    fn seconds(&mut self) -> i64 {
        jiff::Timestamp::now().as_second()
    }

    fn last_read(&mut self) -> i64 {
        fs::read_to_string(
            DevHome::of(&self.w.q.tools)
                .join("state")
                .join(RefactorAudit::READ_STAMP),
        )
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0)
    }

    fn read_done(&mut self, at: i64) {
        drop(fs::write(
            DevHome::of(&self.w.q.tools)
                .join("state")
                .join(RefactorAudit::READ_STAMP),
            format!("{at}\n"),
        ));
    }

    fn last_diff_read(&mut self) -> i64 {
        fs::read_to_string(
            DevHome::of(&self.w.q.tools)
                .join("state")
                .join(RefactorAudit::DIFF_READ_STAMP),
        )
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0)
    }

    fn diff_read_done(&mut self, at: i64) {
        drop(fs::write(
            DevHome::of(&self.w.q.tools)
                .join("state")
                .join(RefactorAudit::DIFF_READ_STAMP),
            format!("{at}\n"),
        ));
    }

    fn recent_diff(&mut self) -> String {
        let fetched = self.w.git(&["fetch", "-q", "origin", "main"]);
        if !fetched.ok() {
            self.say(&format!(
                "finder: could not fetch origin/main: {}",
                fetched.stderr.trim()
            ));
        }
        let log = self.w.git(&[
            "log",
            "--since=24 hours ago",
            "--no-merges",
            "--format=%h %ai %s",
            "--stat",
            "origin/main",
            "--",
            "crates/",
            "dev/",
        ]);
        if !log.ok() {
            self.say(&format!(
                "finder: could not read origin/main log: {}",
                log.stderr.trim()
            ));
            return String::new();
        }
        log.stdout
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

    fn needs_let_underscore_lint(&mut self) -> bool {
        if SilentDrops::lint_enabled(&self.w.q.branch.repo) {
            return false;
        }
        let count = self
            .let_underscores
            .unwrap_or_else(|| SilentDrops::scan(&self.w.q.branch.repo).let_underscores);
        count == 0
    }
}

pub fn read_answer(end: &End) -> Option<String> {
    if end.cut_off() || end.stopped || end.answer.is_empty() {
        return None;
    }
    fs::read_to_string(&end.answer).ok()
}

pub fn real(tools: &Path) -> impl FinderWorld {
    Real {
        w: Ship::at(tools, ""),
        unread: vec![],
        let_underscores: None,
    }
}

fn stamp_tried(tools: &Path) {
    let stamp = DevHome::of(tools).join("state").join(FINDER_TRIED);
    drop(files::put_unique(
        &stamp,
        &format!("{}\n", jiff::Timestamp::now().as_second()),
    ));
}

pub fn start(tools: &Path, host: &dyn SessionHost) -> Result<String, Error> {
    if host.has(FINDER) {
        return Ok("a refactor finder pass already runs".into());
    }
    host.start(
        FINDER,
        &format!(
            "LANE=refactor {} refactor-find --now",
            Program::utility_line(tools)
        ),
    );
    if !host.has(FINDER) {
        return Err(Error::Failed(
            "session host did not start the refactor finder".into(),
        ));
    }
    Ok(format!(
        "refactor finder started: {}",
        crate::control::attach_hint(FINDER)
    ))
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        [] => {
            finder_pass_now(&mut real(tools), false);
            stamp_tried(tools);
            0
        }
        ["--now"] => {
            finder_pass_now(&mut real(tools), true);
            stamp_tried(tools);
            0
        }
        ["start"] => match crate::control::mux(tools).and_then(|host| start(tools, &host)) {
            Ok(said) => {
                println!("{said}");
                0
            }
            Err(why) => {
                eprintln!("{why}");
                1
            }
        },
        _ => {
            eprintln!("refactor-find: unknown arguments {}", words.join(" "));
            2
        }
    }
}
