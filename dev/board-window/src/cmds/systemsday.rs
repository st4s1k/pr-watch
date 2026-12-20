use super::brokenlist::BrokenList;
use super::brokentests::Broken;
use super::optimizer::open_waiting_topic;
use super::{queueadd, systemsrun};
use crate::cmds::devhome::DevHome;
use crate::queue::ran::Ran;
use crate::ship::cargo::Cargo;
use crate::ship::release::ShipRelease as _;
use crate::ship::short;
use crate::ship::world::Real as Ship;
use lazy_regex::regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const SYSTEMS: [&str; 3] = ["windows", "linux", "macos"];
pub const WAIT_MINUTES: u64 = 60;
pub const SILENT: [&str; 2] = ["cancelled", "timed_out"];
pub const QUEUE_FIX_ITEMS: bool = true;
const SEEN: &str = ".systems-day";

pub fn system_of(job: &str) -> &str {
    job.split('-').next().unwrap_or(job)
}

pub fn say_error(errors: &mut BTreeMap<String, String>, system: &str, text: &str) {
    match errors.get_mut(system) {
        Some(said) if said.split("; ").any(|part| part == text) => {}
        Some(said) => {
            said.push_str("; ");
            said.push_str(text);
        }
        None => {
            errors.insert(system.to_string(), text.to_string());
        }
    }
}

pub fn add_broken(all: &mut BTreeMap<String, Broken>, system: &str, found: Broken) {
    let merged = match all.remove(system) {
        Some(before) => before.merged(found),
        None => found,
    };
    all.insert(system.to_string(), merged);
}

pub struct ExistingBug {
    pub title: String,
    pub body: String,
}

pub trait DayWorld {
    fn head(&mut self) -> String;
    fn seen(&mut self) -> String;
    fn see(&mut self, sha: &str);
    fn changed(&mut self, sha: &str) -> Vec<String>;
    fn systems(&mut self, sha: &str, log: &str) -> BTreeMap<String, String>;
    fn system_error(&mut self, system: &str) -> String;
    fn system_tests(&mut self, system: &str) -> Option<Broken>;
    fn listed(&mut self, system: &str) -> Vec<String>;
    fn list(&mut self, system: &str, names: &[String]);
    fn list_path(&mut self, system: &str) -> String;
    fn topic_open(&mut self, topic: &str) -> bool;
    fn open_topic(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String);
    fn systems_log(&mut self, sha: &str) -> String;
    fn open_bugs(&mut self) -> Vec<ExistingBug>;
    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String);
    fn now(&mut self) -> String;
    fn say(&mut self, line: &str);
}

pub struct Found {
    pub bad: Vec<String>,
    pub green: Vec<String>,
    pub quiet: Vec<String>,
    pub log: String,
}

pub fn systems_check(w: &mut dyn DayWorld, sha: &str) -> Found {
    if !w.changed(sha).iter().any(|path| Cargo::is_rust(path)) {
        return Found {
            bad: vec![],
            green: vec![],
            quiet: vec![],
            log: String::new(),
        };
    }
    let log = w.systems_log(sha);
    let at = format!("systems {}:", short(sha));
    let all = SYSTEMS.join(", ");
    w.say(&format!("{at} runs on {all}"));
    let answer = w.systems(sha, &log);
    let of = |system: &str| answer.get(system).map_or("", String::as_str);
    let names = |keep: &dyn Fn(&str) -> bool| {
        SYSTEMS
            .iter()
            .filter(|s| keep(s))
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
    };
    let quiet = names(&|s| of(s).is_empty() || SILENT.contains(&of(s)));
    let bad = names(&|s| !quiet.iter().any(|q| q == s) && of(s) != "success");
    if !bad.is_empty() {
        w.say(&format!("{at} fails on {}", bad.join(", ")));
    }
    if !quiet.is_empty() {
        w.say(&format!(
            "{at} no answer from {} (log {log})",
            quiet.join(", ")
        ));
    }
    let green = bad.is_empty() && quiet.is_empty();
    let passed = names(&|s| of(s) == "success");
    if green {
        w.say(&format!("{at} {all} green"));
    }
    Found {
        bad,
        green: passed,
        quiet,
        log: if green { String::new() } else { log },
    }
}

pub fn fix_item(
    system: &str,
    sha: &str,
    log: &str,
    at: &str,
    error: &str,
) -> (String, String, String) {
    let sha7 = short(sha);
    let title = format!("{system} fails on {sha7}.");
    let file = log.rsplit('/').next().unwrap_or(log);
    let detail = if error.trim().is_empty() {
        String::new()
    } else {
        format!(" Error: {}.", error.trim())
    };
    let text = format!(
        "**{title}** *(S · bug)* Found by the check of the three systems on main's head {sha7} ({at}): \
         cargo fmt, clippy or test fails on {system}.{detail} The failed job's log is {{DEV_HOME}}/sessions/{file}: read it and find the cause. \
         Fix the code for that system, and keep what differs per system behind the core adapter (dev/specs/rust-migration.md, \
         rule 4). Add a test that fails without the fix, where this Mac can run it. The next check runs after the next release and checks {system} again.\n"
    );
    (format!("systems-{system}-{sha7}"), title, text)
}

pub const MOST_ITEM_TESTS: usize = 10;

pub fn tests_item(
    system: &str,
    sha: &str,
    log: &str,
    at: &str,
    names: &[String],
) -> (String, String, String) {
    let sha7 = short(sha);
    let title = format!("{system} fails on {sha7}.");
    let file = log.rsplit('/').next().unwrap_or(log);
    let text = format!(
        "**{title}** *(S · bug)* Found by the check of the three systems on main's head {sha7} ({at}): \
         {} tests fail or hang on {system} that the check before did not list: {}. The failed job's log is {{DEV_HOME}}/sessions/{file}: \
         read it for each test's message and find the cause. Fix the code for that system, and keep what differs per system behind the core adapter \
         (dev/specs/rust-migration.md, rule 4). Add a test that fails without the fix, where this Mac can run it. The next check runs after the next \
         release and checks {system} again.\n",
        names.len(),
        names.join("; ")
    );
    (format!("systems-{system}-{sha7}"), title, text)
}

pub fn duplicate_tests<'a>(
    existing: &'a [ExistingBug],
    system: &str,
    names: &[String],
) -> Option<&'a str> {
    let prefix = format!("{} fails on ", system.to_ascii_lowercase());
    existing
        .iter()
        .find(|bug| {
            bug.title.to_ascii_lowercase().starts_with(&prefix)
                && names.iter().all(|name| bug.body.contains(name))
        })
        .map(|bug| bug.title.as_str())
}

fn tests_topic(
    system: &str,
    sha: &str,
    at: &str,
    log: &str,
    list: &str,
    broken: &Broken,
    new: usize,
) -> (String, String, String) {
    let topic = format!("systems-{system}");
    let day = at.split(' ').next().unwrap_or(at);
    let sha7 = short(sha);
    let line = broken.line();
    let text = format!(
        "# {topic}\n\n\
         State: open. Opened: {day}\n\n\
         {new} new failed or hung tests on {system} at main's head {sha7}, more than {MOST_ITEM_TESTS}: one item cannot hold them.\n\n\
         ## Facts\n\n\
         - The check of the three systems on {sha7} said for {system}: {line}.\n\
         - The list of every failed and hung {system} test, one a line: {list}. The run's log: {log}.\n"
    );
    let brief = format!(
        "Read the list of failed and hung {system} tests at {list} (the run's log: {log}). Group the tests by cause, app faults first, \
         and queue one item per cause; leave out tests that a queued item already names (`prw-dev run overlap`, the queue's folders)."
    );
    (topic, text, brief)
}

fn report_tests(
    w: &mut dyn DayWorld,
    system: &str,
    head: &str,
    log: &str,
    existing: &[ExistingBug],
    broken: &Broken,
) {
    let before = w.listed(system);
    let new = broken.new_since(&before);
    w.list(system, &broken.listed_after(&before));
    w.say(&format!(
        "systems {}: {system}: {}, log {log}",
        short(head),
        broken.line()
    ));
    if new.is_empty() {
        return;
    }
    let topic = format!("systems-{system}");
    if w.topic_open(&topic) {
        return w.say(&format!(
            "  {system}: {} new, topic {topic} is open",
            new.len()
        ));
    }
    if new.len() <= MOST_ITEM_TESTS {
        if let Some(title) = duplicate_tests(existing, system, &new) {
            return w.say(&format!("  {system}: skipped, already open ({title})"));
        }
        let (name, _, text) = tests_item(system, head, log, &w.now(), &new);
        let (_, said) = w.add(&name, &text, "bugs");
        return w.say(&format!("  {system}: {said}"));
    }
    let list = w.list_path(system);
    let (topic, text, brief) = tests_topic(system, head, &w.now(), log, &list, broken, new.len());
    let (_, said) = w.open_topic(&topic, &text, &brief);
    w.say(&format!("  {system}: {said}"));
}

fn report_error(
    w: &mut dyn DayWorld,
    system: &str,
    head: &str,
    log: &str,
    existing: &[ExistingBug],
) {
    let error = w.system_error(system);
    if let Some(title) = duplicate_bug(existing, system, &error) {
        return w.say(&format!("  {system}: skipped, already open ({title})"));
    }
    let (name, _, text) = fix_item(system, head, log, &w.now(), &error);
    let (_, said) = w.add(&name, &text, "bugs");
    w.say(&format!("  {system}: {said}"));
}

pub fn duplicate_bug<'a>(
    existing: &'a [ExistingBug],
    system: &str,
    error: &str,
) -> Option<&'a str> {
    let prefix = format!("{} fails on ", system.to_ascii_lowercase());
    let needle = error.trim();
    existing
        .iter()
        .find(|bug| {
            bug.title.to_ascii_lowercase().starts_with(&prefix)
                && (needle.is_empty() || bug.body.contains(needle))
        })
        .map(|bug| bug.title.as_str())
}

pub fn systems_day(w: &mut dyn DayWorld, fix_items: bool) {
    let head = w.head();
    if head.is_empty() || head == w.seen() {
        return;
    }
    let found = systems_check(w, &head);
    if fix_items {
        for system in &found.green {
            if !w.listed(system).is_empty() {
                w.list(system, &[]);
            }
        }
        if !found.bad.is_empty() {
            let existing = w.open_bugs();
            for system in &found.bad {
                match w.system_tests(system).filter(|b| !b.names().is_empty()) {
                    Some(broken) => report_tests(w, system, &head, &found.log, &existing, &broken),
                    None => report_error(w, system, &head, &found.log, &existing),
                }
            }
        }
    }
    w.see(&head);
}

pub struct Real {
    pub w: Ship,
    pub errors: BTreeMap<String, String>,
    pub broken: BTreeMap<String, Broken>,
}

impl Real {
    pub fn at(tools: &Path) -> Real {
        Real {
            w: Ship::at(tools, ""),
            errors: BTreeMap::new(),
            broken: BTreeMap::new(),
        }
    }
}

impl DayWorld for Real {
    fn head(&mut self) -> String {
        self.w.git(&["fetch", "-q", "origin"]);
        self.w
            .git(&["rev-parse", "--verify", "-q", "origin/main"])
            .stdout
            .trim()
            .to_string()
    }

    fn seen(&mut self) -> String {
        fs::read_to_string(self.w.state(SEEN))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn see(&mut self, sha: &str) {
        let _ = fs::write(self.w.state(SEEN), format!("{sha}\n"));
    }

    fn changed(&mut self, sha: &str) -> Vec<String> {
        let since = self.seen();
        let diff = Some(&since)
            .filter(|s| regex!(r"^[0-9a-f]{7,64}$").is_match(s))
            .map(|s| self.w.git(&["diff", "--name-only", s, sha]))
            .filter(Ran::ok);
        let all = || {
            self.w.git(&[
                "ls-tree",
                "-r",
                "--name-only",
                sha,
                "--",
                "crates",
                "Cargo.toml",
                "Cargo.lock",
            ])
        };
        diff.unwrap_or_else(all)
            .stdout
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect()
    }

    fn systems(&mut self, sha: &str, log: &str) -> BTreeMap<String, String> {
        let (q, tag, loud) = (&self.w.q, &self.w.lane.tag, self.w.loud);
        let at = format!("systems {}:", short(sha));
        self.errors.clear();
        self.broken.clear();
        let (errors, broken) = (&mut self.errors, &mut self.broken);
        systemsrun::run_systems(
            q,
            sha,
            Path::new(log),
            &mut |system, text| {
                say_error(errors, system, text);
                Ship::line_out(&q.tools, tag, &format!("{at} {system}: {text}"), loud);
            },
            &mut |system, found| {
                add_broken(broken, system, found);
            },
        )
    }

    fn system_error(&mut self, system: &str) -> String {
        self.errors.get(system).cloned().unwrap_or_default()
    }

    fn system_tests(&mut self, system: &str) -> Option<Broken> {
        self.broken.get(system).cloned()
    }

    fn listed(&mut self, system: &str) -> Vec<String> {
        BrokenList::of(&self.w.q.tools).read(system)
    }

    fn list(&mut self, system: &str, names: &[String]) {
        BrokenList::of(&self.w.q.tools).write(system, names);
    }

    fn list_path(&mut self, system: &str) -> String {
        BrokenList::of(&self.w.q.tools)
            .path(system)
            .display()
            .to_string()
    }

    fn topic_open(&mut self, topic: &str) -> bool {
        crate::topics::read(&self.w.q.tools, topic).is_some_and(|t| !t.closed())
    }

    fn open_topic(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String) {
        let added = open_waiting_topic(&self.w.q.tools, topic, text, brief);
        (added.ok, added.said)
    }

    fn systems_log(&mut self, sha: &str) -> String {
        DevHome::of(&self.w.q.tools)
            .join("sessions")
            .join(format!("systems-{}.log", short(sha)))
            .display()
            .to_string()
    }

    fn open_bugs(&mut self) -> Vec<ExistingBug> {
        let pairs = &self.w.q.pairs;
        pairs
            .in_dir("bugs")
            .into_iter()
            .chain(pairs.in_dir("parked/bugs"))
            .map(|item| ExistingBug {
                body: pairs.md(&item),
                title: item.title,
            })
            .collect()
    }

    fn add(&mut self, _name: &str, text: &str, lane: &str) -> (bool, String) {
        queueadd::add_job(&self.w.q, text, lane, true)
    }

    fn now(&mut self) -> String {
        crate::queue::Queue::now()
    }

    fn say(&mut self, line: &str) {
        self.w.say(line);
    }
}

pub fn main(tools: &Path) -> i32 {
    systems_day(&mut Real::at(tools), QUEUE_FIX_ITEMS);
    0
}
