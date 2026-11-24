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
pub(crate) mod stop;
pub mod stopworld;
mod tmux;

use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::cmds::told::Told;
use crate::error::Error;
use crate::reader::doctors::LANES;
pub use stopworld::Ends;
pub use tmux::{RealTmux, Tmux};
use jiff::Zoned;
use std::path::Path;
use std::process::{Command, Stdio};

/// The names this module runs
pub const NAMES: [&str; 25] = [
    "pause", "resume", "pause-at", "status", "start-queue", "start-bugs", "start-testfix", "start-tools", "start-refactor", "start-tests",
    "stop-bugs", "stop-testfix", "stop-tools", "stop-refactor", "stop-tests", "stop-errors", "unwatch", "start", "boot", "restart", "restart-wait", "stop", "stop-all", "stop-wait", "health",
];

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
        DevHome::of(&self.tools).join("state")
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

    /// The switch `args[0]` runs, with the words after it
    pub fn run(&self, args: &[String]) -> Told {
        let Some((name, rest)) = args.split_first() else { return Told::failed(2, "usage: prw-dev run <name> <args>".into()) };
        let (usage, fewest, most) = Self::words_of(name);
        if rest.len() < fewest || rest.len() > most {
            return Told::failed(2, format!("usage: prw-dev run {name} {usage}").trim_end().to_string());
        }
        let first = rest.first().map(String::as_str).unwrap_or("");
        let loops = runners::LoopSessions { w: self };
        match name.as_str() {
            "pause" => pause::Pauses { w: self }.pause(first),
            "resume" => pause::Pauses { w: self }.resume(first),
            "pause-at" => pause::Pauses { w: self }.at(first, rest.get(1).map(String::as_str).unwrap_or("")),
            "status" => status::StatusLines { w: self }.lines(),
            "start" => start::Starts { w: self }.start(first),
            "boot" => start::Starts { w: self }.boot(),
            "restart" => restart::Restarts { w: self }.restart(),
            "restart-wait" => restart::Restarts { w: self }.restart_wait(),
            "stop" => stop::StopAll { w: self }.stop_all("after"),
            "stop-all" => stop::StopAll { w: self }.stop_all(first),
            "stop-wait" => stop::StopAll { w: self }.stop_wait(),
            "health" => health::Facts::told(self, first),
            "start-tests" => loops.start_tests(),
            "stop-tests" | "stop-errors" | "unwatch" => loops.turn_off(name),
            n if n.starts_with("start-") => loops.start_one(n),
            n => loops.stop_after(n),
        }
    }

    /// Whether a process whose command line matches `pattern` runs (`pgrep -f`)
    fn pgrep(pattern: &str) -> bool {
        Command::new("pgrep").args(["-f", pattern]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    }

    /// `run` on the real world of this tools folder: real tmux, SIGTERM for ending a process, real sleep and pgrep, this Mac's clock
    fn real<T>(tools: &Path, board: bool, run: impl FnOnce(&World) -> T) -> T {
        Self::real_on(tools, &RealTmux, board, run)
    }

    /// The same with the tmux given (the watchdog's, which a test makes up)
    pub(crate) fn real_on<T>(tools: &Path, tmux: &dyn Tmux, board: bool, run: impl FnOnce(&World) -> T) -> T {
        let tools = &tools.components().collect::<std::path::PathBuf>(); // no trailing slash: the tmux commands name files under it
        let sleep = |seconds: u64| std::thread::sleep(std::time::Duration::from_secs(seconds));
        let end = |pid: i32| {
            // SAFETY: SIGTERM to a pid a runner's session wrote, as bash's kill; one gone already is no trouble
            unsafe { libc::kill(pid, libc::SIGTERM) };
        };
        run(&World { tools, tmux, ends: &stopworld::RealEnds { tools }, end: &end, sleep: &sleep, running: &Self::pgrep, now: Zoned::now(), board })
    }

    /// The switch `args[0]` on the real world
    pub fn main(tools: &Path, args: &[String], board: bool) -> Told {
        if matches!(args.first().map(String::as_str), Some("start" | "boot")) {
            let _ = crate::cmds::queuedir::run(tools, &["ensure".into()]); // the queue folder is there before the runners read it
        }
        Self::real(tools, board, |w| w.run(args))
    }

    /// A loop asks for its own restart on new code (loops/toolsworld.rs): each of `names` (tmux sessions) gets its mark and its
    /// stop, and the wait that starts them again runs
    pub fn ask_restart(tools: &Path, names: &[&str]) {
        Self::real(tools, false, |w| restart::Restarts { w }.ask_restart(names));
    }

    /// The words of a press of the devboard: stdout when it ended well, else the words as the error
    pub fn press(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        Self::main(tools, args, board).press()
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
    Told::said(said.iter().map(|l| format!("{l}\n")).collect())
}

/// A refusal: said on stdout as node's `print` said it, exit 2
pub(crate) fn refused(line: String) -> Told {
    Told { code: 2, out: format!("{line}\n"), err: String::new() }
}
