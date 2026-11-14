// The runners' switches, in Rust (part 5, first to third slice, of the dev tools' move): `prw-dev run <name>` for pause, resume,
// pause-at, status, start-<runner>, start-tests, stop-<runner>, stop-tests, stop-errors, unwatch, the starts: start, boot,
// restart and restart-wait (start.rs, restart.rs), and the Stop: stop, stop-all and stop-wait (stop.rs). They are the twins of runner/ts/control.ts's
// functions, with the same words, the same files and the same lock (state/holds.json, as node's `setHold`: holds.rs). A press of
// the devboard runs them in the window's own process.
// The tmux commands of the runners and the runners' table (runners.rs) are here
// alone: node's copies went with its watchdog. The fourth slice: the health
// loop (healthloop.rs), the lock on origin (originlock.rs, `prw-dev run origin-lock take`) and the logs' daily step (logs.rs).
// The fifth slice: `health` (health.rs), the dev side's "am I healthy?".
pub(crate) mod builder;
pub mod health;
pub mod healthloop;
pub mod holds;
pub mod logs;
pub mod originlock;
pub mod pause;
pub mod restart;
pub mod runners;
pub mod start;
pub mod status;
mod stop;
pub mod stopworld;

use crate::cmds::files;
use crate::cmds::told::{self, Told};
use crate::error::Error;
use crate::reader::doctors::LANES;
pub use stopworld::Ends;
use jiff::Zoned;
use std::path::Path;
use std::process::{Command, Stdio};

/// The names this module runs
pub const NAMES: [&str; 25] = [
    "pause", "resume", "pause-at", "status", "start-queue", "start-bugs", "start-testfix", "start-tools", "start-refactor", "start-tests",
    "stop-bugs", "stop-testfix", "stop-tools", "stop-refactor", "stop-tests", "stop-errors", "unwatch", "start", "boot", "restart", "restart-wait", "stop", "stop-all", "stop-wait", "health",
];

/// How many words each name takes after it: fewest and most (its usage's <needed> and [not needed] words)
fn words_of(name: &str) -> (&'static str, usize, usize) {
    match name {
        "pause" | "resume" => ("[queue|bugs|testfix|tools|refactor|tests|groom|docsweep|doctor|errors]", 0, 1),
        "pause-at" => ("<queue|bugs|testfix|tools|refactor> [<title>]", 1, 2),
        "start" => ("[sha]", 0, 1),
        "stop-all" => ("<now|after>", 1, 1),
        "health" => ("[--json]", 0, 1),
        _ => ("", 0, 0),
    }
}

/// The tmux sessions of the runners: whether one runs, one started detached, one ended
pub trait Tmux {
    fn has(&self, name: &str) -> bool;
    fn start(&self, name: &str, command: &str);
    fn kill(&self, name: &str);
    /// Every session that runs, by name
    fn list(&self) -> Vec<String>;
}

/// The real tmux, with no output
pub struct RealTmux;

impl RealTmux {
    fn ask(args: &[&str]) -> bool {
        Command::new("tmux").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    }
}

/// A session by its exact name: with no "=", tmux takes the start of a name too, and pr-watch-refactor is the start of
/// pr-watch-refactor-2
fn exact(name: &str) -> String {
    format!("={name}")
}

impl Tmux for RealTmux {
    fn has(&self, name: &str) -> bool {
        Self::ask(&["has-session", "-t", &exact(name)])
    }
    fn start(&self, name: &str, command: &str) {
        Self::ask(&["new-session", "-d", "-s", name, command]);
    }
    fn kill(&self, name: &str) {
        Self::ask(&["kill-session", "-t", &exact(name)]);
    }
    fn list(&self) -> Vec<String> {
        let out = Command::new("tmux").args(["list-sessions", "-F", "#{session_name}"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
        out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect()).unwrap_or_default()
    }
}

/// What a switch needs of the world: the tools folder, tmux, how a process is ended, the time, who pressed
pub struct World<'a> {
    pub tools: &'a Path,
    pub tmux: &'a dyn Tmux,
    pub ends: &'a dyn Ends, // the processes, the sessions, git and origin, for Stop
    pub end: &'a dyn Fn(i32),
    pub sleep: &'a dyn Fn(u64),            // seconds
    pub running: &'a dyn Fn(&str) -> bool, // a process whose command line matches runs (pgrep -f)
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
    /// state/<name> made, or its time set to now (as bash's touch: a restart mark's age counts on the board)
    pub(crate) fn touch(&self, name: &str) {
        if let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(self.state(name)) {
            let _ = file.set_modified(std::time::SystemTime::now());
        }
    }
    /// The files of state/ whose names start so, in name order
    pub(crate) fn named(&self, start: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with(start)).collect();
        names.sort();
        names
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

/// Whether state/STOPPED's text asks Stop now: its first line is "<time> now" (after the current items: "<time> after"). The Stop
/// reads it (stop.rs), and so does the ship lock, which none takes while stopping now (ship/hold.rs)
pub(crate) fn stops_now(text: &str) -> bool {
    text.lines().next().and_then(|l| l.strip_suffix(" now")).is_some_and(|time| !time.contains(' '))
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
    let Some((name, rest)) = args.split_first() else { return told::failed(2, "usage: prw-dev run <name> <args>".into()) };
    let (usage, fewest, most) = words_of(name);
    if rest.len() < fewest || rest.len() > most {
        return told::failed(2, format!("usage: prw-dev run {name} {usage}").trim_end().to_string());
    }
    let first = rest.first().map(String::as_str).unwrap_or("");
    match name.as_str() {
        "pause" => pause::pause(w, first),
        "resume" => pause::resume(w, first),
        "pause-at" => pause::pause_at(w, first, rest.get(1).map(String::as_str).unwrap_or("")),
        "status" => status::status(w),
        "start" => start::start(w, first),
        "boot" => start::boot(w),
        "restart" => restart::restart(w),
        "restart-wait" => restart::restart_wait(w),
        "stop" => stop::stop_all(w, "after"),
        "stop-all" => stop::stop_all(w, first),
        "stop-wait" => stop::stop_wait(w),
        "health" => health::health(w, first),
        "start-tests" => runners::start_tests(w),
        "stop-tests" | "stop-errors" | "unwatch" => runners::turn_off(w, name),
        n if n.starts_with("start-") => runners::start_one(w, n),
        n => runners::stop_after(w, n),
    }
}

/// Whether a process whose command line matches `pattern` runs (`pgrep -f`)
fn pgrep(pattern: &str) -> bool {
    Command::new("pgrep").args(["-f", pattern]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// `run` on the real world of this tools folder: real tmux, SIGTERM for ending a process, real sleep and pgrep, this Mac's clock
fn real<T>(tools: &Path, board: bool, run: impl FnOnce(&World) -> T) -> T {
    real_on(tools, &RealTmux, board, run)
}

/// The same with the tmux given (the watchdog's, which a test makes up)
pub(crate) fn real_on<T>(tools: &Path, tmux: &dyn Tmux, board: bool, run: impl FnOnce(&World) -> T) -> T {
    let tools = &tools.components().collect::<std::path::PathBuf>(); // no trailing slash: the tmux commands name files under it
    let sleep = |seconds: u64| std::thread::sleep(std::time::Duration::from_secs(seconds));
    let end = |pid: i32| {
        // SAFETY: SIGTERM to a pid a runner's session wrote, as bash's kill; one gone already is no trouble
        unsafe { libc::kill(pid, libc::SIGTERM) };
    };
    run(&World { tools, tmux, ends: &stopworld::RealEnds { tools }, end: &end, sleep: &sleep, running: &pgrep, now: Zoned::now(), board })
}

/// The switch `args[0]` on the real world
pub fn main(tools: &Path, args: &[String], board: bool) -> Told {
    if matches!(args.first().map(String::as_str), Some("start" | "boot")) {
        let _ = crate::cmds::queuedir::run(tools, &["ensure".into()]); // the queue folder is there before the runners read it
    }
    real(tools, board, |w| run_on(w, args))
}

/// A loop asks for its own restart on new code (loops/toolsworld.rs): each of `names` (tmux sessions) gets its mark and its
/// stop, and the wait that starts them again runs
pub fn ask_restart(tools: &Path, names: &[&str]) {
    real(tools, false, |w| restart::ask_restart(w, names));
}

/// The words of a press of the devboard: stdout when it ended well, else the words as the error
pub fn press(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
    told::press(main(tools, args, board))
}

/// A refusal: said on stdout as node's `print` said it, exit 2
pub(crate) fn refused(line: String) -> Told {
    (2, format!("{line}\n"), String::new())
}
