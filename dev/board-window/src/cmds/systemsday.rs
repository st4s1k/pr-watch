// The three systems' run, `prw-dev run systems-day` (the maintainer, 2026-10-29: "all your picks", then "yes to all five
// and the split"; DECISIONS "PR Watch's backend is rebuilt in Rust beside the old app", (1)): a Refactor item ships when cargo
// passes on this Mac, and Windows and Linux run after each release on main's head. When that head changed a Rust file since the last
// run, it runs on the private github.com copy (systemsrun.rs) and is green only when windows, linux and macos all are.
// A system that fails is one queue.log line, which the devboard turns into a notification (src/reader/systems.rs reads "fails
// on"), and with QUEUE_FIX_ITEMS on also one fix item in the Bugs lane, titled with the system and the sha. A system that does
// not answer (a machine that is off, GitHub silent, a job cut off) is a line and nothing more: no code can mend that. Its lines
// start with "systems <sha7>:", no ship's stage to the watchdog. The head is kept after the run, so a second run on the same sha
// asks nothing and queues nothing, and a run that died is run again by the next release's. The watchdog starts it after each new tag in a
// session of its own: the copy's run takes up to an hour when a machine is off, and no runner waits for it. The twin of
// runner/ts/systems.ts, systemsday.ts and systemsdayworld.mjs; tests/systemsday.rs.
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
pub const WAIT_MINUTES: u64 = 60; // how long a run may take before a system counts as silent
const SILENT: [&str; 2] = ["cancelled", "timed_out"]; // a job cut off (the machine went away) says nothing about the code
pub const QUEUE_FIX_ITEMS: bool = false; // the maintainer, 2026-10-29: "I wanna see as much progress as possible on mac first"
const SEEN: &str = ".systems-day"; // in state/: the head the last run looked at, one line

static SHA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9a-f]{7,64}$").expect("a fixed pattern"));

/// What the run needs of the world: main's head, the head it kept, the run on the copy, queue-add and queue.log
pub trait DayWorld {
    /// origin/main, fetched first; "" when it could not be read
    fn head(&mut self) -> String;
    /// The head the last run looked at; "" when none
    fn seen(&mut self) -> String;
    fn see(&mut self, sha: &str);
    /// The files `sha` changed since the last run (all of the Rust files when none)
    fn changed(&mut self, sha: &str) -> Vec<String>;
    /// Push the branch, watch the run: each system's conclusion ("success", "failure", "cancelled"; "" when it did not answer in time)
    fn systems(&mut self, sha: &str, log: &str) -> BTreeMap<String, String>;
    /// sessions/systems-<sha7>.log
    fn systems_log(&mut self, sha: &str) -> String;
    /// queue-add --force of the item `name` with that text, in that lane: whether it went in, and what queue-add said
    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String);
    /// "2026-10-30 04:12"
    fn now(&mut self) -> String;
    /// A queue.log line
    fn say(&mut self, line: &str);
}

/// The systems that failed and the ones that did not answer, and the run's log ("" when all three are green)
pub struct Found {
    pub bad: Vec<String>,
    pub quiet: Vec<String>,
    pub log: String,
}

/// The systems that failed or did not answer for `sha` (a cancelled job did not answer); none when all three are green or no
/// Rust file changed, which starts no run and says no line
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
            .map(|s| s.to_string())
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

/// The fix item of `system`, which fails on `sha` (`log`: the failed run's log), found at `at` ("2026-10-30 04:12"): its name,
/// its title and its text, S · bug, titled with the system and the sha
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

/// One run: nothing when main did not move since the last one, or changed no Rust file
pub fn systems_day(w: &mut dyn DayWorld, fix_items: bool) {
    let head = w.head();
    if head.is_empty() || head == w.seen() {
        return; // main did not move since the last run: nothing to ask
    }
    let found = systems_check(w, &head); // says each system in queue.log; no Rust file changed: no run, no word
    if fix_items {
        for system in &found.bad {
            let (name, _, text) = fix_item(system, &head, &found.log, &w.now());
            let (_, said) = w.add(&name, &text, "bugs");
            w.say(&format!("  {system}: {said}"));
        }
    }
    w.see(&head); // after the run: one that died is run again by the next release's
}

/// The run's world for real: the clone's git, state/.systems-day, the run on the copy, queue-add and queue.log with
/// LANE's tag (the watchdog starts it with LANE=refactor)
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
            .to_string() // "" when there is no origin/main to read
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

    /// The files changed since the last run; none kept, or the kept one gone from git: every Rust file at `sha`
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

    /// The run on the copy; what went wrong in a failed job is said the moment its job ends
    fn systems(&mut self, sha: &str, log: &str) -> BTreeMap<String, String> {
        let (q, tag, loud) = (&self.w.q, &self.w.lane.tag, self.w.loud);
        let at = format!("systems {}:", short(sha));
        systemsrun::run_systems(q, sha, Path::new(log), &mut |system, text| {
            Ship::line_out(&q.tools, tag, &format!("{at} {system}: {text}"), loud)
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

/// `prw-dev run systems-day`: one run. Always 0: what it found is in queue.log
pub fn main(tools: &Path) -> i32 {
    systems_day(&mut Real::at(tools), QUEUE_FIX_ITEMS);
    0
}
