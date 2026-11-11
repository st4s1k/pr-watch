// The runners' switches, in Rust (part 5, first slice, of the dev tools' move): `prw-dev run <name>` for pause, resume, pause-at,
// status, start-<runner>, start-tests, stop-<runner>, stop-tests, stop-errors and unwatch, the twins of runner/ts/control.ts's
// functions, with the same words, the same files and the same lock (state/holds.json, as node's `setHold`: holds.rs). A press of
// the devboard runs them in the window's own process. The tmux commands of the runners (runners.rs), `setHold` and the runners'
// table have two copies until part 7: change both or neither (node's twins are in runner/ts/control.ts).
pub mod holds;
pub mod pause;
pub mod runners;
pub mod status;

use crate::cmds::files;
use crate::cmds::told::{self, Told};
use crate::reader::doctors::LANES;
use jiff::Zoned;
use std::path::Path;
use std::process::{Command, Stdio};

/// The names this module runs
pub const NAMES: [&str; 17] = [
    "pause", "resume", "pause-at", "status", "start-queue", "start-bugs", "start-testfix", "start-tools", "start-refactor", "start-tests",
    "stop-bugs", "stop-testfix", "stop-tools", "stop-refactor", "stop-tests", "stop-errors", "unwatch",
];

/// How many words each name takes after it: fewest and most (its usage's <needed> and [not needed] words)
fn words_of(name: &str) -> (&'static str, usize, usize) {
    match name {
        "pause" | "resume" => ("[queue|bugs|testfix|tools|refactor|tests]", 0, 1),
        "pause-at" => ("<queue|bugs|testfix|tools|refactor> [<title>]", 1, 2),
        _ => ("", 0, 0),
    }
}

/// The tmux sessions of the runners: whether one runs, one started detached, one ended
pub trait Tmux {
    fn has(&self, name: &str) -> bool;
    fn start(&self, name: &str, command: &str);
    fn kill(&self, name: &str);
}

/// The real tmux, with no output
pub struct RealTmux;

impl RealTmux {
    fn ask(args: &[&str]) -> bool {
        Command::new("tmux").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    }
}

impl Tmux for RealTmux {
    fn has(&self, name: &str) -> bool {
        Self::ask(&["has-session", "-t", name])
    }
    fn start(&self, name: &str, command: &str) {
        Self::ask(&["new-session", "-d", "-s", name, command]);
    }
    fn kill(&self, name: &str) {
        Self::ask(&["kill-session", "-t", name]);
    }
}

/// What a switch needs of the world: the tools folder, tmux, how a process is ended, the time, who pressed
pub struct World<'a> {
    pub tools: &'a Path,
    pub tmux: &'a dyn Tmux,
    pub end: &'a dyn Fn(i32),
    pub now: Zoned,
    pub board: bool,
}

impl World<'_> {
    /// The state folder
    pub(crate) fn dir(&self) -> std::path::PathBuf {
        self.tools.join("state")
    }
    pub(crate) fn state(&self, name: &str) -> std::path::PathBuf {
        self.dir().join(name)
    }
    /// state/<name>'s text, "" when none
    pub(crate) fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.state(name)).unwrap_or_default()
    }
    pub(crate) fn there(&self, name: &str) -> bool {
        self.state(name).exists()
    }
    pub(crate) fn remove(&self, name: &str) {
        let _ = std::fs::remove_file(self.state(name));
    }
    /// A queue.log line
    pub(crate) fn say(&self, line: &str) {
        files::say(self.tools, line);
    }
    /// Who did it, in the words of queue.log
    pub(crate) fn who(&self) -> &'static str {
        files::who(self.board)
    }
    /// The time as the runners write it: "2026-10-07T18:02:00"
    pub(crate) fn stamp(&self) -> String {
        self.now.strftime("%Y-%m-%dT%H:%M:%S").to_string()
    }
}

/// A runner's tag in queue.log by its state name ("[bugs] "; the feature runner and the tests job have none)
pub(crate) fn tag_of(state: &str) -> String {
    match state {
        "bugs" | "testfix" | "tools" | "refactor" => format!("[{state}] "),
        _ => String::new(),
    }
}

/// The lanes table's row by the name a switch takes (its state name, session or id): its id and its label ("the bug runner")
pub(crate) fn lane_named(name: &str) -> Option<(&'static str, &'static str)> {
    let row = LANES.iter().find(|l| l.1 == name).or_else(|| LANES.iter().find(|l| l.2 == name)).or_else(|| LANES.iter().find(|l| l.0 == name));
    row.map(|l| (l.0, l.3))
}

/// A code name as its lane id (apply it once to a name, never to an id)
pub(crate) fn id_of(name: &str) -> String {
    lane_named(name).map_or(name, |l| l.0).to_string()
}

/// The lines said to the caller, each with its newline
pub(crate) fn lines(said: &[String]) -> Told {
    told::said(said.iter().map(|l| format!("{l}\n")).collect())
}

/// The switch `args[0]` runs, with the words after it
pub fn run_on(w: &World, args: &[String]) -> Told {
    let Some((name, rest)) = args.split_first() else { return told::failed(2, "usage: run-queue.sh <name> <args>".into()) };
    let (usage, fewest, most) = words_of(name);
    if rest.len() < fewest || rest.len() > most {
        return told::failed(2, format!("usage: run-queue.sh {name} {usage}").trim_end().to_string());
    }
    let first = rest.first().map(String::as_str).unwrap_or("");
    match name.as_str() {
        "pause" => pause::pause(w, first),
        "resume" => pause::resume(w, first),
        "pause-at" => pause::pause_at(w, first, rest.get(1).map(String::as_str).unwrap_or("")),
        "status" => status::status(w),
        "start-tests" => runners::start_tests(w),
        "stop-tests" | "stop-errors" | "unwatch" => runners::turn_off(w, name),
        n if n.starts_with("start-") => runners::start_one(w, n),
        n => runners::stop_after(w, n),
    }
}

/// The real world: real tmux, SIGTERM for ending a process, this Mac's clock
pub fn main(tools: &Path, args: &[String], board: bool) -> Told {
    let end = |pid: i32| {
        // SAFETY: SIGTERM to a pid a runner's session wrote, as bash's kill; one gone already is no trouble
        unsafe { libc::kill(pid, libc::SIGTERM) };
    };
    run_on(&World { tools, tmux: &RealTmux, end: &end, now: Zoned::now(), board }, args)
}

/// The words of a press of the devboard: stdout when it ended well, else the words as the error
pub fn press(tools: &Path, args: &[String], board: bool) -> Result<String, String> {
    match main(tools, args, board) {
        (0, out, _) => Ok(out.trim_end().to_string()),
        (_, out, err) => Err(format!("{out}{err}").trim_end().to_string()),
    }
}

/// A refusal: said on stdout as node's `print` said it, exit 2
pub(crate) fn refused(line: String) -> Told {
    (2, format!("{line}\n"), String::new())
}
