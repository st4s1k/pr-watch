use super::{queueadd, systemsrun};
use crate::cmds::devhome::DevHome;
use crate::queue::ran::Ran;
use crate::ship::cargo::Cargo;
use crate::ship::world::Real as Ship;
use crate::ship::{short, World};
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

pub const SYSTEMS: [&str; 3] = ["windows", "linux", "macos"];
pub const WAIT_MINUTES: u64 = 60;
const SILENT: [&str; 2] = ["cancelled", "timed_out"];
pub const QUEUE_FIX_ITEMS: bool = false;
const SEEN: &str = ".systems-day";

static SHA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9a-f]{7,64}$").expect("a fixed pattern"));

pub trait DayWorld {
    fn head(&mut self) -> String;
    fn seen(&mut self) -> String;
    fn see(&mut self, sha: &str);
    fn changed(&mut self, sha: &str) -> Vec<String>;
    fn systems(&mut self, sha: &str, log: &str) -> BTreeMap<String, String>;
    fn systems_log(&mut self, sha: &str) -> String;
    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String);
    fn now(&mut self) -> String;
    fn say(&mut self, line: &str);
}

pub struct Found {
    pub bad: Vec<String>,
    pub quiet: Vec<String>,
    pub log: String,
}

pub fn systems_check(w: &mut dyn DayWorld, sha: &str) -> Found {
    if !w.changed(sha).iter().any(|path| Cargo::is_rust(path)) {
        return Found {
            bad: vec![],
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
    if green {
        w.say(&format!("{at} {all} green"));
    }
    Found {
        bad,
        quiet,
        log: if green { String::new() } else { log },
    }
}

pub fn fix_item(system: &str, sha: &str, log: &str, at: &str) -> (String, String, String) {
    let sha7 = short(sha);
    let title = format!("{system} fails on {sha7}.");
    let file = log.rsplit('/').next().unwrap_or(log);
    let text = format!(
        "**{title}** *(S · bug)* Found by the check of the three systems on main's head {sha7} ({at}): \
         cargo fmt, clippy or test fails on {system}. The failed job's log is {{DEV_HOME}}/sessions/{file}: read it and find the cause. \
         Fix the code for that system, and keep what differs per system behind the core adapter (dev/specs/rust-migration.md, \
         rule 4). Add a test that fails without the fix, where this Mac can run it. The next check runs after the next release and checks {system} again.\n"
    );
    (format!("systems-{system}-{sha7}"), title, text)
}

pub fn systems_day(w: &mut dyn DayWorld, fix_items: bool) {
    let head = w.head();
    if head.is_empty() || head == w.seen() {
        return;
    }
    let found = systems_check(w, &head);
    if fix_items {
        for system in &found.bad {
            let (name, _, text) = fix_item(system, &head, &found.log, &w.now());
            let (_, said) = w.add(&name, &text, "bugs");
            w.say(&format!("  {system}: {said}"));
        }
    }
    w.see(&head);
}

pub struct Real {
    pub w: Ship,
}

impl Real {
    pub fn at(tools: &Path) -> Real {
        Real {
            w: Ship::at(tools, ""),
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
            .filter(|s| SHA.is_match(s))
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
        systemsrun::run_systems(q, sha, Path::new(log), &mut |system, text| {
            Ship::line_out(&q.tools, tag, &format!("{at} {system}: {text}"), loud);
        })
    }

    fn systems_log(&mut self, sha: &str) -> String {
        DevHome::of(&self.w.q.tools)
            .join("sessions")
            .join(format!("systems-{}.log", short(sha)))
            .display()
            .to_string()
    }

    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String) {
        queueadd::add_job(&self.w.q, name, text, lane, true)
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
